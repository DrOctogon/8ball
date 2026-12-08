# Story e40s07: beverage-retail-launch

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs

## Requirements
- A functional drink (adaptogen sparkling, four flavours) at a US grocery chain: slotting fees per
  store, velocity (units per store per week), delisting after a 26-week review below a velocity hurdle.
- A decision_tree: one region first vs national listing now vs do not launch.
- No health or efficacy claims: functional ingredients are costs and product attributes only.
- Header: business question, mechanics, checks, seed-7 results and where each number comes from
  (all illustrative assumptions here).
- Registered (registry, Python test), covered by crates/eightball-cli/tests/beverage_templates.rs,
  listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7`, `8ball tree --seed 7` (no warnings, headline in
  the stated range), template tests.
