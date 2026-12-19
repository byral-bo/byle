#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if ! rustup target list --installed | grep -qx 'wasm32-unknown-unknown'; then
    echo "Missing Rust target wasm32-unknown-unknown; install it with: rustup target add wasm32-unknown-unknown" >&2
    exit 1
fi

if [[ -n "${WASM_LD:-}" ]]; then
    if [[ ! -x "$WASM_LD" ]]; then
        echo "WASM_LD is not executable: $WASM_LD" >&2
        exit 1
    fi
elif ! command -v wasm-ld >/dev/null 2>&1 \
    && ! command -v wasm-ld-23 >/dev/null 2>&1 \
    && ! command -v wasm-ld-22 >/dev/null 2>&1 \
    && ! command -v wasm-ld-21 >/dev/null 2>&1 \
    && ! command -v wasm-ld-20 >/dev/null 2>&1 \
    && ! command -v wasm-ld-19 >/dev/null 2>&1 \
    && ! command -v wasm-ld-18 >/dev/null 2>&1; then
    echo "Missing wasm-ld; install LLVM LLD and add wasm-ld to PATH (or set WASM_LD)." >&2
    exit 1
fi

cargo build --locked --release --bin by
cargo build --locked -p byc_runtime_wasm --target wasm32-unknown-unknown
./target/release/by build tests/wasm_smoke.by --target wasm32-unknown-unknown
./target/release/by build tests/wasm_assert_fail.by --target wasm32-unknown-unknown

node -e '
const assert = require("node:assert/strict");
const fs = require("node:fs");
const module = new WebAssembly.Module(fs.readFileSync("target/debug/wasm_smoke"));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const instance = new WebAssembly.Instance(module, {});
assert.equal(typeof instance.exports.main, "function");
assert.equal(instance.exports.main(), 20, "i64::MIN string must be 20 bytes and free successfully");
const failingModule = new WebAssembly.Module(fs.readFileSync("target/debug/wasm_assert_fail"));
const failingInstance = new WebAssembly.Instance(failingModule, {});
assert.throws(() => failingInstance.exports.main(), WebAssembly.RuntimeError,
  "unwrap(none) must trap instead of hanging or returning a fabricated value");
console.log("WASM smoke passed: main returns 20 and unwrap(none) traps");
'
