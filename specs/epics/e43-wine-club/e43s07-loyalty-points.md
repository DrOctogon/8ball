# Story e43s07: winery-club-loyalty-points

**type:** template · **risk:** P3 (1 BCP) · **context:** templates/, eightball-templates registry, docs, desktop gallery

## Requirements
- Monthly 60-month club (the two pools of winery-club-growth-ltv, margin $168.82 a case spread evenly and booked on end-of-month members). Points earned on club spend and an illustrative tasting-room spend per member, valued at shelf price, redeemed for wine at production cost ($95 per $360 of points) 3 months after earning; breakage uncertain; a fixed programme cost a year; churn cuts uncertain and separate for first-year and tenured members.
- Named `scenarios:` (base run = no programme): `flat_points` (5% back), `anniversary_bonus` (bonus points at each membership anniversary, cost at month 12 of tenure for graduating cohorts), `status_tiers` (Silver first year, Gold after with richer earning), `expiring_points` (expiry after 12 months: higher breakage, weaker churn effect).
- Outputs: club value (5-year NPV + terminal value − points liability today), 5-year NPV, terminal value, members at month 60, points liability at month 60 (unredeemed, non-expired points at production cost × expected redemption share, a cash obligation), gain over no programme in the same trial (certainty = P(beat no programme)), P5 via the scenarios comparison.
- Terminal value with V from the programme's margin net of points cost and the programme's stay rates; first-year correction with the programme-adjusted margins (graduation month with the first-anniversary bonus); the programme's fixed cost carried after year 5 as a perpetuity (supervisor decision: it is zero without a programme, so dropping it would bias every comparison); club fixed cost left out as in the other club templates.
- `8ball voi` needs a decision and scenarios cannot set one: the decision `choose_programme` repeats the choice (`IF(choose_programme > 0, choose_programme, programme)`, supervisor decision); `decision-table` over it equals the scenarios' club values on the same seed.
- Header: question, mechanics, hand check at the modes, seed-7 results, where the numbers come from (every behavioural number illustrative; state alcohol promotion rules: check your state's rules, the model does not check legality; liability not an accounting figure). No health or marketing claims.
- Registered (registry, gallery under Wine, Python test), covered by crates/eightball-cli/tests/wine_club_templates.rs, listed in docs/guide/build-a-model.md, a tutorial step in docs/guide/tutorial-wine-club.md.

## Verification
- `8ball validate --strict`, `8ball run --seed 7` (no warnings), `8ball scenarios --seed 7`, template tests (headline ranges, decision table = scenarios, closed-form terminal value = run-off to month 3,000).
- Independent Python recomputation: explicit cohorts, brute-force run-off (months 61..3000), all five designs at the modes (fixed-assumption copy) and seed-7 trials per scenario from trials.csv.
