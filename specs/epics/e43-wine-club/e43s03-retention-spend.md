# Story e43s03: winery-club-retention-spend

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Churn cut = max effect × (1 − e^(−spend/scale)); maximum effects uncertain.
- Grid optimization of the three spend levels; `8ball voi --output club_value` ranks which effect to measure first.
- Header: business question, mechanics, hand check at central values, seed-7 results and where each number comes from (every behavioural number an illustrative assumption unless read in a primary source, with URL and access date).
- Same winery and club economics as winery-club-vs-three-tier (club_discount 0.15, shipping_subsidy 25, compliance_per_case 8, card_fee_rate 0.03, production_cost 95, case price 12 × 30, one case a member a year); one compliance cost per case; no alcohol marketing or health claims.
- Registered (registry, gallery under Wine, Python test), covered by crates/eightball-cli/tests/wine_club_templates.rs, listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests; hand check and one seed-7 trial recomputed independently.
