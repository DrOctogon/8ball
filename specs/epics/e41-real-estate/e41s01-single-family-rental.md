# Story e41s01: re-res-single-family-rental

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Buy and rent out a single-family house for 10 years: price, down payment, 30-year mortgage at a rate drawn around the latest FRED MORTGAGE30US value, rent, vacancy (Census rental vacancy, FRED RRVRUSQ156N), repairs, property tax, insurance, appreciation drawn from FHFA house price index history (FRED USSTHPI; Case-Shiller is copyrighted with pre-approval required on FRED, so it is not redistributed); 10-year after-tax IRR, cash on cash, NPV and chance of loss; a per-period timeline; scenarios base, recession, rate shock with common random numbers.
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
