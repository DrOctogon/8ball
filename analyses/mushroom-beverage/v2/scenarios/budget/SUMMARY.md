# How much launch/trade marketing can the v2 plan afford?

## Answer

**None.** At $1,500 a month of overhead, even a $0 launch budget gives only a **36.6%** chance of profit by month 18. The bar is 70%.

- **At $1,500/month:** the plan would need about **$11.2k of extra cash or savings** over 18 months to reach 70%. That works like a launch budget of −$11.2k.
- **At $3,000/month:** P(profit) at $0 is **3.3%**. The gap grows to about **$38.2k**.
- **At $875/month:** P(profit) at $0 is **70.1%**, and the room for a budget is **under $73**.

So, in practice, the plan can afford a launch budget only if overhead is at or below about $875 a month.

| Overhead / month | P(profit m18 > 0) at $0 budget | Largest launch budget with P ≥ 70% | Cans (mean) | P(velocity ≥ 1.5) |
|---|---|---|---|---|
| $1,500 (plan) | 36.6% | **none**: needs −$11,207 (70.06%); −$11,133 gives 69.88% | 51.2k | 77.6% |
| $3,000 | 3.3% | **none**: needs −$38,233 (70.10%); −$38,160 gives 69.92% | 51.2k | 77.6% |
| $875 | 70.1% | **$0** (70.14%); $73 already gives 69.96% | 51.2k | 77.6% |

All three use the same point: shelf price $3.49 (fixed), DTC $4.90 with $0 ads (so DTC sells nothing), and Amazon $5.00. Each first-run-excepted floor is met.

**Consistency check:** the gaps differ by $27,026. That is $1,500 × 18 = $27,000 to within the final bisection bracket (about $74), which is what a pure cost should do.

## Method

1. **Acceptance checks** (`8ball run plan.8ball.yaml --seed 1 --json > work/run-plan.json`). Every hand value matches to the cent:
   - wholesale price 2.2685;
   - self-distributed net 1.7829, with contribution 0.1829 at $1.30 and 0.5829 at $0.90;
   - distributor price 1.7014 and net 1.3121, with contribution 0.0121 / 0.4121;
   - DTC floor price 3.1668 / 2.7549;
   - Amazon floor price 3.4701 / 2.8731;
   - P(velocity ≥ 1.5) is 77.58% sampled, against 77.14% analytically (within one standard error, 0.59 points, at 5,000 trials).
2. **Re-optimizing at each budget.** The first version of `bisect_budget.py` ran `8ball optimize work/plan-oh<overhead>-b<budget>.8ball.yaml --seed 1 --max-candidates 600 --json` (CMA-ES default, 1,000 trials per candidate) at each bisection point. Results are in `work/opt-oh*-b*.json`. I stopped it when it ran over time.
   - At every budget where it found **no** feasible candidate, the max-P(profit) point was the same: Amazon $5.00, DTC $4.90, $0 ads. That covers overhead $1,500 at $0, −$9.4k, −$10.6k, −$11.2k and −$11.5k, and overhead $3,000 at $0 and −$37.5k.
   - This is expected: the launch budget is a pure cost, so it does not change which prices are best.
   - Large negative budgets became feasible at other points, but those subsidies are not real options.
3. **Fixed-point bisection** (`python3 bisect_budget.py`, 45 commands; log in `work/bisect.log`, results in `work/results.json`):
   - For each overhead ($1,500, $3,000, $875) the script writes `work/fixed-oh<overhead>-b<budget>.8ball.yaml` and runs:
     `8ball run work/fixed-oh<overhead>-b<budget>.8ball.yaml --seed 1 --json --decision amazon_price_per_can=5.0 --decision dtc_price_per_can=4.9 --decision dtc_acquisition_per_month=0`
   - It searches budgets from −$150k to +$150k down to a final bracket of about $73–74, at 5,000 trials. A negative budget stands for a cash subsidy (information only).
   - With a fixed seed, each budget step moves every trial's profit by the same dollar amount, so P is monotone in the budget.
   - The rows in the table come from these runs, for example `work/fixed-oh1500-b0`, `-b-11207`, `-b-11133`, `work/fixed-oh3000-b0`, `-b-38233`, `-b-38160`, and `work/fixed-oh875-b0`, `-b73`.

## Limits

- **Optimizer versus fixed point.** The optimizer scores at 1,000 trials and found a feasible candidate at −$11.8k (Amazon $4.90, P 71.8%). It found none at −$11.5k (best 69.3%). The 5,000-trial fixed point crosses 70% at −$11.2k, so the gap is about $11–12k either way.
- **$875 overhead** is the break point from `../../SUMMARY.md`. It is not an owner figure, and neither is $1,500. $3,000 is the test value given.
- **Not re-tested here:** all other v2 assumptions, which are unchanged (see `../../SUMMARY.md`).
- **Shared caveat:** the Amazon demand range and whether the $1.30 first run includes co-packer setup drive the result as much as overhead does.

## Files

- `plan.8ball.yaml`: a copy of `../../plan.8ball.yaml`, unedited.
- `bisect_budget.py`: the fixed-point bisection.
- `work/`: model copies, the optimize JSON from the stopped first pass, run JSON, `bisect.log` and `results.json`.
- `scenario.json`: the scenario rows.
