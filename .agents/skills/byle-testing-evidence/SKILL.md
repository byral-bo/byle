---
name: byle-testing-evidence
description: Choose, add, run, and report tests for Byle syntax, compiler, runtime, ownership, security, and targets. Use whenever a task needs regression coverage, validation, or a trustworthy progress/status report.
---

# Byle testing and evidence

Tests are part of the language design: they define which syntax and behavior
are supported today. A green check is meaningful only when the relevant test
actually exercises the change.

## Find the right test layer

| Behavior changed | Start here |
|---|---|
| Tokens or grammar | `crates/byc_frontend/src/lexer/`, `crates/byc_frontend/src/parser/`, parser unit tests |
| Type rules, scopes, diagnostics | `crates/byc_semantic/src/`, especially type-checker tests |
| Lowering, moves, aliases, cleanup | `crates/byc_mir/src/`, especially `borrow_analysis/` tests |
| LLVM, ABI, code generation, linking | `crates/byc_backend/` tests and an executable `.by` case |
| Native runtime function | Relevant `crates/byc_runtime/src/` unit tests and `tests/std_*.by` or `tests/syntax/` |
| Valid language behavior | `tests/syntax/*.by` and `tests/syntax_comprehensive.by` |
| Program that must be rejected | `tests/negative/*.by` |
| Previously fixed regression | `tests/regression/` or the focused existing test suite |
| Cleanup balance | `tests/allocator/*.by` via `scripts/test-allocator-cleanup.sh` |
| Expected process abort | `tests/runtime-fail/*.by` via the native E2E runner |
| WASM behavior | `tests/wasm_smoke.by`, runtime WASM tests, and `scripts/test-wasm.sh` |
| Standard-library wrapper/API | `tests/std_*.by`; confirm the wrapper and runtime implementation |

Use the established category for the behavior. Do not put an expected compile
failure in the positive syntax suite or treat a unit test as end-to-end proof.

## Test a language change

1. State the observable rule and acceptance criteria before implementation.
2. Add the narrowest regression that would fail before the fix.
3. For a new syntax rule, cover parser acceptance/rejection, semantic
   acceptance/rejection where relevant, and executable behavior when code
   generation or runtime is involved.
4. For ownership or security-sensitive behavior, include the relevant error,
   early-return, branch/loop, replacement/removal, and invalid-input cases.
   Add allocator instrumentation for balance claims; add WASM coverage
   separately when that target is affected.
5. Run the focused test first, then the smallest integration command that
   proves the public behavior. Escalate only when the change crosses more
   layers or the focused result requires it.
6. Update `tests/SYNTAX_CHECKLIST.md` only with evidence from tests that
   actually ran and cover the described behavior.

## Useful commands

```sh
cargo test -p byc_frontend --locked
cargo test -p byc_semantic --locked
cargo test -p byc_mir --locked
cargo test -p byc_runtime --locked
./scripts/test-by.sh ./target/release/by
bash scripts/test-allocator-cleanup.sh
bash scripts/test-wasm.sh
python3 scripts/check-markdown-links.py
```

Choose the relevant crate or script, not all of them by default. The native
E2E runner expects the compiler binary at the path passed to it; rebuild that
binary when the compiler itself changed. `by test` is project-oriented and
should not be presented as a single-file test selector.

## Progress and result reporting

Keep status tied to acceptance criteria and exact evidence. Use a short table
in the task/PR response; do not create a tracking Markdown file unless asked.

| Criterion | Status | Evidence / gap |
|---|---|---|
| Specific behavior or target | `PASS`, `FAIL`, `NOT RUN`, `BLOCKED`, or `PARTIAL` | Exact command and result, or why it was not run |

Rules:

- Mark `PASS` only after the relevant command completed successfully.
- Mark `FAIL` when the command or assertion failed; include the actionable
  failure, not a green summary.
- Mark `NOT RUN` when validation was skipped. Mark `BLOCKED` only when a
  concrete prerequisite prevents running it.
- Use `PARTIAL` when only some required layers, cases, or targets were checked.
- Report the exact commands and separate native, WASM, allocator, and
  documentation results when applicable.
- Overall status is `PASS` only when every required criterion passed. If a
  required check was skipped or a meaningful coverage gap remains, report
  `PARTIAL` and name the gap.
- Passing tests establish only the behaviors and targets they exercise; never
  translate a green suite into “memory-safe”, “fully supported”, or
  “no known gaps”.
