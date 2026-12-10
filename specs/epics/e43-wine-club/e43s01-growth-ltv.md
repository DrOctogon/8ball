# Story e43s01: winery-club-growth-ltv

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- 60-month timeline; new members = visitors × uncertain join rate; first-year and tenured members tracked as two PREV pools, graduation exact for constant joins (method stated in the header).
- Shipments in February, May, August and November; a share of every shipment (card declines) and of the August shipment (heat holds) ships a month later.
- Outputs: 5-year NPV of club contribution (discount rate an illustrative input), terminal value of the members left at year 5 and club value (their sum; review decision: a five-year NPV alone rewards shrinking the club), members at year 5, member lifetime value after acquisition cost, payback months.
- Header: business question, mechanics, hand check at central values, seed-7 results and where each number comes from (every behavioural number an illustrative assumption unless read in a primary source, with URL and access date).
- Same winery and club economics as winery-club-vs-three-tier (club_discount 0.15, shipping_subsidy 25, compliance_per_case 8, card_fee_rate 0.03, production_cost 95, case price 12 × 30, one case a member a year); one compliance cost per case; no alcohol marketing or health claims.
- Registered (registry, gallery under Wine, Python test), covered by crates/eightball-cli/tests/wine_club_templates.rs, listed in docs/guide/build-a-model.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings, headline in the stated range), template tests; hand check and one seed-7 trial recomputed independently.
