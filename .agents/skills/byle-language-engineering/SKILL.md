---
name: byle-language-engineering
description: Design or implement Byle syntax, types, semantics, compiler phases, or language features. Use for changes that cross lexer/parser, HIR, semantic analysis, MIR, backend, runtime, CLI, or language tests.
---

# Byle language engineering

Use the repository's implemented behavior as the baseline, not a feature list
from an old roadmap or a resemblance to Python or Rust.

## Before changing behavior

1. Read `AGENTS.md`, `docs/15-byle-syntax-reference.md`,
   `tests/SYNTAX_CHECKLIST.md`, and the focused phase documentation.
2. Trace the existing feature through the actual code. The usual path is
   `byc_frontend` → `byc_core` → `byc_hir` → `byc_semantic` → `byc_mir` →
   `byc_backend` and, when needed, `byc_runtime` or `byc_runtime_wasm`.
   `byc_driver` owns orchestration; `byc_cli` owns user-facing commands.
3. Inspect nearby positive, negative, unit, and end-to-end tests before
   introducing a new representation or helper.
4. Separate the desired language rule from its current implementation.
   Record a syntax/semantic change explicitly; do not silently inherit
   Python, Rust, or another language's behavior.

## Syntax authority and language ownership

- Before writing or proposing Byle source syntax, read the relevant section of
  `docs/15-byle-syntax-reference.md` and confirm it against the parser and its
  tests. Do not invent a keyword or copy a familiar form from another language.
- The author owns Byle's syntax and design. If the reference, parser, and
  request disagree, explain the conflict and ask which rule to make normative
  before choosing a new form.
- Class inheritance and contract conformance both use `::`. A class may write
  `class Child :: Parent, Drawable:` or, without a class parent,
  `class Shape :: Drawable:`. Do not emit `implements` syntax.
- Keep source examples, formatter output, grammar, parser tests, and semantic
  behavior aligned whenever this rule changes.

## Language and architecture decisions

- Treat Byle as its own language. Readability and systems-level control are
  design goals, not claims of Python/Rust compatibility or equivalent safety.
- For syntax or semantics with long-term impact, write down the motivating
  use case, alternatives, exact rule, diagnostics, ownership/ABI consequences,
  compatibility impact, and examples before implementation. Use an RFC for a
  broad or breaking decision and an ADR for a lasting architectural choice.
- Keep normative syntax, implementation status, and test evidence in their
  authoritative sources; do not create competing specifications.
- Prefer explicit invariants and typed representations across compiler layers.
  Keep platform-specific behavior behind runtime/platform boundaries and
  verify native and WASM independently when both are affected.
- Preserve room for syntax evolution through explicit compatibility decisions
  and migration notes. Existing syntax is not automatically permanent.

## Implementing a feature

- Make the smallest end-to-end change that preserves the layer boundaries.
- Keep parser acceptance, semantic validity, lowering, backend support, and
  runtime behavior distinct. A parser test alone is not feature completion.
- Add focused positive cases and negative diagnostics where relevant. Add an
  executable `.by` test for user-visible behavior and target-specific tests
  when native/WASM behavior differs.
- Update `docs/15-byle-syntax-reference.md` and the relevant topic page when
  behavior changes. Update `tests/SYNTAX_CHECKLIST.md` only with evidence the
  implementation and tests actually provide.
- For an intentional syntax or semantic break, explain the rationale,
  affected forms, migration impact, and compatibility choice. Do not retain
  an awkward form only because it is familiar from another language.

## Completion check

Run the narrowest test that exercises the changed layer, then the smallest
integration/E2E check that proves the public behavior. Report exactly what was
and was not run. Never describe a feature as complete based only on its AST
node, parser acceptance, or a passing workspace test count.

Use [byle-testing-evidence](../byle-testing-evidence/SKILL.md) to choose the
test category, record exact commands, and report honest progress status.
