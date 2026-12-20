#!/usr/bin/env bash
# E2E gate — compila y ejecuta los tests .by con el binario release.
# Uso: ./scripts/test-by.sh [BY_BIN]
# Sale con código != 0 si algún test falla. Debe correr desde la raíz del repo.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 1

BY="${1:-${BY:-$ROOT/target/release/by}}"

if [[ "$BY" != /* ]]; then
    BY="$ROOT/$BY"
fi

if [ ! -x "$BY" ]; then
    echo "ERROR: binario 'by' no encontrado en $BY (corre: cargo build --release -p byc_runtime --locked && cargo build --release --bin by --locked)"
    exit 2
fi

BY_DIR="$(cd "$(dirname "$BY")" && pwd)"
RUNTIME_LIB=""
for candidate in \
    "$BY_DIR/libbyc_runtime.a" \
    "$BY_DIR/../lib/libbyc_runtime.a" \
    "$ROOT/target/release/libbyc_runtime.a"; do
    if [ -f "$candidate" ]; then
        RUNTIME_LIB="$candidate"
        break
    fi
done
if [ -z "$RUNTIME_LIB" ]; then
    echo "ERROR: runtime no encontrado junto al compilador ni en $ROOT/target/release (corre: cargo build --release -p byc_runtime --locked antes de ejecutar pruebas nativas)"
    exit 2
fi

PASS=0
FAIL=0
FAILED_TESTS=()

run_one() {
    local name="$1"
    shift
    local output
    if output=$("$@" 2>&1); then
        if [[ "$output" == *"FAIL:"* ]]; then
            FAIL=$((FAIL + 1))
            FAILED_TESTS+=("$name (el programa reportó FAIL)")
            echo "  FAIL  $name (el programa reportó FAIL aunque salió con código 0)"
            echo "$output" | sed 's/^/        | /' | tail -15
        else
            PASS=$((PASS + 1))
            echo "  PASS  $name"
        fi
    else
        FAIL=$((FAIL + 1))
        FAILED_TESTS+=("$name")
        echo "  FAIL  $name"
        echo "$output" | sed 's/^/        | /' | tail -15
    fi
}

run_expected_output() {
    local name="$1"
    local expected="$2"
    shift 2
    local output
    local stderr_file
    stderr_file="$(mktemp)" || return 1
    if output=$("$@" 2>"$stderr_file") && [[ "$output" == "$expected" ]]; then
        PASS=$((PASS + 1))
        echo "  PASS  $name (salida exacta verificada)"
    else
        FAIL=$((FAIL + 1))
        FAILED_TESTS+=("$name (salida inesperada)")
        echo "  FAIL  $name (salida inesperada)"
        if [ -s "$stderr_file" ]; then
            sed 's/^/        | /' "$stderr_file" | tail -15
        fi
        echo "$output" | sed 's/^/        | /' | tail -15
    fi
    rm -f "$stderr_file"
}

run_repeated() {
    local name="$1"
    local repetitions="$2"
    shift 2
    local output
    for ((attempt = 1; attempt <= repetitions; attempt++)); do
        if ! output=$("$@" 2>&1); then
            FAIL=$((FAIL + 1))
            FAILED_TESTS+=("$name (falló en repetición $attempt/$repetitions)")
            echo "  FAIL  $name (falló en repetición $attempt/$repetitions)"
            echo "$output" | sed 's/^/        | /' | tail -15
            return
        fi
        if [[ "$output" == *"FAIL:"* ]]; then
            FAIL=$((FAIL + 1))
            FAILED_TESTS+=("$name (el programa reportó FAIL)")
            echo "  FAIL  $name (el programa reportó FAIL)"
            echo "$output" | sed 's/^/        | /' | tail -15
            return
        fi
    done
    PASS=$((PASS + 1))
    echo "  PASS  $name ($repetitions repeticiones)"
}

run_expected_fail() {
    local name="$1"
    shift
    local output
    if output=$("$@" 2>&1); then
        FAIL=$((FAIL + 1))
        FAILED_TESTS+=("$name (debía fallar)")
        echo "  FAIL  $name (aceptado incorrectamente)"
    else
        PASS=$((PASS + 1))
        echo "  PASS  $name (rechazado correctamente)"
    fi
}

run_expected_runtime_fail() {
    local name="$1"
    shift
    local output
    # Avoid leaving core dumps in the repository when testing abort behavior.
    if output=$(ulimit -c 0; "$@" 2>&1); then
        FAIL=$((FAIL + 1))
        FAILED_TESTS+=("$name (debía fallar en runtime)")
        echo "  FAIL  $name (la ejecución terminó correctamente)"
    else
        PASS=$((PASS + 1))
        echo "  PASS  $name (fallo de runtime esperado)"
    fi
}

run_expected_fail_with_output() {
    local name="$1"
    local expected="$2"
    shift 2
    local output
    if output=$("$@" 2>&1); then
        FAIL=$((FAIL + 1))
        FAILED_TESTS+=("$name (debía fallar)")
        echo "  FAIL  $name (aceptado incorrectamente)"
    elif [[ "$output" == *"$expected"* ]]; then
        PASS=$((PASS + 1))
        echo "  PASS  $name (diagnóstico esperado verificado)"
    else
        FAIL=$((FAIL + 1))
        FAILED_TESTS+=("$name (diagnóstico no contiene ubicación esperada)")
        echo "  FAIL  $name (ubicación esperada no encontrada)"
        echo "$output" | sed 's/^/        | /' | tail -15
    fi
}

echo "== by e2e suite =="
echo "binario: $BY"
echo

run_expected_fail_with_output \
    "by run rechaza ejecutar un target no nativo" \
    "Cannot run target 'wasm32-unknown-unknown'" \
    "$BY" run --target wasm32-unknown-unknown examples/hello.by

DELETED_CWD="$(mktemp -d "${TMPDIR:-/tmp}/byle-deleted-cwd.XXXXXX")"
run_expected_fail_with_output \
    "CLI reports an error when its current directory was removed" \
    "Error getting current directory" \
    /bin/sh -c 'cd "$1" && rmdir "$1" && exec "$2" check "$3"' \
    _ "$DELETED_CWD" "$BY" "$ROOT/tests/syntax/01_variables.by"

echo "-- tests/syntax --"
for f in tests/syntax/*.by; do
    [ -e "$f" ] || continue
    if [ "$f" = "tests/syntax/40_string_interpolation_order.by" ]; then
        run_expected_output "$f" "AB12" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/10_generics.by" ]; then
        run_expected_output "$f" "424354546" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/43_copy_element_from_borrowed_collection.by" ]; then
        run_expected_output "$f" "4242" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/46_owned_field_replacement.by" ]; then
        run_expected_output "$f" "after2" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/47_owned_list_element_replacement.by" ]; then
        run_expected_output "$f" "final" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/48_nested_owned_list_cleanup.by" ]; then
        run_expected_output "$f" "new" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/50_borrowed_nested_container_mutation.by" ]; then
        run_expected_output "$f" "new" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/51_borrowed_alias_other_slot_mutation.by" ]; then
        run_expected_output "$f" "one" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/52_borrowed_alias_sequential_reassignment.by" ]; then
        run_expected_output "$f" "one" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/53_mutable_assignment_type.by" ]; then
        run_expected_output "$f" "2" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/54_tuple_destructure_reassignment.by" ]; then
        run_expected_output "$f" "7seven" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/55_borrowed_alias_dead_before_remove.by" ]; then
        run_expected_output "$f" "one" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/56_owned_list_clear.by" ]; then
        run_expected_output "$f" "after clear" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/57_owned_list_removal_transfer.by" ]; then
        run_expected_output "$f" "lastmiddlenestedremoved" "$BY" run "$f"
    elif [ "$f" = "tests/syntax/77_defer_loop_scope.by" ]; then
        run_expected_output "$f" "01230123xxBABAIIIOIIIO019BBA8EP" "$BY" run "$f"
    else
        run_one "$f" "$BY" run "$f"
    fi
done
run_repeated \
    "Result discard cleanup repeatability" \
    10 \
    "$BY" run tests/syntax/26_result_discard_cleanup.by
run_repeated \
    "Early return cleanup repeatability" \
    10 \
    "$BY" run tests/syntax/29_early_return_cleanup.by
run_repeated \
    "Partial struct initialization propagation repeatability" \
    10 \
    "$BY" run tests/syntax/44_partial_struct_propagation.by
run_repeated \
    "Partial class default propagation repeatability" \
    10 \
    "$BY" run tests/syntax/45_partial_class_default_propagation.by
run_repeated \
    "Owned class-field replacement repeatability" \
    10 \
    "$BY" run tests/syntax/46_owned_field_replacement.by
run_repeated \
    "Owned list-element replacement repeatability" \
    10 \
    "$BY" run tests/syntax/47_owned_list_element_replacement.by
run_repeated \
    "Nested owned list cleanup repeatability" \
    10 \
    "$BY" run tests/syntax/48_nested_owned_list_cleanup.by
run_repeated \
    "List removal ownership transfer repeatability" \
    10 \
    "$BY" run tests/syntax/57_owned_list_removal_transfer.by
run_repeated \
    "Scalar struct list cleanup repeatability" \
    10 \
    "$BY" run tests/syntax/58_scalar_struct_list_cleanup.by
run_repeated \
    "Owned struct list cleanup repeatability" \
    10 \
    "$BY" run tests/syntax/59_owned_struct_list_cleanup.by
run_repeated \
    "Owned aggregate list removal transfer repeatability" \
    10 \
    "$BY" run tests/syntax/80_owned_aggregate_list_removal.by
run_repeated \
    "Option owned aggregate transfer repeatability" \
    10 \
    "$BY" run tests/syntax/81_option_owned_aggregate_transfer.by
run_repeated \
    "README language examples repeatability" \
    10 \
    "$BY" run tests/syntax/95_readme_examples.by
run_repeated \
    "generic parent inherited owned field cleanup" \
    10 \
    "$BY" run tests/syntax/96_generic_class_base_owned_field.by
run_repeated \
    "generic parent nested list base cleanup" \
    10 \
    "$BY" run tests/syntax/97_generic_class_base_nested_argument.by
run_repeated \
    "generic child forwarded parent dispatch" \
    10 \
    "$BY" run tests/syntax/98_generic_child_parent_forwarding.by
run_repeated \
    "generic child owned parent field forwarding" \
    10 \
    "$BY" run tests/syntax/99_generic_child_owned_parent.by
run_repeated \
    "generic child nested parent forwarding" \
    10 \
    "$BY" run tests/syntax/100_generic_child_nested_forwarding.by
run_repeated \
    "Owned aggregate Option field cleanup repeatability" \
    10 \
    "$BY" run tests/syntax/82_option_aggregate_field.by
run_repeated \
    "Owned enum Result payload transfer repeatability" \
    10 \
    "$BY" run tests/syntax/60_large_enum_result_payload.by
run_repeated \
    "Variadic string argument cleanup stress" \
    5 \
    "$BY" run tests/syntax/70_variadic_strings.by

echo "-- tests/std --"
for f in tests/std_*.by; do
    [ -e "$f" ] || continue
    if [ "$f" = "tests/std_cli.by" ]; then
        run_one "$f" "$BY" run "$f" --port 9000 -v in.txt
    elif [ "$f" = "tests/std_io.by" ]; then
        run_one "$f" bash -c 'printf "byle-preview-input\\n" | "$1" run "$2"' _ "$BY" "$f"
    else
        run_one "$f" "$BY" run "$f"
    fi
done

echo "-- tests/regression --"
if compgen -G "tests/regression/*.by" > /dev/null; then
    for f in tests/regression/*.by; do
        run_one "$f" "$BY" run "$f"
    done
else
    echo "  (vacío)"
fi

echo "-- tests/negative --"
for f in tests/negative/*.by; do
    [ -e "$f" ] || continue
    if [ "$f" = "tests/negative/18_branch_dependent_use_after_move.by" ]; then
        run_expected_fail_with_output "$f via check" "use-after-move" "$BY" check "$f"
        run_expected_fail_with_output "$f" "use-after-move" "$BY" build "$f"
    elif [ "$f" = "tests/negative/12_imported_contract_mismatch.by" ]; then
        run_expected_fail_with_output "$f" "$f:1:1" "$BY" check "$f"
    elif [ "$f" = "tests/negative/13_private_contract_implementation.by" ]; then
        run_expected_fail_with_output "$f" "BYLE-E0022" "$BY" check "$f"
    elif [ "$f" = "tests/negative/134_generic_class_base.by" ]; then
        run_expected_fail_with_output "$f" "must satisfy Copy for base 'Parent'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/135_generic_contract_base.by" ]; then
        run_expected_fail_with_output "$f" "generic contract base 'Convert' is not supported yet" "$BY" check "$f"
    elif [ "$f" = "tests/negative/138_generic_contract_declaration.by" ]; then
        run_expected_fail_with_output "$f" "generic contract 'Convert' is not supported yet" "$BY" check "$f"
    elif [ "$f" = "tests/negative/139_generic_method_type_parameter_not_inferred.by" ]; then
        run_expected_fail_with_output "$f" "cannot infer generic parameter 'T' required by method 'consume'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/140_generic_method_copy_constraint.by" ]; then
        run_expected_fail_with_output "$f" "generic parameter 'T' of method 'identity' requires Copy, found 'str'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/141_generic_class_method_type_parameter_not_inferred.by" ]; then
        run_expected_fail_with_output "$f" "cannot infer generic parameter 'U' required by method 'consume'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/142_generic_class_method_copy_constraint.by" ]; then
        run_expected_fail_with_output "$f" "generic parameter 'U' of method 'identity' requires Copy, found 'str'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/143_generic_method_conflicting_inference.by" ]; then
        run_expected_fail_with_output "$f" "generic parameter 'T' of method 'same' has conflicting argument types 'i32' and 'bool'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/144_explicit_generic_literal_field_mismatch.by" ]; then
        run_expected_fail_with_output "$f" "generic field type 'T' is inferred inconsistently as 'i32' and 'str'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/145_explicit_generic_literal_wrong_arity.by" ]; then
        run_expected_fail_with_output "$f" "struct literal 'Pair' expects 2 type argument(s), got 1" "$BY" check "$f"
    elif [ "$f" = "tests/negative/146_explicit_generic_literal_copy_constraint.by" ]; then
        run_expected_fail_with_output "$f" "generic parameter 'T' requires Copy, found 'str'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/148_generic_class_base_wrong_arity.by" ]; then
        run_expected_fail_with_output "$f" "expects 1 generic argument(s), got 0" "$BY" check "$f"
    elif [ "$f" = "tests/negative/149_generic_class_base_copy_constraint.by" ]; then
        run_expected_fail_with_output "$f" "requires Copy, found 'str'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/150_generic_class_base_unknown_argument.by" ]; then
        run_expected_fail_with_output "$f" "type 'MissingType' in generic base 'Parent' was not found" "$BY" check "$f"
    elif [ "$f" = "tests/negative/151_generic_class_base_nested_argument_arity.by" ]; then
        run_expected_fail_with_output "$f" "type 'Container' expects 1 type argument(s), but 2 provided" "$BY" check "$f"
    elif [ "$f" = "tests/negative/32_unclosed_string_interpolation.by" ]; then
        run_expected_fail_with_output "$f" "unterminated string interpolation" "$BY" check "$f"
    elif [ "$f" = "tests/negative/33_unsupported_string_interpolation_type.by" ]; then
        run_expected_fail_with_output "$f" "string interpolation does not support" "$BY" check "$f"
    elif [ "$f" = "tests/negative/34_aliasing_two_mutable_borrows.by" ]; then
        run_expected_fail_with_output "$f" "already mutably borrowed" "$BY" check "$f"
    elif [ "$f" = "tests/negative/35_aliasing_shared_and_mutable_borrow.by" ]; then
        run_expected_fail_with_output "$f" "already borrowed immutably" "$BY" check "$f"
    elif [ "$f" = "tests/negative/36_borrowed_reference_return.by" ]; then
        run_expected_fail_with_output "$f" "functions cannot return borrowed references yet" "$BY" check "$f"
    elif [ "$f" = "tests/negative/37_borrowed_local_storage.by" ]; then
        run_expected_fail_with_output "$f" "borrowed references cannot be stored by assignment yet" "$BY" check "$f"
    elif [ "$f" = "tests/negative/38_borrowed_field_storage.by" ]; then
        run_expected_fail_with_output "$f" "borrowed references cannot be stored in" "$BY" check "$f"
    elif [ "$f" = "tests/negative/39_borrowed_value_reassigned_as_owned.by" ]; then
        run_expected_fail_with_output "$f" "borrowed references cannot be stored by assignment" "$BY" check "$f"
    elif [ "$f" = "tests/negative/40_borrowed_argument_aggregate_escape.by" ]; then
        run_expected_fail_with_output "$f" "this call has no verified non-escaping borrow parameter" "$BY" check "$f"
    elif [ "$f" = "tests/negative/41_borrowed_collection_element_escape.by" ]; then
        run_expected_fail_with_output "$f" "cannot return a borrowed value as owned" "$BY" check "$f"
    elif [ "$f" = "tests/negative/42_borrowed_argument_unknown_method.by" ]; then
        run_expected_fail_with_output "$f" "this call has no verified non-escaping borrow parameter" "$BY" check "$f"
    elif [ "$f" = "tests/negative/95_borrowed_value_cast_return.by" ]; then
        run_expected_fail_with_output "$f" "cannot return a borrowed value as owned" "$BY" check "$f"
    elif [ "$f" = "tests/negative/96_borrowed_value_cast_storage.by" ]; then
        run_expected_fail_with_output "$f" "borrowed references cannot be stored in local variables" "$BY" check "$f"
    elif [ "$f" = "tests/negative/97_borrowed_value_cast_function_escape.by" ]; then
        run_expected_fail_with_output "$f" "this call has no verified non-escaping borrow parameter" "$BY" check "$f"
    elif [ "$f" = "tests/negative/98_borrowed_pointer_collection_escape.by" ]; then
        run_expected_fail_with_output "$f" "this call has no verified non-escaping borrow parameter" "$BY" check "$f"
    elif [ "$f" = "tests/negative/99_borrowed_pointer_aggregate_escape.by" ]; then
        run_expected_fail_with_output "$f" "cannot return a borrowed value as owned" "$BY" check "$f"
    elif [ "$f" = "tests/negative/100_borrowed_pointer_field_escape.by" ]; then
        run_expected_fail_with_output "$f" "borrowed references cannot be stored by assignment" "$BY" check "$f"
    elif [ "$f" = "tests/negative/101_defer_borrowed_pointer_escape.by" ]; then
        run_expected_fail_with_output "$f" "this call has no verified non-escaping borrow parameter" "$BY" check "$f"
    elif [ "$f" = "tests/negative/102_nested_borrowed_pointer_escape.by" ]; then
        run_expected_fail_with_output "$f" "this call has no verified non-escaping borrow parameter" "$BY" check "$f"
    elif [ "$f" = "tests/negative/103_copy_owned_option.by" ]; then
        run_expected_fail_with_output "$f" "cannot copy an Option with a non-Copy payload; consume it once with unwrap or match" "$BY" check "$f"
    elif [ "$f" = "tests/negative/43_borrowed_parameter_stored_by_method.by" ]; then
        run_expected_fail_with_output "$f" "borrowed references cannot be stored by assignment" "$BY" check "$f"
    elif [ "$f" = "tests/negative/53_tuple_destructure_scalar.by" ]; then
        run_expected_fail_with_output "$f" "tuple destructuring requires a tuple value" "$BY" check "$f"
    elif [ "$f" = "tests/negative/54_tuple_rhs_single_diagnostic.by" ]; then
        run_expected_fail_with_output "$f" "1 error(s)" "$BY" check "$f"
    elif [ "$f" = "tests/negative/55_mutable_assignment_type_mismatch.by" ]; then
        run_expected_fail_with_output "$f" "cannot assign value of type 'str' to 'i32'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/56_compound_assignment_type_mismatch.by" ]; then
        run_expected_fail_with_output "$f" "cannot assign value of type 'str' to 'i32'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/57_tuple_destructure_arity.by" ]; then
        run_expected_fail_with_output "$f" "tuple destructuring expects 3 value(s), found 2" "$BY" check "$f"
    elif [ "$f" = "tests/negative/58_class_field_assignment_type_mismatch.by" ]; then
        run_expected_fail_with_output "$f" "cannot assign value of type 'str' to 'i32'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/59_tuple_destructure_element_type_mismatch.by" ]; then
        run_expected_fail_with_output "$f" "cannot assign value of type 'str' to 'i32'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/60_list_element_assignment_type_mismatch.by" ]; then
        run_expected_fail_with_output "$f" "cannot assign value of type 'str' to 'i32'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/61_borrowed_alias_remove_other_index.by" ]; then
        run_expected_fail_with_output "$f" "cannot mutate collection while borrowed alias" "$BY" check "$f"
    elif [ "$f" = "tests/negative/62_borrowed_alias_loop_backedge.by" ]; then
        run_expected_fail_with_output "$f" "cannot mutate collection while borrowed alias" "$BY" check "$f"
    elif [ "$f" = "tests/negative/63_borrowed_alias_stale_constant_index.by" ]; then
        run_expected_fail_with_output "$f" "cannot mutate collection while borrowed alias" "$BY" check "$f"
    elif [ "$f" = "tests/negative/64_borrowed_alias_clear.by" ]; then
        run_expected_fail_with_output "$f" "cannot mutate collection while borrowed alias" "$BY" check "$f"
    elif [ "$f" = "tests/negative/65_list_remove_at_non_integer.by" ]; then
        run_expected_fail_with_output "$f" "list method 'remove_at' expects an integer index" "$BY" check "$f"
    elif [ "$f" = "tests/negative/66_list_pop_wrong_arity.by" ]; then
        run_expected_fail_with_output "$f" "list method 'pop' expects 0 argument(s), got 1" "$BY" check "$f"
    elif [ "$f" = "tests/negative/67_list_remove_at_wrong_arity.by" ]; then
        run_expected_fail_with_output "$f" "list method 'remove_at' expects 1 argument(s), got 0" "$BY" check "$f"
    elif [ "$f" = "tests/negative/68_list_pop_optional_result.by" ]; then
        run_expected_fail_with_output "$f" "type mismatch: expected 'i32', found 'Option<i32>'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/69_constructor_early_return.by" ]; then
        run_expected_fail_with_output "$f" "constructors cannot return before initialization completes" "$BY" check "$f"
    elif [ "$f" = "tests/negative/70_constructor_error_propagation.by" ]; then
        run_expected_fail_with_output "$f" "constructors cannot propagate errors" "$BY" check "$f"
    elif [ "$f" = "tests/negative/71_constructor_uninitialized_field.by" ]; then
        run_expected_fail_with_output "$f" "field 'value' is not initialized on every constructor path" "$BY" check "$f"
    elif [ "$f" = "tests/negative/72_constructor_field_initialized_in_one_branch.by" ]; then
        run_expected_fail_with_output "$f" "field 'value' is not initialized on every constructor path" "$BY" check "$f"
    elif [ "$f" = "tests/negative/73_constructor_compound_assignment_uninitialized_field.by" ]; then
        run_expected_fail_with_output "$f" "field 'value' is not initialized on every constructor path" "$BY" check "$f"
    elif [ "$f" = "tests/negative/74_constructor_uninitialized_inherited_field.by" ]; then
        run_expected_fail_with_output "$f" "constructor must begin with super(...)" "$BY" check "$f"
    elif [ "$f" = "tests/negative/75_fieldless_child_missing_super.by" ]; then
        run_expected_fail_with_output "$f" "constructor must begin with super(...)" "$BY" check "$f"
    elif [ "$f" = "tests/negative/76_variadic_borrow_escape.by" ]; then
        run_expected_fail_with_output "$f" "cannot return a borrowed value as owned" "$BY" check "$f"
    elif [ "$f" = "tests/negative/77_variadic_argument_type.by" ]; then
        run_expected_fail_with_output "$f" "expects 'i32', found 'str'" "$BY" check "$f"
    elif [ "$f" = "tests/negative/78_variadic_move_non_copy.by" ]; then
        run_expected_fail_with_output "$f" "variadic move parameters currently require a Copy element type" "$BY" check "$f"
    elif [ "$f" = "tests/negative/79_extern_variadic_abi.by" ]; then
        run_expected_fail_with_output "$f" "extern variadic functions are unsupported" "$BY" check "$f"
    elif [ "$f" = "tests/negative/80_variadic_parameter_not_final.by" ]; then
        run_expected_fail_with_output "$f" "variadic parameter must be the final parameter" "$BY" check "$f"
    elif [ "$f" = "tests/negative/81_variadic_parameter_default.by" ]; then
        run_expected_fail_with_output "$f" "variadic parameter cannot have a default" "$BY" check "$f"
    elif [ "$f" = "tests/negative/82_closure_capture_not_supported.by" ]; then
        run_expected_fail_with_output "$f" "closure capture of local variable 'offset' is not supported yet" "$BY" check "$f"
    elif [ "$f" = "tests/negative/83_variadic_list_escape.by" ]; then
        run_expected_fail_with_output "$f" "cannot return a borrowed value as owned" "$BY" check "$f"
    elif [ "$f" = "tests/negative/84_variadic_function_value.by" ]; then
        run_expected_fail_with_output "$f" "variadic functions cannot be used as values yet" "$BY" check "$f"
    elif [ "$f" = "tests/negative/85_borrowed_value_indirect_call.by" ]; then
        run_expected_fail_with_output "$f" "this call has no verified non-escaping borrow parameter" "$BY" check "$f"
    elif [ "$f" = "tests/negative/104_copy_option_into_some.by" ]; then
        run_expected_fail_with_output "$f" "cannot copy an Option with a non-Copy payload" "$BY" check "$f"
    else
        run_expected_fail "$f" "$BY" check "$f"
    fi
done

echo "-- expected runtime failures --"
for f in tests/runtime-fail/*.by; do
    [ -e "$f" ] || continue
    run_expected_runtime_fail "$f" "$BY" run "$f"
done

echo "-- tests root --"
for f in tests/syntax_comprehensive*.by; do
    [ -e "$f" ] || continue
    run_one "$f" "$BY" run "$f"
done

echo "-- std checks --"
for f in std/*.by; do
    [ -e "$f" ] || continue
    run_one "$f" "$BY" check "$f"
done

echo "-- examples --"
for f in examples/*.by; do
    [ -e "$f" ] || continue
    run_one "$f" "$BY" run "$f"
done

echo "-- project lifecycle --"
PROJECT_TMP="$(mktemp -d "${TMPDIR:-/tmp}/byle-project.XXXXXX")"
cleanup_e2e() {
    rm -rf "$PROJECT_TMP"
    [ -z "${PACKAGE_TMP:-}" ] || rm -rf "$PACKAGE_TMP"
    [ -z "${INSTALL_TMP:-}" ] || rm -rf "$INSTALL_TMP"
}
trap cleanup_e2e EXIT
PROJECT_DIR="$PROJECT_TMP/app"
if "$BY" new bare "$PROJECT_DIR" >/dev/null 2>&1 \
    && mkdir -p "$PROJECT_DIR/tests" \
    && cp tests/fixtures/project_test.by "$PROJECT_DIR/tests/" \
    && (cd "$PROJECT_DIR" && "$BY" check app.by >/dev/null) \
    && (cd "$PROJECT_DIR" && "$BY" build app.by >/dev/null) \
    && (cd "$PROJECT_DIR" && "$BY" test >/dev/null) \
    && (cd "$PROJECT_DIR" && ./target/debug/app >/dev/null); then
    PASS=$((PASS + 1))
    echo "  PASS  generated project: new/check/build/test/run"
else
    FAIL=$((FAIL + 1))
    FAILED_TESTS+=("generated project lifecycle")
    echo "  FAIL  generated project: new/check/build/test/run"
fi

CONFIGURED_ENTRY_PROJECT="$PROJECT_TMP/configured-entry"
if cp -R tests/fixtures/project_configured_main "$CONFIGURED_ENTRY_PROJECT" \
    && (cd "$CONFIGURED_ENTRY_PROJECT" && "$BY" run >/dev/null) \
    && (cd "$CONFIGURED_ENTRY_PROJECT" && "$BY" build >/dev/null) \
    && (cd "$CONFIGURED_ENTRY_PROJECT" && ./target/debug/main >/dev/null); then
    PASS=$((PASS + 1))
    echo "  PASS  by.toml configured main: run/build"
else
    FAIL=$((FAIL + 1))
    FAILED_TESTS+=("by.toml configured main")
    echo "  FAIL  by.toml configured main: run/build"
fi

INSTALL_TMP="$(mktemp -d "${TMPDIR:-/tmp}/byle-installed-layout.XXXXXX")"
mkdir -p "$INSTALL_TMP/bin" "$INSTALL_TMP/lib" "$INSTALL_TMP/std"
cp "$BY" "$INSTALL_TMP/bin/by"
cp "$RUNTIME_LIB" "$INSTALL_TMP/lib/libbyc_runtime.a"
cp -R std/. "$INSTALL_TMP/std/"
if [ -d "$BY_DIR/lib" ]; then
    cp -R "$BY_DIR/lib/." "$INSTALL_TMP/lib/"
fi
if [ "$(uname -s)" = "Darwin" ] && command -v install_name_tool >/dev/null 2>&1; then
    for dylib in "$INSTALL_TMP"/lib/lib*.dylib; do
        [ -f "$dylib" ] || continue
        libname="$(basename "$dylib")"
        install_name_tool \
            -change "@executable_path/lib/$libname" \
            "@executable_path/../lib/$libname" \
            "$INSTALL_TMP/bin/by"
    done
    if [ -d "$BY_DIR/lib" ]; then
        codesign --force --sign - "$INSTALL_TMP/bin/by" >/dev/null
    fi
fi
if (cd "$PROJECT_TMP" && "$INSTALL_TMP/bin/by" run "$ROOT/tests/fixtures/installed_std.by" >/dev/null); then
    PASS=$((PASS + 1))
    echo "  PASS  installed layout: bundled std import and runtime"
else
    FAIL=$((FAIL + 1))
    FAILED_TESTS+=("installed std/runtime layout")
    echo "  FAIL  installed layout: bundled std import and runtime"
fi

echo "-- local package registry --"
PACKAGE_TMP="$(mktemp -d "${TMPDIR:-/tmp}/byle-registry.XXXXXX")"
cp -R tests/fixtures/registry/demo "$PACKAGE_TMP/"
tar -czf "$PACKAGE_TMP/demo/1.0.0.tar.gz" \
    -C "$PACKAGE_TMP/demo/1.0.0" by.toml src
PACKAGE_DIR="$PACKAGE_TMP/app"
if "$BY" new bare "$PACKAGE_DIR" >/dev/null 2>&1 \
    && (cd "$PACKAGE_DIR" && BYLE_REGISTRY="file://$PACKAGE_TMP" BY_HOME="$PACKAGE_TMP/home" \
        "$BY" add demo@1.0.0 >/dev/null) \
    && test -f "$PACKAGE_DIR/by.lock" \
    && test -f "$PACKAGE_DIR/std/demo/lib.by" \
    && (cd "$PACKAGE_DIR" && BYLE_REGISTRY="file://$PACKAGE_TMP" BY_HOME="$PACKAGE_TMP/home" \
        "$BY" install >/dev/null); then
    PASS=$((PASS + 1))
    echo "  PASS  local registry: add/resolve/lock/install"
else
    FAIL=$((FAIL + 1))
    FAILED_TESTS+=("local package registry")
    echo "  FAIL  local registry: add/resolve/lock/install"
fi

echo
echo "=================================="
echo "PASS: $PASS   FAIL: $FAIL"
if [ "$FAIL" -gt 0 ]; then
    echo "Fallidos:"
    for t in "${FAILED_TESTS[@]}"; do
        echo "  - $t"
    done
    exit 1
fi
if [ "$PASS" -eq 0 ]; then
    echo "ERROR: no se ejecutó ninguna prueba E2E"
    exit 1
fi
echo "OK"
