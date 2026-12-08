# Story e39s04: nail-shade-seasonality-inventory

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs

## Requirements
- Core vs trend shades, seasonal demand, markdown risk, a reorder decision.
- A synthetic weekly sales CSV (synthetic in file name and template) and a forecast from it.
- Header: business question, mechanics, checks and where each number comes from (cited primary
  source with URL and year, or "illustrative assumption").
- Registered (registry, gallery, Python test), covered by crates/eightball-cli/tests/nail_templates.rs,
  listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests.
