# Story e41s05: re-res-rent-vs-buy

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- A household buys at the latest PMMS rate or rents and invests the difference; FHFA appreciation per year, investment returns per year; wealth difference after 10 years, chance buying is ahead, break-even year.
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
