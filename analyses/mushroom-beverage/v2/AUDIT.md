# AUDIT: v2 mushroom-beverage models and scenarios (core, dtc, budget, terms, stress)

The audit covered every v2 model, every summary, every `scenario.json` and the 4 scenario folders.
- Only this file was written. Re-runs went to `/tmp/audit`.
- CLI: `/Users/tylerkrebs/workspace/8ball/target/release/8ball`, seed 1. No Bayesian optimization was used.
- `git diff --cached` is empty. The `v2/` folder is untracked.

**Another process edited files during this audit:**
- At 16:32 it wrote `budget/`, `terms/` and `stress/` `SUMMARY.md` / `STRESS.md` / `scenario.json`.
- At 16:53 it re-edited `budget/SUMMARY.md`, `terms/SUMMARY.md`, `terms/scenario.json` and `stress/STRESS.md`, and added `scenarios/AUDIT-supplement.md` (not mine).

I re-checked the 16:53 versions:
- The numbers are unchanged.
- Fixes 3 and 4 below are already applied: terms rows at 63% are now `bad`, and STRESS now explains the month-6 kill thresholds as deliberately tighter.

## Bottom line

**The numbers are right.** Every acceptance check, optimize count, run statistic, break point, sweep cell, bisection point, stress case, Sobol table, tornado table, VOI table and kill-criteria table that I re-ran matches the reports exactly.

My own month-by-month re-simulation, written from the owner facts and not copied from `resim_check.py`, matches the CLI on all 5,000 trials:
- profit, peak cash and cans differ by at most 7e-11.

**The model encodes the owner facts.** That covers:
- FIFO costing of the first run;
- 10k runs paid for when they are made;
- no write-off;
- the fixed SRP;
- the switch to the distributor in month 7;
- paid-only DTC;
- the launch budget as a pure cost.

**The conclusion holds:** no formulation reaches P(profit at m18 > 0) ≥ 70%.

Fixes needed are minor:
- status labels;
- a few rounding errors in the DTC summary;
- one inconsistent sentence in STRESS.md (since fixed by another process);
- one confusing line in the core SUMMARY.

None of them changes a conclusion.

## 1. Acceptance checks (re-run: `8ball run plan.8ball.yaml --seed 1 --json`)

| Check | Hand | CLI | OK |
|---|---|---|---|
| wholesale_price | 2.2685 | 2.2685 | ✓ |
| self_dist_net / contribution at $1.30 / $0.90 | 1.7829 / 0.1829 / 0.5829 | 1.7829 / 0.1829 / 0.5829 | ✓ |
| distributor_price / net / contribution at $1.30 / $0.90 | 1.7014 / 1.3121 / 0.0121 / 0.4121 | same | ✓ |
| DTC floor price at $1.30 / $0.90 | 3.167 / 2.755 | 3.1668 / 2.7549 | ✓ |
| Amazon floor price at $1.30 / $0.90 | 3.470 / 2.873 | 3.4701 / 2.8731 | ✓ |
| P(velocity ≥ 1.5) | 1 − 1/(3.5·1.25) = 0.7714 | 0.7758 | ✓ |

For the velocity check, the standard error is √(0.7714·0.2286/5000) = 0.0059. The gap of 0.0044 is 0.74 SE.

Every scenario's `plan.8ball.yaml` is byte-identical to `v2/plan.8ball.yaml` (budget, dtc, terms). The exception is stress, which is byte-identical to `v2/plan-closest.8ball.yaml`. So the acceptance checks hold in every folder.

## 2. Owner-fact conformance (checked in YAML and by re-simulation)

| Owner fact | How it is encoded | Verdict |
|---|---|---|
| FIFO: the first 10k cans sold cost $1.30, later cans $0.90 | `first_run_units_sold = IF(cum<10k,cum,10k) − IF(prev<10k,prev,10k)`. This is the owner's MIN formula, written with IF because a per-period MIN aggregates the row (E025). The trace (DTC $3.50, $5k ads) shows m3: cum 10,347.7 and first 3,299.9. | ✓ exact |
| 10k runs, ordered when stock would fall below about 1 month of demand | `runs = ROUNDUP((2·sold − available)/10k)` when `available < 2·sold`. An independent while-loop version gives identical results. | ✓, documented. Uses this month's demand as the forecast, with no lead time. |
| Cash leaves at production | `monthly_cash = profit + cogs_expense − production_cost`. Month 1 cash is −13.9k in the trace (13,000 for the first run). | ✓ |
| No expiry write-off; storage kept | No write-off term in any of the 300 YAMLs (grep). `storage_cost = $0.01 × inventory_end`. | ✓ |
| SRP fixed at $3.49 | `retail_srp: 3.49` is an input in all 300 YAMLs and never a decision. | ✓ |
| Staged retail, switch in month 7 | `self_dist_units = IF(PERIOD()<7, retail_units, 0)`. Self-distribution net minus triangular route cost; distributor net from month 7. Door gating and ramp are copied verbatim from `ideal/ideal-plan.8ball.yaml` (lines 161–164). | ✓ |
| Unpaid DTC = 0 | The only DTC source is `dtc_acquisition_per_month / effective_cac`. There is no unpaid or organic term in any YAML. With $0 ads, DTC cans are exactly 0. | ✓ |
| CAC triangular 25/45/80 at $3.00; elasticity on conversion; repeat cohort via PREV | `effective_cac = cac·(p/3)^(−e)`. Repeat customers = PREV·retention + PREV(new)·share. | ✓ |
| DTC ads not double-counted with the launch budget | The launch budget appears only in `fixed_costs`; ad spend only as `− dtc_acquisition_per_month`. `fixed_and_launch_costs` adds each once, and `contribution_m18 = profit + costs` holds. | ✓ |
| Launch budget a pure cost at $0 / $25k / $50k | Spread over months 1–6. The $25k and $50k copies differ from the plan by that one line only. Re-run: 36.6% / 4.2% / 0.08%, cans unchanged. | ✓ |
| $0.25 floor in every channel | Strict copy: all 4 floors at `first_run_cogs`. Plan: excepted, all 4 at `later_run_cogs`, with the first-run gap reported as `first_run_floor_shortfall`. | ✓ Strict is infeasible by construction; see the decision needed below. |
| P(profit m18 > 0) ≥ 0.70; P(velocity ≥ 1.5) ≥ 0.70 | Both are `requirements` (prob_above, ge 0.70). | ✓ |

## 3. Per-file verdicts

### Core: `v2/`

**`plan.8ball.yaml`: sound.**
- Validates (W103 only).
- Fully reproduced by two independent re-simulations.
- Caveats, all documented: no production lead time; ending inventory (mean 9.3k cans) is carried at cost; velocity is one draw per trial, and door gating uses it with perfect foresight.
- **Undocumented caveat:** the Amazon demand curve extrapolates a constant elasticity from the $2.25 reference to $5.00, which is 2.2× the reference. The closest plan's profit rests on this; see the synthesis.

**`plan-closest.8ball.yaml`: sound.**
- Identical to the plan except the header and the initial values (Amazon $5.00, DTC $4.90).
- Correctly labelled INFEASIBLE.
- Re-run, all exact:

| Output | Re-run |
|---|---|
| Cans | 51,236 (P10 15,854 / P50 48,507 / P90 88,768) |
| Profit | −$2,625 (P10 −$18,291 / P50 −$4,743 / P90 +$15,848) |
| P(profit > 0) | 36.62% |
| P(velocity) | 77.58% |
| Peak cash | P50 $22,211 |
| First-run sell-out | P10 / P50 / P90 = 6 / 8 / 12 |
| Shortfall | mean $594 |
| LTV/CAC | 0.512 |
| Contribution | $35,391 |
| Costs | $38,015 = $27,000 overhead + 336.3 doors × $28.50 = $9,584 + $1,431 storage |

**`base.8ball.yaml`: sound.**
- The distributor net of $1.125 (−$0.175 / $0.225) fails the floor, so optimize simulates 0 of 600 candidates.
- The retail-floor-waived copy removes exactly one constraint line. Re-run: 23.12%, 64,077 cans (P10 23,723 / P90 106,900), −$8,174, peak cash P50 $24,628, sell-out P50 5, contribution / costs $30,947 / $39,121. All exact.

**`SUMMARY.md`: sound, with caveats.**
- Every number reproduces, including:
  - optimize: strict 0 simulated; strict DTC/Amazon-only 465 simulated with best 34.9%; excepted $0 506 simulated with best 34.9%; $25k best 4.0%; $50k best 0.0%;
  - all six break points: velocity 3.2578 → 70.18%; Amazon 321.09 → 70.30%; overhead $875 → 70.14%; 5,000 doors → 63.98%; setup $5k → 25.96%; CAC $22.27 → 43.88%, with $20 → 57.5% and $15 → 87.3%;
  - the Amazon $8 probe at 40.48%.
- **Fix:** under "Three levers do not get there on their own", the item "Dropping the co-packer setup fee: it is already out of the model" is not a lever. Move it to the assumptions, and state the $5k-setup downside (26%) as a risk.

**`scenario.json` (core): sound, with caveats.**
- All 11 rows match.
- Statuses are consistent: `bad` means below 70%; `warn` means it reaches 70% only through a lever outside the evidence.
- **Caveat:** the strict row shows 51k cans and 37%, although strict simulates nothing. The text says this, but those columns should be "–" to avoid misreading.

**Scripts: sound.**
- `run_all.py`: the 5 optimize JSONs re-generated byte-identical (strict, strict DTC/Amazon-only, excepted $0 / $25k / $50k), as did base and base-waived.
- `breakpoints.py` and `resim_check.py`: re-run OK, maximum difference 0.
- `summarize.py`: trivial.

### `scenarios/dtc/`

**`SUMMARY.md`: caveats (rounding errors only).**
- All 20 sweep cells reproduce on cans, P(profit) and profit.
- CAC break points reproduce: $9.94, $15.62, $18.95, $22.29 with P 46.0 / 42.6 / 42.2 / 43.7%. The 70% point ($17.96) gives 70.16%, 97,375 cans, +$19,077 and LTV/CAC 1.371.
- **Errors** (CLI values from `work/sweep.json` and the re-run):

| Price | Reported LTV/CAC | CLI |
|---|---|---|
| $3.00 | 0.24 (0.17–0.32) | 0.2347 (0.165–0.316), so 0.23 (0.16–0.32) |
| $3.50 | 0.37 (0.25–0.50) | 0.3647 (0.254–0.495), so 0.36 (0.25–0.49) |

  The headline "0.24–0.52" in both SUMMARY and `scenario.json` should read 0.23–0.52. No conclusion changes.

**`scenario.json` (dtc): caveats.**
- The row "CAC payback point $22.3 … 44%" has status `warn`. The core file gives the same 44% point `bad`, and it fails the 70% bar. Set it to `bad`.

**`sweep.py` / `plan.8ball.yaml`: sound.** The plan is identical to `v2/plan`.

### `scenarios/budget/`

**`SUMMARY.md`: sound, with caveats.**
- All bisection points re-run exactly:

| Overhead | Budget | P(profit) |
|---|---|---|
| $1,500 | $0 | 36.62% |
| $1,500 | −$11,207 | 70.06% |
| $1,500 | −$11,133 | 69.88% |
| $3,000 | $0 | 3.26% |
| $3,000 | −$38,233 | 70.10% |
| $3,000 | −$38,160 | 69.92% |
| $875 | $0 | 70.14% |
| $875 | $73 | 69.96% |

- The $27,026 gap difference checks against 1,500 × 18 = $27,000.
- The optimizer claim checks: `opt-oh1500-b-11800` has 50 feasible candidates, best Amazon $4.90 at 71.84%; `-b-11500` has 0 feasible, best 69.3%.
- **Caveat:** a "negative launch budget" is a subsidy that sizes the gap. The text labels it as information only, so that is fine. It does not answer the owner's $25k / $50k question; the core file does (4.2% / 0.1%).

**`scenario.json` (budget): sound.** The subsidy break-point rows are `warn` at 70%, consistent with the core convention.

**`bisect_budget.py`: sound.** One cosmetic issue: `work/` also holds `plan-oh*-b*.yaml` and `opt-*.json` from the stopped first pass, as the summary explains.

### `scenarios/terms/`

**`SUMMARY.md`: sound.**
- The closed-form thresholds check by hand:
  - self-distribution route cost ≤ $0.2329, trade ≤ 12.0%, retailer ≤ 32.7%;
  - distributor margin ≤ 12.4%, trade ≤ 1.0%, retailer ≤ 24.1%;
  - (1−r)(1−d)(0.98−t) ≥ 0.47278.
- Grid cells re-run exactly:

| Cell | P(profit) |
|---|---|
| r30-t10-s0.15-d20 | 63.40% |
| r30-t10-s0.30-d20 | 63.20% |
| r35-t10-d25 | 46.02% |
| r30-t15-d25 | 48.56% |
| r35-t15-d20 | 46.06% |
| r30-t10-d30 | 47.70% |
| r35-t15-s0.23 | 36.76% |
| r40-t20-s0.30-d30 | 15.22% |
| r40-t20-s0.50-d30 | 15.02% |

- The optimize best values match: best-terms 61.8%, both-routes-clear 61.6%, owner terms 34.9%, worst-terms 0 simulated.
- **Caveat:** it varies terms the owner fixed. It is a what-if and is labelled that way.

**`scenario.json` (terms): sound** (16:53 version).
- The 63% rows were `warn` when first audited. They are now `bad`, consistent with the core convention.

**`terms.py`: sound.** The asserts reproduce the hand values.

### `scenarios/stress/`

**`STRESS.md`: sound, with one inconsistency.**
- All 8 stress cases re-run exactly: 36.6 / 22.4 / 36.6 / 2.1 / 0.0 / 8.7 / 35.3 / 34.5%, with the stated cans, peak cash and sell-out months.
- `8ball sensitivity` and `8ball tornado` output is byte-identical. VOI is identical: EVPI $156.69.
- The indicator trials are byte-identical, and `kill.py` reproduces every kill/go line: cans m1–3 < 2,500 → 0% (21% of trials); ≥ 3,400 → 73%; Amazon < 40 packs → 2%; ≥ 62 → 71%; P50 values 3,385 / 1,176 / 59 / 6,770 / −$10,575.
- **Resolved in the 16:53 version.** The text used to say "the month-6 thresholds are twice the month-3 ones", but the kill lines are < 2,500 (m3) and < 6,000 (m6). It now says the month-6 kills are deliberately tighter than a doubling (< 5,000).
- **Caveat:** the kill odds come from draws that are constant per trial, so the indicators carry perfect foresight. STRESS notes this; field readings will be noisier.
- PRIM was not re-run.

**`scenario.json` (stress): sound.** All rows are `bad` (< 70%).

**`stress.py` / `kill.py` / `summ.py`: sound.** The plan is identical to `plan-closest`.

## 4. Decision the owner must make (not a modelling error)

**The strict reading of "$0.25 floor in every channel" is infeasible whatever the plan does.** At SRP $3.49 and the owner's terms, retail earns $0.18 (self-distributed) and $0.01 (distributor) a can on first-run cans. Every month-1 retail can is necessarily a first-run can.

The reports use the **first-run-excepted** reading and report a $594 mean shortfall. That reading is the builders', not the owner's. The owner must accept it, or accept better terms (see terms: r30 / t10 / d20 clears both routes), or the brief has no solution by construction.

## 5. Cross-scenario synthesis

**Feasibility.** All 5 workstreams agree:
- 0 feasible candidates in every optimize at the owner's facts;
- P(profit m18 > 0) peaks at **36.6%** (plan-closest);
- P(velocity) is 77.6% and passes;
- the excepted floors pass.

Levers that do not help:
- Paid DTC: LTV/CAC 0.23–0.52.
- A launch budget: a pure cost, 36.6% → 4.2% → 0.1%.
- More doors: 64% even at 5,000.
- Lower route cost: under 1 point.

**Recommended plan.** No plan meets the brief; this is the best available. It is `plan-closest`, run as a gated pilot, not as a committed 18-month launch:

| Setting | Value |
|---|---|
| SRP | $3.49 |
| Retail | Staged: self-distribute months 1–6, distributor from month 7 only if velocity ≥ 1.5 |
| Amazon | $5.00/can |
| DTC ads | $0 (DTC price irrelevant; any value ≥ $3.17 clears the strict floor) |
| Launch budget | $0 |

Expected results:
- 51.2k cans mean (P10 15.9k, P90 88.8k);
- mean profit −$2.6k;
- P(profit) 36.6%;
- peak cash P50 $22.2k (P90 $30.8k);
- first run sold out by month 8 (P50).

Gate it on the kill/go lines from STRESS:
- **Kill:** m1–3 cans < 2,500, or Amazon < 40 packs/month.
- **Go:** ≥ 3,400 cans, or ≥ 62 packs/month.
- Before ordering a second run, close the gap with a combination of levers.

My audit runs below are temporary copies of plan-closest in `/tmp/audit`, not in any report:

| Lever change | P(profit) | Mean profit | Peak cash P50 |
|---|---|---|---|
| Overhead $1,000 alone | 63.1% | | |
| Terms r30 / t10 / d20 alone | 63.2% | | |
| Amazon pinned at 250 packs alone | 44.1% | | |
| **Overhead $1,000 + Amazon 250 packs** | **80.1%** | +$8.3k | $14.0k |
| **Overhead $1,200 + terms r30 / t10 / d20** | **75.6%** | +$14.1k | $15.2k |

The Amazon pin removes that uncertainty, so treat the 80.1% as optimistic. The terms combination is the more robust path: it changes contracts, not demand assumptions.

**Single biggest risk: Amazon demand at $5.00.** It is the plan's profit engine and the least-evidenced input:
- The volume range (50 / 150 / 500 packs at $2.25) has no benchmark.
- It is extrapolated to 2.2× the reference price through a constant elasticity.
- Together, Amazon packs and elasticity explain 0.57 and 0.30 (total Sobol) of profit variance.
- At elasticity −2.2, P falls to 8.7%; below 40 packs/month, P is 2%.

The cheapest test is a 4–8 week Amazon listing at $5.00 with the first-run cans, read against 62 (go) and 40 (kill) packs/month. Alongside it, get a $0 confirmation of overhead and that $1.30 is all-in (a $5k setup fee takes P to 26%).

## 6. Fix list

1. `scenarios/dtc/SUMMARY.md` and `scenario.json`: LTV/CAC 0.24 → 0.23, 0.37 → 0.36, P10 0.17 → 0.16, P90 0.50 → 0.49, headline "0.23–0.52".
2. `scenarios/dtc/scenario.json`: the CAC $22.3 row should be `warn` → `bad`.
3. ~~`scenarios/terms/scenario.json`: the 63% rows `warn` → `bad`~~. Already applied (16:53).
4. ~~`scenarios/stress/STRESS.md`: the "twice" sentence~~. Already applied (16:53).
5. `v2/SUMMARY.md`: move "co-packer setup already out" from the levers list to the assumptions or risks.
6. `v2/scenario.json`: the strict row's cans and P columns should be "–", since that formulation simulates nothing.
7. Owner decision (§4): accept the first-run-excepted floor reading, or renegotiate terms.

## Commands run (all seed 1; outputs in `/tmp/audit`)

```
8ball run plan.8ball.yaml --seed 1 --json                                # acceptance
8ball run plan.8ball.yaml --seed 1 --decision dtc_acquisition_per_month=5000 --decision dtc_price_per_can=3.5 --out /tmp/audit/out
python3 resim_check.py /tmp/audit/out/trials.csv 5000 3.5 4.5            # OK, diff 0
python3 /tmp/audit/mine.py /tmp/audit/out/trials.csv                     # independent re-sim, max diff 7e-11
8ball run plan-closest.8ball.yaml --seed 1 --json
8ball optimize {plan, work/plan-strict, work/plan-strict-dtc-amazon-only, work/plan-budget25k, work/plan-budget50k, base, work/base-retail-floor-waived}.8ball.yaml --seed 1 --max-candidates 600 --json   # byte-identical to saved
8ball run work/{base-retail-floor-waived,plan-budget25k,plan-budget50k}.8ball.yaml --seed 1 --json --decision amazon_price_per_can=5.0 --decision dtc_price_per_can=4.9 --decision dtc_acquisition_per_month=0
8ball run plan.8ball.yaml --seed 1 --decision amazon_price_per_can=8 --json
8ball run work/bp/{base_velocity-3.25781,amazon_base_packs-321.094,monthly_overhead-875,target_doors-5000,copacker-setup-5k}.8ball.yaml --seed 1 --json
8ball run work/bp/cac-{20,15,22.2656}-on.8ball.yaml --seed 1 --json --decision dtc_price_per_can=5.0 --decision dtc_acquisition_per_month=5000
scenarios/dtc: 20 sweep cells + 8 CAC-pinned bisection endpoints (8ball run ... --decision ...)
scenarios/budget: 8 fixed-oh*-b* runs; opt JSON inspection
scenarios/terms: 10 grid cells; opt JSON inspection
scenarios/stress: stress-{velocity-1.0,elasticity-2.2,slow-start}; 8ball sensitivity / tornado / voi (byte-identical); plan-indicators --out + kill.py
combinations (temp copies of plan-closest in /tmp/audit): overhead 1000 ± Amazon 250 pinned; terms 30/10/20 ± overhead 1200
8ball validate plan.8ball.yaml plan-closest.8ball.yaml base.8ball.yaml   # ok, W103 only
```
