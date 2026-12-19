---
name: byle-documentation-curation
description: Update or clean Byle language, architecture, syntax, safety, and project documentation. Use when reconciling docs with code/tests, simplifying references, or deciding whether a page is obsolete.
---

# Byle documentation curation

## Authority and status

- `docs/15-byle-syntax-reference.md` is the primary reference for syntax and
  known implementation status.
- `tests/SYNTAX_CHECKLIST.md` records test evidence and known gaps.
- Current source code establishes implemented behavior. Verify claims there
  when docs disagree.
- `docs/09-specification/grammar.md` summarizes parser grammar; grammar
  recognition is not semantic or runtime support.
- RFCs, ADRs, `NEED.md`, roadmaps, and vision pages can describe proposals or
  future intent. Label them accordingly; do not present them as shipped
  features.

## Editing and cleanup

- Prefer one concise entry point that links to focused references over
  duplicating a second full language specification.
- Separate normative rules, current implementation, test evidence, and
  aspirational design with explicit labels.
- Keep examples consistent with the syntax reference. Mark an example as
  tested only when a corresponding test exists and actually exercises it.
- Before removing or moving a page, search for incoming Markdown links and
  references in code, tests, and agent instructions. Prefer a short redirect
  or a clear historical/proposal label when the page has value as a record.
- Correct stale claims and broken structure without deleting useful design
  history. Update indexes and cross-links in the same change.
- Use concise technical Spanish for language documentation; retain established
  identifiers and code examples exactly where precision matters.

## Validation

For documentation-only changes, check links and review diffs; run documentation
tests if the repository defines them. For changed language behavior, update
the syntax reference and evidence matrix alongside implementation tests.
Describe any unverified claims as limits, not guarantees.
