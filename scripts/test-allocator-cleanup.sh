#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

BY="${1:-$ROOT/target/release/by}"
AUDIT_DIR="$(mktemp -d "${TMPDIR:-/tmp}/byle-allocator-audit.XXXXXX")"
trap 'rm -rf "$AUDIT_DIR"' EXIT

cargo build --locked --release -p byc_runtime \
    --features allocator-stats \
    --target-dir "$AUDIT_DIR/target"

BY_RUNTIME_LIB="$AUDIT_DIR/target/release/libbyc_runtime.a" \
    "$BY" run tests/allocator/option_owned_cleanup.by
BY_RUNTIME_LIB="$AUDIT_DIR/target/release/libbyc_runtime.a" \
    "$BY" run tests/allocator/owned_aggregate_list_removal.by
BY_RUNTIME_LIB="$AUDIT_DIR/target/release/libbyc_runtime.a" \
    "$BY" run tests/allocator/partial_initialization_cleanup.by
BY_RUNTIME_LIB="$AUDIT_DIR/target/release/libbyc_runtime.a" \
    "$BY" run tests/allocator/enum_class_payload_cleanup.by
BY_RUNTIME_LIB="$AUDIT_DIR/target/release/libbyc_runtime.a" \
    "$BY" run tests/allocator/generic_parent_cleanup.by
BY_RUNTIME_LIB="$AUDIT_DIR/target/release/libbyc_runtime.a" \
    "$BY" run tests/allocator/nested_aggregate_cleanup.by

echo "PASS: instrumented Option, list removal, partial initialization, enum class, generic parent, and nested aggregate cleanup balances"
