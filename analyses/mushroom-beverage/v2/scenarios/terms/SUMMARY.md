# Terms scenario: which trade terms let the first run ($1.30) clear the $0.25 retail floor at $3.49?

## Answer

- **Self-distribution (months 1–6) is easy to fix.** At the owner's terms (retailer 35%, trade 15%), the first run clears the floor once route cost is **$0.23/can or less**. Two other single changes also work at a $0.30 route cost: **trade at 10%**, or **retailer margin at 30%**.
- **The distributor route (months 7–18) is hard to fix.** The first run clears the floor there in only one grid cell: **retailer 30% + trade 10% + distributor 20%**. No single-term change in the grid gets there. On its own, the distributor margin would have to fall to 12.4% (formula below).
- **Terms move P(profit at m18 > 0) from 15% to 63%. The base is 37%. No cell in the grid reaches 70%.**
  - The best cell is retailer 30%, trade 10%, route cost $0.15, distributor 20%: **63.4%**.
  - The worst cell is 40% / 20% / $0.50 / 30%: **15.0%**.
- **The distributor margin is the lever that matters.** Each 5 points of distributor margin moves P(profit > 0) by about 5–10 points (9.5 and 8.6 points around the owner's terms). Route cost barely matters, because self-distribution covers only months 1–6 and 30–60 doors: going from $0.15 to $0.50 moves P by 1 point or less. (The grid changes only the most likely value of the route-cost range, so mean route cost spans only about $0.27–0.38. This understates the route-cost effect, but the conclusion stands.) Cutting route cost to $0.23 fixes the first-run floor, but P(profit > 0) only goes from 36.6% to 36.8%.
- **Terms do not change volume or velocity.** The SRP is fixed at $3.49, so in every cell cans are 51.2k and P(velocity ≥ 1.5) is 77.6%.

## Closed form (planned values; deductions 2%, freight $0.10, floor $0.25)

Let r = retailer margin, t = trade spend, s = self-distribution cost per can, d = distributor margin.

- **Self-distributed retail meets the first-run floor iff**
  `3.49·(1−r)·(1−t−0.02) − 0.10 − s − 1.30 ≥ 0.25`, which is `s ≤ 3.49·(1−r)·(0.98−t) − 1.65`.
- **Distributor retail meets the first-run floor iff**
  `3.49·(1−r)·(1−d)·(1−t−0.02) − 0.10 − 1.30 ≥ 0.25`, which is `(1−r)·(1−d)·(0.98−t) ≥ 0.47278`.
- At later-run COGS ($0.90), replace 1.30 with 0.90 (the threshold becomes 1.25).

The CLI's `self_dist_contribution_first_run` and `distributor_contribution_first_run` equal these formulas in all 108 grid cells (`terms.py` asserts a difference below 1e-9). Base check: $0.1829 and $0.0121, matching the hand values.

**Highest self-distribution cost that still clears the first-run floor** (`work/results.json` → `closed_form.*.max_self_cost_first`):

| Retailer \ trade | 10% | 15% | 20% |
|---|---|---|---|
| 30% | $0.4998 | $0.3777 | $0.2555 |
| 35% | $0.3463 | **$0.2329** (owner terms) | $0.1194 |
| 40% | $0.1927 | $0.0880 | never (−$0.0167) |

- **$0.50 route cost fails in every cell.** At 30% / 10% it misses by $0.0002 ($0.2498).
- **Single-lever thresholds** (formula, everything else at the owner's terms):

| Route | Lever | Threshold to clear the first-run floor |
|---|---|---|
| Self-distributed | route cost | ≤ $0.2329 |
| Self-distributed | trade | ≤ 12.0% |
| Self-distributed | retailer | ≤ 32.7% |
| Distributor | distributor margin | ≤ 12.4% |
| Distributor | trade | ≤ 1.0% |
| Distributor | retailer | ≤ 24.1% |

- **Distributor first-run contribution in the grid** (`closed_form.*.distributor_first`): it clears $0.25 only at r30 / t10 / d20 ($0.3199). The next best cells fail: r30 / t15 / d20 at $0.2222, r30 / t10 / d25 at $0.2124, and r35 / t10 / d20 at $0.1970.

## Grid: P(profit at m18 > 0) at the v2 closest point

The closest point is Amazon $5.00, DTC $4.90, $0/month DTC ads, $0 budget; 5,000 trials, seed 1. Source: `work/grid/run-<cell>.json`, collected in `work/results.json` → `grid`.

Route cost has its likely value ($0.30) in this table. At other route costs, P changes by 1 point or less; see `results.json`.

| Retailer / trade | d 20% | d 25% | d 30% |
|---|---|---|---|
| 30% / 10% | 63.2% | 56.6% | 47.7% |
| 30% / 15% | 56.6% | 48.6% | 38.0% |
| 30% / 20% | 48.0% | 38.3% | 29.6% |
| 35% / 10% | 54.6% | 46.0% | 35.8% |
| 35% / 15% | 46.1% | **36.6%** (owner terms) | 28.0% |
| 35% / 20% | 36.2% | 28.1% | 21.4% |
| 40% / 10% | 42.8% | 33.6% | 25.4% |
| 40% / 15% | 33.7% | 26.0% | 19.8% |
| 40% / 20% | 25.7% | 19.9% | 15.2% |

**First-run floor shortfall** (mean $ to lift every $1.30 retail or Amazon can to the floor): $594 at the owner's terms, $0 at r30 / t10 / d20, and up to $2,157 at r40 / t20 / s0.50 / d30.

## Optimize, first-run-excepted, $0 budget

Command per cell: `8ball optimize work/grid/<cell>.8ball.yaml --seed 1 --max-candidates 600 --json > work/opt-<name>.json`. The CMA-ES default ran once per cell. The best point was then re-run with `8ball run … --seed 1 --json --decision …` into `work/run-<name>.json`.

| Cell (r / t / s / d) | Feasible of 600 | Meets floors | Closest point | Optimizer P (1k trials) | P(profit > 0), 5k trials | Mean profit | First-run floor met? (self / distributor) |
|---|---|---|---|---|---|---|---|
| 35 / 15 / 0.30 / 25 (owner) | 0 | 506 | Amazon $5.00, DTC $4.90, $0 ads | 34.9% | 36.6% | −$2,625 | No $0.18 / No $0.01 |
| 35 / 15 / **0.23** / 25 | 0 | 507 | same | 34.9% | 36.8% | −$2,567 | Yes $0.25 / No $0.01 |
| 35 / 15 / **0.15** / 25 | 0 | 507 | same | 35.0% | 37.0% | −$2,502 | Yes $0.33 / No $0.01 |
| 35 / **10** / 0.30 / 25 | 0 | 505 | same | 43.9% | 46.0% | +$599 | Yes $0.30 / No $0.10 |
| **30** / 15 / 0.30 / 25 | 0 | 506 | same | 46.6% | 48.6% | +$1,492 | Yes $0.33 / No $0.12 |
| 35 / 15 / 0.30 / **20** | 0 | 505 | same | 44.0% | 46.1% | +$635 | No $0.18 / No $0.11 |
| **30 / 10** / 0.30 / **20** | 0 | 566 | same | 61.6% | 63.2% | +$8,686 | Yes $0.45 / Yes $0.32 |
| **30 / 10 / 0.15 / 20** (best) | 0 | 560 | same | 61.8% | 63.4% | +$8,809 | Yes $0.60 / Yes $0.32 |
| 40 / 20 / 0.50 / 30 (worst) | 0 | 0 | none: the $0.90 retail floors fail ($0.13 / $0.14), so nothing is simulated | – | 15.0% (grid run) | −$12,708 | No / No |

- **The optimizer lands on the same point in every cell,** because the terms change margins, not demand.
- **In the two cells where both retail routes clear the first-run floor,** the closest point also meets every strict ($1.30) floor: Amazon $5.00 is above $3.47, and DTC has no volume. Strict and excepted give the same answer there, and it is still 63%.
- **All other optimize cells meet the excepted $0.90 floors.** In the full grid, those floors fail in these cells:
  - self-distributed, at r40 / t15–20 / s0.50 ($0.13–0.24);
  - distributor, at r35 / t20 / d30, r40 / t15 / d30 and r40 / t20 / d25–30 ($0.14–0.24).

## Assumptions specific to this scenario

- **Route cost:** each grid value sets both `self_dist_cost_planned` and the triangular mode; min $0.15 and max $0.50 are kept. At $0.15 the mode sits at the minimum, and at $0.50 at the maximum.
- **Everything else is `plan.8ball.yaml`, unchanged:** a copy of `../../plan.8ball.yaml` with $0 budget and $1,500/month overhead.
- **Which cans are first-run cans:** at the owner's terms, the first run sells out around month 8 (P50; `work/run-base.json`). Its 10k cans split as about 2.4k self-distributed, 1.8k distributor and 5.8k Amazon (means). So the distributor first-run floor does bind, but on about 1.8k cans.

## Limits

- **The grid runs at one decision point** (the v2 closest point), not re-optimized per cell. The 9 optimize runs show that the point does not move.
- **The optimizer scores at 1,000 trials;** the 5,000-trial re-runs are about 2 points higher.
- **Combinations of terms with the other v2 levers are not tested:** overhead, Amazon demand and velocity. With the best terms, P is 63.4%, so a smaller overhead or Amazon change than in the v2 break points should close the gap.

## Files

- `plan.8ball.yaml`: a copy of the v2 plan.
- `terms.py`: the closed form, the sed copies into `work/grid/`, the grid runs, and the optimize runs.
- `work/results.json`: all numbers.
- `work/terms.log`: every command run.

## Commands run (CLI `/Users/tylerkrebs/workspace/8ball/target/release/8ball`, seed 1)

```
8ball run plan.8ball.yaml --seed 1 --json > work/run-plan-initial.json      # acceptance checks: 2.2685, 1.7829, 0.1829/0.5829, 1.7014, 1.3121, 0.0121/0.4121, 3.1668/2.7549, 3.4701/2.8731, P(vel) 77.58%
python3 terms.py > work/terms.log   # for each of 108 cells: sed copy, then
                                    #   8ball run work/grid/<cell>.8ball.yaml --seed 1 --json --decision amazon_price_per_can=5.0 --decision dtc_price_per_can=4.9 --decision dtc_acquisition_per_month=0
                                    # for each of 9 main cells (once each):
                                    #   8ball optimize work/grid/<cell>.8ball.yaml --seed 1 --max-candidates 600 --json
                                    #   8ball run work/grid/<cell>.8ball.yaml --seed 1 --json --decision <best point>
```
