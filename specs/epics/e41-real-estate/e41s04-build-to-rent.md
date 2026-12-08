# Story e41s04: re-res-build-to-rent

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Construction cost escalation drawn from BLS PPI WPUIP2311001 history (via FRED), construction and lease-up months, stabilised NOI over a cap rate; development profit, yield on cost and spread.
- Header: business question, units and conventions, mechanics, seed-7 results with a hand check,
  and where each number comes from (a FRED series with ID, URL and access date, snapshotted in
  templates/data with .meta.json, or "illustrative assumption"); the note "This model supports one
  decision under the stated assumptions. It is not investment advice; guidance will be added in a
  future version of 8ball."
- US market; tax depreciation and lending terms are editable inputs.
- Registered (registry, gallery under Real estate, Python test), covered by
  crates/eightball-cli/tests/real_estate_templates.rs, listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests.
