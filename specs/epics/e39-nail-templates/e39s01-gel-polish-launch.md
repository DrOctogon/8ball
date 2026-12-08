# Story e39s01: nail-gel-polish-launch

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs

## Requirements
- Demand uncertainty for a new gel line, LED/UV lamp kit attach rate, retailer listing (slotting) fees.
- A decision_tree: test market first vs national launch now vs do not launch.
- Header: business question, mechanics, checks and where each number comes from (cited primary
  source with URL and year, or "illustrative assumption").
- Registered (registry, gallery, Python test), covered by crates/eightball-cli/tests/nail_templates.rs,
  listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests.
