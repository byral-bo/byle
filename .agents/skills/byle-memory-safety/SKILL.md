---
name: byle-memory-safety
description: Work on Byle ownership, borrowing, moves, cleanup, runtime allocation, raw pointers, FFI, or native/WASM memory behavior. Use whenever a change can affect resource lifetime or memory safety.
---

# Byle ownership and memory safety

Treat memory safety as a property to establish for a specific type, path, and
target—not as a consequence of syntax or project intent. The current checker
is partial and must not be described as equivalent to Rust's borrow checker.

## Trace the actual ownership path

1. Inspect `is_move_type` in `crates/byc_mir/src/mir/mod.rs` and the relevant
   transfer/alias logic in `crates/byc_mir/src/borrow_analysis/`.
2. Trace lowering and backend representation for the exact value shape:
   scalar, runtime handle, struct/class, enum payload, collection element,
   `Option`, or `Result`.
3. Follow the destructor/allocator path in both `crates/byc_runtime/` and
   `crates/byc_runtime_wasm/` when both targets are in scope.
4. Check every exit that matters: normal scope exit, move/return, early return,
   `Result!` propagation, branch joins, loop iteration, replacement, removal,
   `defer`, and active versus inactive enum payloads.

## Evidence requirements

- Add a regression that fails without the fix and tests the observable
  ownership behavior, not just an internal constant.
- Use MIR tests for generated cleanup decisions, runtime unit tests for helper
  behavior, and executable Byle tests for end-to-end transfer.
- Use allocator instrumentation when claiming aggregate allocation balance;
  that does not prove per-pointer exactly-once freeing.
- Run the native and WASM checks separately when both targets are affected.
  Do not infer WASM parity from a native result.
- State untested ownership shapes and exits. Do not expand a narrowly tested
  guarantee into a general memory-safety claim.

## FFI and raw pointers

At every FFI boundary, verify ABI types, layout, alignment, null handling,
buffer length, lifetime, ownership transfer, and thread-safety. A Byle `str`
or `ptr` is not automatically a valid C string or safe dereference. Preserve
explicit unsafe boundaries and reject borrowed-pointer escapes unless the
callee's lifetime contract is represented and enforced.

Use [byle-testing-evidence](../byle-testing-evidence/SKILL.md) to select MIR,
runtime, allocator, native E2E, and WASM evidence and to report which safety
paths remain untested.
