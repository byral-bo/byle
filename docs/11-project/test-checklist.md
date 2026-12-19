# Language test checklist

This legacy checklist was retired because its feature counts, syntax examples,
and implementation claims had drifted from the compiler. Do not use its former
62-feature table or archived UI notes as current evidence.

The authoritative, maintained test/conformance matrix is
[`../../tests/SYNTAX_CHECKLIST.md`](../../tests/SYNTAX_CHECKLIST.md). It records
the relevant tests, verified behavior, and known gaps. The normative syntax is
[`../15-byle-syntax-reference.md`](../15-byle-syntax-reference.md), and the
language implementation status is summarized in
[`remaining-work.md`](remaining-work.md).

To validate the current macOS ARM tree, run:

```sh
./scripts/pre-release-check.sh
```

A passing run is evidence for that host and that tree only. It does not prove
complete standard-library behavior, support for every target, or absence of
all defects.
