# Story e43s02: winery-club-design

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Decisions club_discount (10-25%), shipments_per_year (2, 4, 6), skip_allowed; uncertain discount and skip effects and skip share.
- Two objectives (mean club value, mean members at year 5) so `8ball optimize` prints the Pareto front; `decision-table --stat percentile --p 0.05` risk view.
- Header: business question, mechanics, hand check at central values, seed-7 results and where each number comes from (every behavioural number an illustrative assumption unless read in a primary source, with URL and access date).
- Same winery and club economics as winery-club-vs-three-tier (club_discount 0.15, shipping_subsidy 25, compliance_per_case 8, card_fee_rate 0.03, production_cost 95, case price 12 × 30, one case a member a year); one compliance cost per case; no alcohol marketing or health claims.
- Registered (registry, gallery under Wine, Python test), covered by crates/eightball-cli/tests/wine_club_templates.rs, listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests; hand check and one seed-7 trial recomputed independently.
