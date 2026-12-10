# Story e41s02: re-res-small-multifamily-value-add

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Renovate units (overrun risk), rent uplift, refinance sized by loan-to-value and debt service coverage, hold vs sell decision as the NPV of holding minus selling, IRR of each path.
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
- Sales (year-2 sell or refinance appraisal, year-10 exit) are priced on forward NOI, year t+1's
  NOI over the cap rate; the year-10 exit uses year-11 NOI without extending the timeline. Seed 7:
  IRR sell ≈ 9.7%, hold ≈ 11.6%, NPV of holding ≈ +$57,000 (positive in 77% of trials); an
  independent Python recomputation from the per-trial draws matches 8ball's values, IRRs and NPV
  in all 5,000 trials.
