# Audit: v2 scenarios terms, budget and stress

**Scope.** I checked `terms/`, `budget/` and `stress/` (SUMMARY.md / STRESS.md and scenario.json) against `../plan-closest.8ball.yaml` and `../SUMMARY.md`.
- **Method:** CLI `/Users/tylerkrebs/workspace/8ball/target/release/8ball`, `run` only, seed 1, 5,000 trials. No `optimize`.
- **Model copies:** I rebuilt each scenario's model copy from `../plan.8ball.yaml` or `../plan-closest.8ball.yaml` by exact string substitution in `/tmp/audit`. I did not reuse the scenarios' `work/` files.
- **Decisions** (where the model has no initial): Amazon $5.00, DTC $4.90, $0 ads.
- **Copy checks:**
  - `terms/plan.8ball.yaml` and `budget/plan.8ball.yaml` are byte-identical to `../plan.8ball.yaml`.
  - `stress/plan.8ball.yaml` is byte-identical to `../plan-closest.8ball.yaml`.
  - Each `work/` copy I diffed changes only the intended lines.

## Verdicts

| Scenario | Verdict | Numbers reproduced |
|---|---|---|
| terms | **sound, minor caveats** | all |
| budget | **sound** | all |
| stress | **caveats** (wording and framing in the kill section) | all `run` numbers |

## terms

**Re-runs.** Each grid cell below has its route-cost mode set to s. Every value matches `SUMMARY.md` and `scenario.json`.

| Cell (r / t / s / d) | P(profit > 0) | Mean profit | Self / distributor first-run contribution | Shortfall |
|---|---|---|---|---|
| 30 / 10 / 0.15 / 20 (best) | **63.40%** | +$8,809 | 0.5998 / 0.3199 | $0 |
| 35 / 15 / 0.30 / 25 (owner) | **36.62%** | −$2,625 | 0.1829 / 0.0121 | $594 |
| 40 / 20 / 0.50 / 30 (worst) | **15.02%** | −$12,708 | at $0.90: 0.1333 / 0.1433 | $2,157 |
| 30 / 10 / 0.30 / 20 | 63.20% | +$8,686 | 0.4498 / 0.3199 | |
| 35 / 15 / 0.23 / 25 | 36.76% | −$2,567 | 0.2529 / 0.0121 | |
| 35 / 10 / 0.30 / 25 | 46.02% | +$599 | 0.2963 / 0.0972 | |
| 30 / 15 / 0.30 / 25 | 48.56% | +$1,492 | 0.3277 / 0.1208 | |
| 35 / 15 / 0.30 / 20 | 46.06% | +$635 | 0.1829 / 0.1063 | |

In every cell, cans are 51,236 and P(velocity) is 77.58%.

**Closed form.** Recomputed by hand, everything is correct:
- The self-distribution condition `s ≤ 3.49(1−r)(0.98−t) − 1.65`. All 9 cells of the max-route-cost table match to 4 decimals, from 0.4998 down to −0.0167.
- The distributor condition `(1−r)(1−d)(0.98−t) ≥ 0.47278`.
- The single-lever thresholds: route cost 0.2329, trade 12.04%, retailer 32.68%, distributor 12.37%, distributor-route trade 1.02%, distributor-route retailer 24.05%.
- Distributor first-run contribution: only r30 / t10 / d20 clears, at 0.3199. The next cells are 0.2222, 0.2124 and 0.1970.
- The lists of cells that fail the $0.90 floor (self-distributed and distributor) are exact.

**scenario.json.** It parses, and all 9 rows carry the 8 build_review KEYS plus `status`, all strings. Number formats are consistent: `NN%` and `NNk`.

**Discrepancies.** None in the numbers. Two caveats:
1. **Status of the two 63% rows** ("both routes clear" and "best terms"). They are `warn` but fail the 70% bar. In `../scenario.json`, the 64% "doors" row that fails the bar is `bad`, and `warn` is used only for rows that reach 70% under a hypothetical.
   - **Fix:** set both to `"status": "bad"`.
   - Alternatively, keep `warn` and append "; first-run floors met, P(profit) still < 70%" to each row's `scenario` text, so the colour is explained.
2. **Route-cost sensitivity is understated a little.** The grid sets only the triangular mode (min 0.15, max 0.50). So the sampled mean route cost is $0.267 at s = 0.15 and $0.383 at s = 0.50: a $0.117 spread, not $0.35. The conclusion still holds, because self-distributed volume is only ~2.4k cans.
   - **Fix:** after "route cost barely matters … 1 point or less", add "(the grid moves the triangular mode only; mean sampled route cost spans $0.27–0.38)".

**Not verified:** the optimize columns (feasible / meets floors / optimizer P at 1k trials). Optimize was out of scope.

## budget

**Re-runs.** Plan copy with only `launch_budget` and `monthly_overhead` changed. Every value matches `SUMMARY.md` and `scenario.json`.

| Overhead / budget | P(profit > 0) |
|---|---|
| $1,500 / $0 | 36.62% |
| $1,500 / −$11,207 | **70.06%** |
| $1,500 / −$11,133 | 69.88% |
| $3,000 / $0 | 3.26% |
| $3,000 / −$38,233 | **70.10%** |
| $3,000 / −$38,160 | 69.92% |
| $875 / $0 | **70.14%** |
| $875 / $73 | 69.96% |

The extra probes I ran give $878: 70.00%, $879: 69.96% and $880: 69.92%.

**Closed form.** Budget and overhead are pure costs, so the profit threshold must be consistent across rows:
- 38,233 − 11,207 = 27,026 ≈ 1,500 × 18 = 27,000 ✓
- $875 saves 625 × 18 = $11,250. Against a threshold in (11,177, 11,207], that leaves room in [$43, $73). This is consistent with "$0 passes, $73 fails" ✓

**scenario.json.** It parses, and all 5 rows carry the full keys as strings. The `warn` status on the 70% break-point rows follows the `../scenario.json` convention.

**Discrepancies:** none material. Two wording nits:
1. "to within the $100 bisection step": the final brackets are $73–74 wide.
   - **Fix:** "to within the final $74 bisection bracket".
2. The exact overhead break is **about $878** (70.00%). "$875" is a conservative round, the same as in `../SUMMARY.md`. No fix needed. All three break rows sit within one Monte Carlo SE of 70% (about 0.65 points, or about $10/month of overhead).

**Not verified:** the optimize statements in Method §2 and in Limits, such as "−$11.8k feasible, Amazon $4.90, 71.8%". Optimize was out of scope.

## stress

**Table re-runs.** Model rebuilt from `plan-closest`, with the assumption pinned as an input. Every row matches STRESS.md and scenario.json, including the P10–P90 brackets:

| Case | P(profit) | P(vel) | Cans | Peak cash P50 (P10–P90) | Sell-out P50 (P10–P90) |
|---|---|---|---|---|---|
| Plan as is | 36.62% | 77.58% | 51,236 | $22,211 ($12,057–30,764) | 8 (6–12) |
| Velocity 1.0 | 22.44% | 0% | 17,668 | $17,637 (P90 $27,445) | 12 (7–19) |
| CAC $80, no ads | 36.62% | 77.58% | 51,236 | $22,211 | 8 |
| CAC $80 + $5k/mo DTC at $5.00 | 0.00% | 77.58% | 61,597 | $79,419 (P90 $95,177) | 7 (5–9) |
| $5k/mo DTC at $5.00 (reference) | 2.08% | 77.58% | 68,634 | $64,216 | 6 (4–8) |
| Elasticity −2.2 | 8.66% | 77.58% | 45,692 | $27,511 (P90 $33,284) | 9 (8–16) |
| Route cost $0.50 | 35.30% | 77.58% | 51,236 | $22,664 (P90 $31,194) | 8 |
| Slow start (velocity 1.0 in months 1–6) | 34.54% | 77.58% | 49,958 | $22,899 (P90 $31,505) | 9 (7–12) |

**Break points re-run on plan-closest.** These confirm the "What must be true" list:
- base velocity pinned at 3.26: **70.32%**;
- Amazon packs pinned at 321: **70.28%**;
- overhead $875: **70.14%**.

**Kill criteria.** I re-ran `work/plan-indicators.8ball.yaml --seed 1 --out` and recomputed every threshold independently from `trials.csv`:
- The base is 36.62%, so the kill criteria do come from this plan.
- Month 3:
  - cans < 2,500: 0.0% (21% of trials);
  - cans ≥ 3,400: 72.9%;
  - Amazon packs < 40: 1.5% (25% of trials);
  - Amazon packs ≥ 62: 70.5%;
  - velocity < 1.5: 21.3%;
  - velocity ≥ 3.0: 70.7%.
- Month 6:
  - cans < 6,000: 0.1% (38% of trials);
  - cans ≥ 6,800: 72.9%;
  - Amazon packs < 50: 3.8%.
- Plan P50s: m3 cans 3,385, of which 1,176 retail; 59 packs/month; m6 cans 6,770; m6 cash −$10,575, with P10 −$15,221.

All match STRESS.md.

**scenario.json.** It parses, and all 8 rows carry the full keys as strings. All are `bad`, consistent with every case being below 70%. Rounding is correct: 34.54% → "35%", 8.66% → "9%", 17.7k → "18k".

**Discrepancies:**
1. **"the month-6 thresholds are twice the month-3 ones" is false for the kill lines.** It holds only for the cans go line (3,400 → 6,800).
   - Months 1–6 sales are flat, so `cans_m6 = 2 × cans_m3` exactly. The m6 kill of < 6,000 is the same as < 3,000 per quarter, not < 2,500.
   - Amazon packs/month is constant in the model, yet the kill line is < 40 at m3 and < 50 at m6.
   - **Fix (pick one):**
     - Change the m6 kill lines to **< 5,000 cans** and **< 40 packs**. Re-read the "below" odds from `kill.py`, which already prints 5,000.
     - Or replace the sentence with: "Month-6 kill lines are deliberately tighter than 2× month 3 (< 6,000 cans ≈ < 3,000/quarter, P(profit) 0.1%; Amazon < 50, 3.8%); the go line is exactly 2× (6,800)."
2. **The go lines are not tied to the break points they stand in for.** The break points are stated as pinned values at the reference price, but the kill table uses conditional thresholds observed at $5.00, with no bridge between them. A reader could see 62 and 321 as conflicting.
   - 321 packs/month at $2.25 equals about 89 packs/month at $5.00 at the median elasticity draw (97 at −1.5). In these trials, ≥ 97 packs at $5.00 gives P(profit) 100%, and ≥ 62 gives 70.5%, because observing high demand at $5.00 also selects favourable elasticity.
   - Likewise, velocity ≥ 3.0 observed gives 70.7%, against the pinned break point of 3.26 (70.3%).
   - **Fix:** after the "What this plan can observe" bullets, add: "Bridge to the break points: Amazon 321 packs/month at $2.25 ≈ 90–97 packs/month at $5.00; seeing ≥ 62 at $5.00 already implies 71% because it also rules out steep elasticity. Velocity ≥ 3.0 observed (71%) is the observable form of the 3.26 pinned break point. Overhead ≤ $875 is the break point itself."
3. **Not verified:** Sobol, tornado, PRIM and VOI (`sensitivity`, `tornado`, `discover` and `voi` are not `run` calls).

## Cross-check with `../SUMMARY.md`

There are no conflicts:
- Base 36.6%, 51.2k cans, P(velocity) 77.6%, shortfall $594, peak cash P50 $22.2k and sell-out 8 (6–12) all reproduce.
- The break points 3.26 / 321 / $875 reproduce, at 70.3 / 70.3 / 70.1%.
- The acceptance values 0.1829 / 0.5829 / 0.0121 / 0.4121 reproduce in every scenario.

## Commands (all seed 1)

```
8ball run /tmp/audit/<copy>.8ball.yaml --seed 1 --json [--decision amazon_price_per_can=5.0 --decision dtc_price_per_can=4.9 --decision dtc_acquisition_per_month=0]
    # 8 terms cells, 10 budget points, 8 stress cases, 3 break points, overhead 877–880
8ball run stress/work/plan-indicators.8ball.yaml --seed 1 --out /tmp/audit/ind   # kill thresholds recomputed from trials.csv
```
