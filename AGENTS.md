# Byle Monorepo — Agent Context

This file is a navigation guide, not a statement that all language features
are stable. The normative syntax overview is
[`docs/15-byle-syntax-reference.md`](docs/15-byle-syntax-reference.md); its
known gaps and test evidence live in [`tests/SYNTAX_CHECKLIST.md`](tests/SYNTAX_CHECKLIST.md).

## Quick commands

```sh
cargo build --release -p byc_runtime --locked
cargo build --release --bin by --locked
cargo test --workspace --locked
cargo clippy --workspace --locked -- -D warnings
./scripts/test-by.sh ./target/release/by
bash scripts/test-wasm.sh
by run examples/hello.by
by check packages/http/src/lib.by
by test packages/http/tests/test_http.by
by add http
by new myapp
```

The broad release gate is `./scripts/pre-release-check.sh`; it requires
`cargo-audit`, the `wasm32-unknown-unknown` Rust target, `wasm-ld`, and Node.js.
It performs migration hygiene checks plus native builds/tests and a WASM smoke
run. Passing it means the tests in that gate passed on the current host, not
that every API or target is bug-free.

## Repository map

```text
crates/byc_frontend/       lexer and parser
crates/byc_core/           AST, diagnostics and semantic type representations
crates/byc_hir/            desugaring
crates/byc_semantic/       scopes, type checking, borrow analysis, contracts
crates/byc_mir/             lowering, MIR and optimizations
crates/byc_backend/         native code generation and linking
crates/byc_driver/          compilation pipeline and module expansion
crates/byc_cli/             `by` command-line tool
crates/byc_runtime/         native Rust runtime/FFI
crates/byc_runtime_wasm/    WebAssembly runtime
crates/byc_tools/           LSP, formatter and package manager
crates/byc_ui/              experimental UI compiler/runtime
std/                        Byle standard-library wrappers
docs/                       language, library, project and package docs
tests/                      syntax, negative, regression and std E2E tests
```

The VS Code extension is maintained outside this repository in `byle-vscode`.

## Syntax ownership

Read [`docs/15-byle-syntax-reference.md`](docs/15-byle-syntax-reference.md)
before writing or proposing Byle syntax. The parser and examples must also be
checked; never infer Byle syntax from Python, Rust, C#, or another language.
The language author owns syntax decisions. If a requested form conflicts with
the normative reference or parser, explain the discrepancy and get the intended
rule before inventing a replacement. Inheritance and contract conformance use
`::`, for example `class Child :: Parent, Drawable:` and
`class Shape :: Drawable:`. The formatter and docs must emit those forms.

## Standard-library inventory

The 22 modules under `std/` are indexed at
[`docs/04-standard-library/README.md`](docs/04-standard-library/README.md).
The inventory is not proof of full behavioral coverage. Current dedicated
runtime E2E files include `tests/std_bytes.by`, `tests/std_cli.by`,
`tests/std_log.by`, `tests/std_csv.by`, `tests/std_sync.by`,
`tests/std_json.by`,
`tests/std_str.by`, `tests/std_math.by`, `tests/std_time.by`,
`tests/std_fs_path.by`, `tests/std_path.by`, `tests/std_regex.by`,
`tests/std_random.by`, `tests/std_crypto.by`, `tests/std_url.by`,
`tests/std_process.by`, `tests/std_net.by`, `tests/std_thread.by`,
`tests/std_io.by`, `tests/std_testing.by`, and `tests/std_task.by`;
intentional process-abort cases are listed in `tests/runtime-fail/`. Focused
runtime regressions protect URL
handles and parallel iteration. `tests/wasm_smoke.by` checks a narrow subset of
the WASM runtime through Node.js. These tests are representative, not
exhaustive; filesystem E2E covers create, write, read,
file metadata, copy, rename, listing and deletion.

## Known gaps — do not claim as complete

- `final class` is preserved in AST and inheritance from it is rejected;
  E2E also confirms ordinary classes remain extensible. Broader interactions
  with abstract classes and contracts still need coverage.
- Abstract-class fields/defaults and concrete methods are lowered to subclasses;
  direct instantiation is rejected. Implicit `this` carries the declaring
  class type, including generic arguments; parser and E2E regressions cover it.
  Return of an owned `this` field is rejected unless cloned, including local
  aliases and reassignments. Generic field returns require `T: Copy`; class
  literals and positional constructors are checked. E2E covers synthesized
  constructors, explicit parameter-to-field copies, and an explicit generic
  constructor with conditional observable field initialization. Parent
  constructor chaining uses `super(...)`; fixtures 61–68 cover explicit,
  defaulted, inherited-argument and multilevel cases, while negative fixture 75
  rejects omission when a parent requires arguments. `tests/syntax/74_parameter_dependent_defaults.by` covers defaults in free
  functions, instance and static methods (including `this`), `super.method()`
  calls, and positional and behavioral parent constructors that reference
  earlier parameters.
  Broader constructor ownership/inheritance interactions remain unverified.
  The 2026-12-18 ARM64 pre-release gate passed after numeric-cast and operator
  overload checker fixes: locked workspace tests, strict Clippy, RustSec audit
  with no findings across 165 dependencies, release build, 290/290 native E2E
  cases, allocator-instrumented cleanup and WASM smoke. Fixtures 84–86 exercise
  integer limits, signed/unsigned casts, `f32`/`f64` comparisons, and SSA and
  fallback codegen. Fixture 85 executes all eleven binary operator overloads;
  negative fixtures 113–127 reject invalid binary, unary and indexing
  overload signatures. Fixture 86 covers unary negation/logical-not, index
  reads, index writes and setter-only classes. Fixture 88 verifies generic
  class `op_eq`, `op_not`, `op_index` and `op_index_set` lowering for
  `Box<i32>`; negative fixture 128 rejects an operand of `Box<str>`. Fixture
  89 verifies inherited binary, unary and indexing overloads across two
  inheritance levels and selects the nearest override. Implicit subclass to
  base operand conversion remains unsupported. Fixture 90 verifies inherited
  contract implementation and override dispatch through contract parameters.
  Two isolated ARM64 bundles
  matched SHA-256
  `1ceb999373911213393989cf1504489519bed541b443a42e97ae38c9b40b0971`; the
  extracted CLI passed `--version`, `--help`, `examples/hello.by`, fixtures
  85–90, and `tests/std_math.by`. Fixture 87 executes ten compound assignments
  and checks right-associative exponentiation. Parser tests cover precedence
  groups and associativity. Broader generic parameter shapes and other targets
  remain unverified. The linker emitted a
  Homebrew `libunwind` warning; allocator instrumentation linked objects built
  for macOS 27.3 into a target configured for 27.0.
  Generic methods on non-generic classes and generic methods on generic class
  receivers are specialized at call sites; fixtures 92 and 93 cover scalar,
  list and class-parameter returns, while negatives 139–142 cover inference
  and `Copy` rejection. Generic class receiver methods and their concrete
  return types are also covered by fixtures 83 and 109. Fixture 80
  exercises owned-struct transfer through list removal on native.
- `super.method()` dispatches to the immediate parent; E2E covers multiple
  levels, arguments, overrides and fallible propagation.
- `^&T` mutable references are E2E-tested for signed/unsigned integer widths,
  `f32`, `f64`, `bool` and Unicode `char` on native and WASM. This verifies
  scalar read/write lowering and width-specific runtime helpers. Same-call
  alias checks reject two mutable borrows and shared+mutable of one local;
  two shared scalar borrows are also E2E-covered. This does not establish
  general aliasing/lifetime safety across statements, branches, escapes or
  heap-aggregate references.
- Shared `&str` parameters are E2E-tested for local values, literals and
  two-argument calls in `tests/syntax/41_shared_string_borrow.by`. Function
  return types containing borrows are rejected, including aliases and wrapped
  types; `tests/negative/36_borrowed_reference_return.by` covers the diagnostic
  and `tests/syntax/42_clone_borrowed_return.by` the owned-clone alternative.
  Borrowed storage types in locals, struct/class fields, enum payloads,
  properties and contract returns are also rejected in the checker; direct
  local/collection storage (including `match` expression results) and
  field/payload/contract cases are covered by negative fixture 37/38. Borrow
  provenance also follows `&T` parameters through local aliases and rejects
  reassigning/returning them as owned
  (`tests/negative/39_borrowed_value_reassigned_as_owned.by`). This also
  rejects passing borrowed values to owned parameters, class constructors and
  known collection mutators; fixture 40 covers a class field and list insert.
  Indexed non-`Copy` elements propagate borrow provenance (fixture 41); copied
  scalar indexing remains allowed (syntax fixture 43).
  Unresolved methods and `extern fn` calls with direct borrowed arguments are rejected
  (fixtures 42 and 44), and method assignment cannot store a borrowed parameter
  (fixture 43). Indirect function-value calls reject borrowed arguments because
  function types do not yet preserve no-escape parameter contracts (negative
  fixture 85). Borrowed values cast to `ptr` cannot be returned, stored locally,
  or passed to a Byle function taking `ptr` (negative fixtures 95–97). Fixtures
  98–100 also reject pointer escapes into lists, returned structs and mutable
  class fields; fixtures 101–102 reject deferred and nested-call escapes; syntax fixture 79 confirms deferred `&str` calls with a declared borrow remain valid. An
  explicit cast passed to an `extern fn` pointer parameter crosses the FFI
  trust boundary, whose lifetime contract is still the caller's responsibility.
  This is
  conservative, partial escape prevention,
  not general lifetime or alias safety: indirect escapes through control flow,
  calls and other aggregate paths remain unverified.
- Top-level imports expose only public declarations. E2E checks private and
  protected member rejection across modules and protected access from a
  subclass; do not treat visibility as a security boundary until all access
  paths and module combinations are covered.
- Contract checking validates parameters/return types, inherited methods,
  abstract declarations, and multiple contracts. Synchronous dynamic dispatch
  through contract parameters is E2E-tested for two methods, arguments, `i32`/
  `str` returns and two implementations in `tests/syntax/24_contract_dispatch.by`.
  Contract parameters are borrowed views: storing them locally or returning
  them as owned is rejected, and returning a concrete implementer as a contract
  is unsupported (`tests/negative/111_contract_values_escape.by`). Async/
  escaping lifetimes and broader ABI/ownership behavior remain unsupported or
  unverified.
- Nested generic closers `>>` are supported by the type parser and E2E-tested.
- Generic class receivers such as `Cell<T>` specialize declared field/method
  types from the concrete receiver; E2E fixtures 83 and negative 109 cover the
  getter return type. Methods with their own type parameters are monomorphized
  for non-generic and generic classes (fixtures 92/93). Generic-child base
  forwarding is covered for inherited dispatch and a concrete `str` field by
  fixtures 98/99; concrete generic parents with `i32`, owned `str`, and nested
  `[i32]` are covered by fixtures 95–97. The allocator fixture
  `tests/allocator/generic_parent_cleanup.by` checks inherited owned fields.
  Generic contracts, broader ownership/layout interactions, and every
  type-parameter shape remain unverified.
- `match` exhaustiveness is checked for bool, Option, Result/`T!`, and declared
  enums; open domains require a wildcard or identifier arm. Guards do not count
  toward exhaustiveness and duplicate/after-exhaustive arms are diagnosed.
  Fixture 76 exercises these domains and negatives 88–90 cover missing cases,
  missing open-domain fallback, and duplicate arms. Payload-subpattern and
  range-overlap exhaustiveness remain unverified.
- User-defined variadic functions pack the remaining arguments into `[T]`;
  E2E fixtures 69–70 cover empty/multiple calls, trailing arguments, a
  defaulted fixed parameter and 1,000 repeated calls with borrowed strings.
  Negative fixtures 76–81 and 83–84 cover borrowed escapes, element types,
  non-Copy moves, final position, defaults, extern ABI, returning the temporary
  argument list and rejecting variadic function values. Owned `^...` elements,
  C variadic extern functions and variadic function values remain unsupported.
- Closures currently lower to a bare function address without an environment.
  E2E fixture 71 invokes a non-capturing closure; capturing an outer local is
  rejected by negative fixture 82. Do not claim lexical capture until the
  closure ABI carries an environment.
- Async lowering/runtime supports zero or one explicit parameter; E2E covers
  direct awaits of both zero- and one-argument integer functions, and multiple
  parameters are rejected. Async remains experimental: direct awaited calls
  release their handle; retained/detached handles require `Task.release`, and
  cross-thread ownership transfer remains unverified. See
  `docs/05-runtime/scheduler.md`.
- `none` is optional absence; `null` is a distinct raw-pointer null literal.
  `never` is not implemented as a type.
- `defer call(...)` is scoped to its lexical block and runs in LIFO order on
  normal block exit; return, error propagation, break and continue run cleanup
  for blocks they leave. Loop bodies register cleanup per iteration. Fixtures
  75 and 77 cover return-value evaluation, propagation, LIFO, normal exit,
  nested-loop exits and return through nested scopes. Panic cleanup, closures
  and general RAII guarantees remain unverified.
- `[T]` is canonical; `{T}` and `list<T>` normalize to the same list AST for
  compatibility.
- String interpolation converts `str`, integer, float, bool and Unicode `char`
  values; unsupported types are rejected. E2E verifies one-time left-to-right
  evaluation of effectful parts and rejects an unclosed opening brace. Complex
  `.to_str()` interpolation, closures/control flow inside parts and multiline
  interpolation remain unverified.
- Direct owning enum payloads (including `str` and native collection handles)
  are dropped according to the active discriminant; the WASM runtime directly
  supports `str` and list payload destructors. Enum payloads that are user
  struct/enum values are heap-copied into stable storage and use generated
  recursive drop glue on native and WASM; class payloads with owned fields are also heap-copied and cleaned through generated glue.
  `tests/syntax/72_enum_aggregate_payload_cleanup.by` and
  `tests/syntax/73_enum_class_payload_cleanup.by` exercise nested struct/enum
  fields, derived class payloads with owned strings, inherited fields/methods,
  subclass methods, active/inactive variants, pattern access and cleanup. The WASM smoke covers struct and class payloads. Runtime
  helper tests count exactly one callback dispatch for the active variant. MIR
  emits recursive cleanup for known owning struct/class fields and direct enum fields. The MIR regression
  `nested_aggregate_cleanup_emits_one_drop_per_owned_leaf` checks one generated
  destructor per owning leaf; native and WASM runtime unit tests also count
  exactly one deallocation for an active enum `str` payload and none for an
  inactive variant. `tests/allocator/enum_class_payload_cleanup.by` also
  measures balanced runtime allocation/deallocation totals for a class nested
  in an enum payload and returned struct. This is one compiled native shape,
  not exactly-once proof for every payload/aggregate combination or WASM.
  `tests/syntax/35_enum_inside_aggregate_cleanup.by`
  verifies native return of an aggregate containing both an owning enum payload
  and a scalar variant; the WASM smoke also constructs and returns an aggregate
  containing an owned enum `str`. `tests/syntax/44_partial_struct_propagation.by`
  and `pipeline::tests::partially_built_struct_drops_owned_fields_before_result_propagation`
  cover an owned field followed by a failing `Result!` initializer; the MIR test
  requires cleanup on the error return while success transfers the completed
  aggregate. `tests/syntax/45_partial_class_default_propagation.by` and
  `pipeline::tests::class_default_error_drops_previously_evaluated_owned_field`
  cover a fallible class field default after an owned explicit field and require
  the same error-path cleanup. The source E2E fixtures are not allocator-
  instrumented; `tests/allocator/partial_initialization_cleanup.by` separately
  verifies aggregate allocation/deallocation balance after struct error,
  struct success, and class-default error paths return. This does not prove
  exactly-once freeing per pointer or cover all partial constructor shapes.
  Mutable `str` and list field replacement is covered by
  `tests/syntax/46_owned_field_replacement.by` and a MIR regression. Constructor
  partial initialization beyond the measured struct/class `Result` paths,
  replacements of other owning field types and aliasing remain unverified.
  Lexical `defer` exits through loop break/continue are
  covered by fixture 77; panic cleanup remains unverified.
- Direct owned list elements with runtime destructors are transferred by
  `push`/`insert`, replaced through both `items[index] = value` and
  `items.set(index, value)`, and destroyed when their list is released.
  `items.clear()` destroys supported owned elements and keeps the list reusable;
  `tests/syntax/56_owned_list_clear.by`, native/WASM runtime deallocation tests,
  and the WASM smoke cover strings, nested string lists, and an owned struct
  with a `str` field. Generated callbacks recursively drop supported owned
  fields and release the struct backing allocation. The native E2E fixture 59
  covers list construction, indexing, replacement, clear, reuse and teardown;
  the WASM smoke covers construction, indexing, replacement, clear and reuse.
  Native fixture 80 verifies ownership transfer and field values through
  `pop()`, `pop_first()` and `remove_at()` for an owned struct with a `str`
  field; the E2E runner repeats it ten times. This does not establish support
  for every aggregate field/container type or enum payloads. The allocator
  fixture `tests/allocator/owned_aggregate_list_removal.by` measures balanced
  allocation/deallocation totals for all three removal paths after their
  function scopes exit. This is aggregate balance evidence, not per-pointer
  exactly-once proof or support for every aggregate shape.
  `pop()`, `pop_first()` and `remove_at(index)` return `Option<T>`: `Some`
  transfers the element ownership and empty/out-of-range removal returns
  `none`. Native and WASM tests cover absence, negative/out-of-range indices,
  zero as a present value, strings and nested lists; the WASM smoke executes
  all three operations. `unwrap()` uses the WASM assertion trap on absence.
  `tests/syntax/81_option_owned_aggregate_transfer.by` covers aggregate payload
  extraction through `unwrap`, `unwrap_or`, `??`, `match`, direct optional
  assignment and an optional function return; fixture 103 rejects inferred or
  annotated copies and by-value function arguments for Options with non-Copy
  payloads. Negative fixture 104 rejects copying a named owned Option into
  nested `some`.
  That call form is currently rejected until ownership-aware parameter lowering
  exists. Aggregate Option payloads use a heap wrapper, which is freed when
  extracted or dropped at scope exit. Syntax fixture 82 covers extraction and
  scope cleanup for Options stored in struct and class fields; the E2E runner
  repeats it ten times. It also covers nested Option payloads in a local and
  struct field. `scripts/test-allocator-cleanup.sh` compiles the native runtime
  with optional allocation counters and verifies balanced totals for local,
  struct-field, class-field and nested local/field Options, plus owned-struct
  removal via `pop`, `pop_first` and `remove_at`. A MIR optimizer test
  ensures stores of aggregate owners remain visible until BorrowAnalysis adds
  cleanup. This is aggregate balance evidence, not per-pointer exactly-once
  proof. Other nested generic combinations and all control-flow exits remain
  unverified.
  `tests/syntax/58_scalar_struct_list_cleanup.by` covers freeing scalar-only
  struct backing allocations during clear and subsequent list reuse.
  `tests/syntax/59_owned_struct_list_cleanup.by`, the WASM smoke, and native/
  WASM runtime callback tests cover a struct with an owned `str` field during
  replacement, clear, reuse, and list destruction. The compiler emits an
  element drop callback for supported owned aggregate fields. Other owned field
  types, nested aggregate/container combinations, enum list elements, and
  aggregate ownership transfer through removal is verified for this struct
  shape by `tests/syntax/80_owned_aggregate_list_removal.by`; other owned field
  types and nested aggregate/container combinations remain unverified.
  `tests/syntax/47_owned_list_element_replacement.by` covers owned `str`;
  `tests/syntax/48_nested_owned_list_cleanup.by` and the WASM smoke cover
  nested list replacement, access through a local borrowed alias, and cleanup
  for chains ending in owned strings. Fixtures 47/48 reject direct and
  branch-spanning alias invalidation; negative fixtures 49/50 cover nested and
  transitive invalidation. Syntax fixtures 49/50 permit a dead alias before
  mutation and mutation of the aliased inner list; syntax fixture 51 permits a
  constant-index mutation of a different outer slot. Runtime tests count exact
  native cleanup. Borrowed elements are rejected for both
  setter forms (`tests/negative/45_borrowed_list_element_reinsert.by` and
  `tests/negative/46_borrowed_list_element_set.by`). For constant-index list
  replacement, the checker distinguishes a known different slot. Removal
  shifts later elements and invalidates live element aliases regardless of
  index (`tests/negative/61_borrowed_alias_remove_other_index.by`); syntax
  fixture 55 permits removal after the alias is dead. Dynamic indices (negative
  fixture 51); negative fixture 63 confirms a mutable index reassigned from a
  function result also remains conservative. Dictionary mutation and joins
  with alias reassignment remain conservative. Negative fixture 52 ensures a
  reassignment inside one branch cannot hide the pre-branch alias origin;
  sequential reassignment is covered by syntax fixture 52. Negative fixture
  62 covers a live alias read before mutation on the next loop iteration; the
  future-use walk must revisit a loop block from its beginning. Other loop
  joins and path-sensitive lifetime cases remain unverified.
  Aggregate list elements, nested lists containing unsupported runtime
  containers, complex control-flow joins, indirect mutation calls, and all
  collection mutation paths are not generally verified. Mutation of the
  aliased inner collection remains valid and is covered by fixture 50.

See the checklist for evidence and required tests. Update this list only when
the implementation and tests change, not merely when a feature is documented.

## Development guidance

Use the focused project skills under [`.agents/skills/`](.agents/skills/) for
work that matches their scope:

| Skill | Use for |
|---|---|
| `byle-language-engineering` | Syntax, type-system, semantic, or cross-pipeline language changes and design decisions. |
| `rust-compiler-engineering` | Rust compiler, runtime, backend, CLI, and crate-boundary implementation. |
| `byle-memory-safety` | Ownership, borrowing, cleanup, allocation, raw pointers, FFI, or target memory behavior. |
| `byle-testing-evidence` | Choosing tests, validation, security/target evidence, and progress reports. |
| `byle-documentation-curation` | Reconciling or simplifying documentation and checking its authority/status. |

For a language change, trace lexer → parser/AST → semantic analysis → HIR/MIR
→ backend/runtime → CLI as relevant. Add positive and negative tests, then a
`.by` end-to-end case where applicable. For standard-library changes, test
wrapper signatures and runtime behavior, including errors and resource
cleanup. Validate affected targets separately and state exact commands and
gaps; a green aggregate count is not proof of feature completeness.
