# Story e32s01: User guide by task

**type:** docs · **risk:** P3 (3 BCPs) · **context:** docs

**Context:** docs/v2.md holds v2-v5 in 24 numbered sections under the old release name. Users look for a
task ("forecast a panel", "compare scenarios"), not a release.

## Requirements

#### ADDED: `docs/guide/`

- `README.md` (index) and one page per task: getting-started, build-a-model, data, forecast, decide,
  analyse, share-and-report, excel, agents-and-api.
- Content is moved, not rewritten: every fact of docs/v2.md is kept. "Section N" cross-references become
  page links.

#### MODIFIED: `docs/v2.md`

- A short page pointing to the guide, with a list mapping every old section (and its anchor) to its new
  page, so old links still lead somewhere.

#### MODIFIED: links

- README.md, INSTALL.md, CONTRIBUTING.md, docs/index.html and the R README point to the guide.

## Steps

See `e32s01-tasks.yaml`.

## Acceptance

- No fact of docs/v2.md is lost (checked by reading the diff: moved blocks are byte-identical apart from
  headings and links).

## Out of scope

- Rewriting content; new features.
