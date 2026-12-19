---
name: rust-compiler-engineering
description: Change Rust compiler, runtime, backend, CLI, or tooling code in the Byle workspace. Use for Rust implementation, refactoring, diagnostics, FFI, dependency, and crate-boundary work.
---

# Rust compiler engineering

## Understand the owning layer

- Check the workspace and crate `Cargo.toml` files before adding dependencies
  or changing public APIs.
- Follow existing ownership: frontend parsing belongs in `byc_frontend`;
  shared syntax/source types in `byc_core`; checking in `byc_semantic`; MIR
  transforms in `byc_mir`; LLVM/linking in `byc_backend`; orchestration in
  `byc_driver`; user commands in `byc_cli`; native APIs in the runtime.
- Avoid dependency cycles and avoid implementing the same semantic rule in
  multiple layers. Prefer a typed shared representation over stringly typed
  flags when a representation change is justified.

## Rust implementation rules

- Preserve type information and make invalid states difficult to represent.
- Return actionable `Result` errors at boundaries. Do not add broad catches,
  silent fallbacks, or success-shaped defaults for failed compiler work.
- Keep panics out of user-input paths; use the repository's diagnostics and
  source spans for errors caused by Byle programs.
- Keep `unsafe` blocks small and justified by a concrete invariant. For FFI,
  document ABI, pointer validity, ownership, lifetime, nullability, and
  thread-safety assumptions at the boundary.
- Avoid unnecessary `unsafe`, `unwrap`/`expect` in production paths, casts,
  global mutable state, and new dependencies.
- Preserve deterministic compiler output and stable diagnostics where tests
  rely on them.

## Validate

Use targeted commands first, for example:

```sh
cargo test -p byc_frontend
cargo test -p byc_semantic
cargo test -p byc_mir
cargo test -p byc_backend
cargo fmt --check
```

Select the crate and test filter that cover the edit; do not run unrelated
gates by default. Escalate to workspace tests, Clippy, native E2E, allocator
checks, or WASM smoke when the change crosses those boundaries. State skipped
checks explicitly.

## Primary references

- [Rust Compiler Development Guide](https://rustc-dev-guide.rust-lang.org/overview.html): compiler phases, architecture and contributor workflows.
- [Rust Reference: undefined behavior](https://doc.rust-lang.org/reference/behavior-considered-undefined.html): current language-level constraints relevant to unsafe implementation.
- [Rustonomicon: FFI](https://doc.rust-lang.org/nomicon/ffi.html) and [safe/unsafe boundaries](https://doc.rust-lang.org/nomicon/safe-unsafe-meaning.html): unsafe abstractions and foreign interfaces.
- [LLVM Language Reference](https://llvm.org/docs/LangRef.html): IR validity, ABI and code-generation semantics. Check the LLVM version used by this workspace when applying version-specific rules.

These references inform Rust/LLVM implementation. Byle's own behavior remains
defined by its syntax reference, implementation and conformance tests.
