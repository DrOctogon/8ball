# Story e32s02: Reference page per model section

**type:** docs · **risk:** P3 (3 BCPs) · **context:** docs, model

**Context:** The model format is described in specs/tech-architecture/model-format.md as one long page with
examples. Users need one page per section with its fields, types, defaults and validation codes.

## Requirements

#### ADDED: `docs/reference/model/<section>.md`

- One page per top-level property of `schema/8ball-v0.schema.json` (`schema`, `name` and `description`
  together on `header.md`), with fields, types, defaults, the validation codes (E0xx, W0xx, W1xx, I1xx) that
  apply and a minimal example; `README.md` lists them.
- A test (`crates/eightball-cli/tests/doc_examples.rs`) fails when the schema has a top-level property without
  a page.

## Steps

See `e32s02-tasks.yaml`.

## Acceptance

- The coverage test passes and fails when a page is missing (unit test on a synthetic list).

## Out of scope

- Changing the schema or validation.
