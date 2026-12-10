# v2 launch plan on the owner's facts: 10k-can MOQ COGS, $3.49 SRP, staged retail, paid-only DTC

## Answer

**With unpaid DTC orders at 0, no formulation meets the brief.** Not strict, not first-run-excepted at any launch budget ($0 / $25k / $50k), and not the base route. In every case the floors and the velocity bar can be met, but the 70% chance of profit by month 18 cannot.

The closest plan is `plan-closest.8ball.yaml` (labelled INFEASIBLE; no `plan-optimized.8ball.yaml` exists):
- Shelf price $3.49 (fixed).
- Amazon at $5.00/can, the top of the allowed range.
- $0/month on DTC ads, so DTC sells nothing and its $4.90 price does nothing.
- $0 launch budget.

At that plan the chance of profit by month 18 is **37%** and the plan sells **51k cans** on average.

**The binding economics:** over 18 months the channels earn **$35.4k** of contribution after COGS. Costs are **$38.0k**: $27.0k overhead, about $9.6k of new-door costs and about $1.4k of storage (means; door and storage split derived from `final_doors` × $28.50).

What would make it work (one lever at a time, everything else unchanged; 5,000 trials, seed 1):
- **Monthly overhead of $875 or less.** It is $1,500 now, and that figure is my assumption, not the owner's.
- **Amazon demand of about 321 12-packs/month** at $2.25/can (pinned). The model now uses 50 / 150 / 500, unconfirmed.
- **Retail velocity of about 3.26 u/s/w** at $3.49 (pinned). BevNET's start benchmark is 1.75.

Three levers do not get there on their own:
- **More distributor doors:** 64% even at 5,000 doors.
- **Co-packer setup fee:** not a lever. There is no separate fee in the model, because $1.30 is read as all-in. Adding a $5k fee back would drop P to 26.0%, so the owner should confirm that $1.30 includes setup.
- **Paid DTC:** it starts to add profit only below a CAC of $22.3. The research range is $25–80.

## Acceptance checks (model output from `8ball run plan.8ball.yaml --seed 1`)

| Check | Hand value | Model output |
|---|---|---|
| Wholesale at $3.49, retailer 35% | 2.2685 | `wholesale_price` 2.2685 ✓ |
| Self-distributed net: 2.2685 × 0.83 − 0.10 | 1.7829 | `self_dist_net` 1.7829 ✓ |
| Self-distributed contribution at $1.30 / $0.90 | 0.1829 (fails) / 0.5829 | `self_dist_contribution_first_run` 0.1829 / `_later` 0.5829 ✓ |
| Distributor price | 1.7014 | `distributor_price` 1.7014 ✓ |
| Distributor net: 1.7014 × 0.83 − 0.10 | 1.3121 | `distributor_net` 1.3121 ✓ |
| Distributor contribution at $1.30 / $0.90 | 0.0121 / 0.4121 | 0.0121 / 0.4121 ✓ |
| DTC floor price at $1.30 / $0.90 | ≥ $3.167 / ≥ $2.755 | `dtc_floor_price_*` 3.1668 / 2.7549 ✓ |
| Amazon floor price at $1.30 / $0.90 | ≥ $3.470 / ≥ $2.873 | `amazon_floor_price_*` 3.4701 / 2.8731 ✓ |
| P(velocity ≥ 1.5) at SRP = $3.49 reference | 1 − 1/(3.5 × 1.25) = 77.14% | 77.58% (sampled, 5,000 trials; the 0.44-point gap is within one standard error of 0.59 points) ✓ |

**Independent check:** `resim_check.py` re-implements the model month by month in plain Python. Against the CLI's `trials.csv` (DTC at $3.50 with $5k/month ads, so the cohort and FIFO paths run), it matches all 5,000 trials exactly on profit, peak cash, first-run sell-out month, first-run floor shortfall, DTC cans at $1.30 and total cans (max difference 0). A deliberate change to $1.31 makes it fail.

## Strict vs first-run-excepted (CMA-ES default, 600 candidates, seed 1; the closest points re-run at 5,000 trials)

| Formulation | Optimizer result | Closest point (max P(profit > 0) meeting every floor) | Cans (mean) | P(profit > 0) | P(velocity) |
|---|---|---|---|---|---|
| **Strict:** every floor at $1.30 | 0 of 600 feasible. No candidate is even simulated, because the two retail floors are fixed inputs that fail at $1.30 ($0.18 self-distributed, $0.01 distributor). | none | – | – | 78% |
| Strict, DTC and Amazon floors only (information) | 0 of 600 | Amazon $5.00, DTC $4.90, $0 ads (same point as the next row) | 51.2k | 36.6% | 77.6% |
| **Excepted, $0 budget:** floors at $0.90 | 0 of 600 (best 34.9% at 1,000 trials) | Amazon $5.00, DTC $4.90, $0 ads | 51.2k | **36.6%** | 77.6% |
| Excepted, $25k budget | 0 of 600 | same point | 51.2k | 4.2% | 77.6% |
| Excepted, $50k budget | 0 of 600; every candidate at 0% | at the $0 point | 51.2k | 0.1% | 77.6% |

- **The strict floors do not bind for DTC or Amazon at the closest point.** Amazon at $5.00 clears $3.47, and DTC has no volume. Only the retail floor separates strict from excepted, and that floor cannot be changed because the SRP is fixed.
- **First-run floor shortfall** at the closest point is **$594 mean** (P10 $161, P90 $1,148). That is what it would cost to lift every $1.30 can to the $0.25 floor:
  - 2.4k self-distributed cans at $0.067 short each;
  - 1.8k distributor cans at $0.238 short each;
  - 5.8k Amazon cans, which clear the floor.
- **The launch budget is a pure cost,** so each $25k comes straight off profit.

## Closest plan, end to end (`8ball run plan-closest.8ball.yaml --seed 1`)

| | P10 | P50 | P90 | Mean |
|---|---|---|---|---|
| Cans over 18 months | 15.9k | 48.5k | 88.8k | 51.2k (retail 37.1k, Amazon 14.2k, DTC 0) |
| Profit at month 18 | −$18.3k | −$4.7k | +$15.8k | −$2.6k |
| Peak cash need (incl. inventory) | $12.1k | $22.2k | $30.8k | $21.9k |
| First-run sell-out month (cumulative sales reach 10k) | 6 | 8 | 12 | 8.8 |
| Break-even month (19 = not by m18) | 9 | 19 | 19 | |

- P(profit at m18 > 0) is **36.6%**; P(velocity ≥ 1.5) is **77.6%**.
- **DTC:** spend is $0. LTV/CAC averages **0.51** (P10 0.33, P90 0.73) at $4.90, so every paid DTC dollar loses money.
- **Contribution per can:**
  - self-distributed $0.18 at $1.30 and $0.58 at $0.90;
  - distributor $0.01 and $0.41;
  - DTC $1.93 and $2.33;
  - Amazon $1.28 and $1.68.

## Base comparison: distributor from day one on standard terms (`base.8ball.yaml`)

- **Terms:** retailer 40%, distributor 25%, trade 20%. Distributor retail then nets $1.125/can, or **−$0.175 at $1.30 and $0.225 at $0.90**, which fails the floor at both COGS.
- **Optimize:** 0 of 600 candidates feasible, and none is simulated, for the same reason as the strict case.
- **With the retail floor waived (information only):**
  - closest point Amazon $5.00, $0 DTC ads;
  - **64.1k cans** (P10 23.7k, P90 106.9k);
  - P(profit > 0) **23.1%**, mean profit −$8.2k, peak cash P50 $24.6k;
  - the first run sells out by month 5 (P50).
  - Contribution is $30.9k against $39.1k of costs.
- **Base vs staged plan:** the base sells about 13k more cans, because 50–200 distributor doors open from month 1. It makes about $5.5k less mean profit (−$8.2k against −$2.6k), because retail earns $0.225 a can instead of $0.41–0.58. The staged plan is better on every bar except volume.

## Break points on `plan-closest.8ball.yaml` (`breakpoints.py`: grid scan then bisection, 5,000 trials, seed 1)

| Lever (value now) | Value that reaches 70% P(profit > 0) | Cans (mean) | Versus evidence |
|---|---|---|---|
| Retail base velocity at $3.49, pinned (triangular 0.5 / 1.75 / 4.0) | **≥ 3.26 u/s/w**: 70.2%, P(velocity) 100% | 91.1k | Low end of Odyssey's 3–5. Nearly twice BevNET's 1.75 start. |
| Amazon 12-packs/month at $2.25, pinned (50 / 150 / 500) | **≥ 321**: 70.3% | 56.8k | No benchmark. The current mean is 233. |
| Distributor target doors, pinned (300 / 500 / 800) | **none up to 5,000** (64.0% at 5,000) | 323k at 5,000 | Below-1.5 velocity trials get no expansion, so extra doors only help the other 78%. |
| Monthly overhead ($1,500) | **≤ $875/month**: 70.1% | 51.2k | $1,500 is my assumption (insurance, software, admin), not an owner fact. |
| Co-packer setup | Not in the model. The $1.30 first run is read as all-in. **Adding a $5k fee back drops P to 26.0%.** | 51.2k | Owner to confirm that $1.30 includes setup. |
| CAC at $3/can, pinned ($25 / $45 / $80), with $5k/month ads at DTC $5.00 | **Paid DTC adds profit only at CAC ≤ $22.3.** At $22.3, P is 43.9% and cans are 88.5k (LTV/CAC 1.11). At CAC $20, P is 57%; at $15, 87%. | 88.5k | Below Cascadia's $25 low end. |

## Assumptions

| Assumption | Value | Source |
|---|---|---|
| COGS | 10k-can MOQ runs. The first run is $1.30/can all-in, later runs $0.90. Costed FIFO on cans sold; cash paid when the run is made. | **Owner** |
| Co-packer setup | none; read as included in the $1.30 all-in first run | owner's "all-in"; **owner to confirm** (G13/G14 quote $4,250–7,500) |
| Production rule | a new 10k run whenever stock after this month's sales would cover less than 1 month of demand (this month's demand stands in for next month's forecast; no lead time) | inference, kept simple |
| Shelf life | 3 years, so no write-off within 18 months | **Owner** |
| Storage | $0.01 per can-month | inference (about $20 per pallet-month) |
| SRP | $3.49 fixed | **Owner** |
| Retail, months 1–6 | self-distributed: retailer 35%, trade 15%, deductions 2%, freight $0.10, route cost triangular 0.15 / 0.30 / 0.50 (planned 0.30); 30 / 45 / 60 doors | **Owner** terms; doors from the dsd scenario brief; route cost G20 |
| Retail, months 7–18 | distributor: retailer 35%, distributor 25%, trade 15%, deductions 2%, freight $0.10. Doors build to 300 / 500 / 800 by month 12, with no expansion below 1.5 u/s/w and min(1, v/3) above. | **Owner** terms; Power Brands, Cascadia, BevNET, Shopra (G10, G18) |
| New-door cost | $28.50 (free case + slotting) | Opener |
| Velocity at $3.49 | triangular 0.5 / 1.75 / 4.0 u/s/w | BevNET 1.75 (G9), Odyssey 3–5 (G8) |
| Elasticity | triangular −2.6 / −1.5 / −0.8 (all channels; DTC through CAC) | PMC review, Bijmolt 2005 (base model) |
| DTC | **paid only** (unpaid orders 0): new customers = spend / CAC. CAC triangular $25 / $45 / $80 at $3/can, rising with price^−elasticity. Repeat share 20 / 25 / 35%, retention 0.6 / 0.7 / 0.8. Shipping $10 / $14 / $18 per 12-pack (planned $14), $4 packaging, card fees 2.9% + $0.30. | **Owner** (paid only); Cascadia (G21), Recharge (G22) |
| Amazon | referral 15%, FBA $9.30/pack, TACoS 18%. Demand 50 / 150 / 500 12-packs/month at $2.25/can. | R9. **Volume assumed, no benchmark; owner has not confirmed** |
| Launch budget | $0 in the plan, tested at $25k and $50k; pure cost spread over months 1–6 | **Owner** |
| Overhead | $1,500/month (insurance, software, admin; founder unpaid) | **inference; owner has not confirmed** |
| Floors | $0.25/can at planned costs. Strict: $1.30 for every channel. Excepted: $0.90, with the first-run gap reported as `first_run_floor_shortfall` | **Owner** |
| Requirements | P(profit at m18 > 0) ≥ 70%; P(velocity ≥ 1.5) ≥ 70% | **Owner** |

## Limits

- **Three unconfirmed assumptions drive the answer:** overhead ($1,500/month), the Amazon demand range, and whether $1.30 includes co-packer setup. Each break point sits inside or near a plausible range.
- **Cans in stock at month 18 count as an asset, not a cost:** about 9.3k cans on average, at $0.90.
- **Cash timing:** receivable terms (distributor net 30) and production lead time are ignored, so peak cash is slightly understated.
- **First-run cans are split across channels pro rata to each month's sales.** That split feeds the per-channel $1.30 cans and the shortfall.
- **Velocity is one draw per trial,** and door expansion is gated on that same draw (perfect foresight at month 6). There is no delisting inside 18 months.
- **Price caps:** DTC and Amazon prices are capped at $5.00. Amazon sits at the cap. A probe at $8.00 (outside the bounds) reaches only 40.5% P(profit > 0), so the cap is not what makes the plan infeasible. Command: `8ball run plan.8ball.yaml --seed 1 --decision amazon_price_per_can=8`.
- **The optimizer scores candidates at 1,000 trials** (best 34.9%). The 5,000-trial re-run of the same point gives 36.6%.
- **Break points move one lever at a time,** so combinations (for example overhead $1,000 plus Amazon at 250 packs) are not tested. The grid scans are monotone. The velocity bisection stopped at a 0.008 tolerance.
- **The CLI exits 1 when no candidate is feasible** but still prints the full JSON, so `--apply` would write nothing. The CLI's `MIN(x, y)` on a per-period value aggregates the whole row (E025), so the per-period caps use `IF`.

## Files

- `plan.8ball.yaml`: the staged plan. Its optimize block is the first-run-excepted formulation.
- `plan-closest.8ball.yaml`: the closest point, INFEASIBLE.
- `base.8ball.yaml`: the base comparison.
- `run_all.py`: writes `work/plan-strict*.yaml`, `work/plan-budget25k|50k.yaml` and `work/base-retail-floor-waived.yaml`, runs every optimize and its re-run, and writes `plan-closest.8ball.yaml`.
- `breakpoints.py`: the break points (`work/bp/`, `work/bp/results.json`).
- `resim_check.py`: the independent re-simulation check.
- `summarize.py`: prints mean and P10/P50/P90 from run JSON.
- `scenario.json`: the scenario rows.

## Commands run (CLI `/Users/tylerkrebs/workspace/8ball/target/release/8ball`, all seed 1)

```
8ball validate plan.8ball.yaml base.8ball.yaml plan-closest.8ball.yaml      # ok (W103 on constant outputs only)
8ball run plan.8ball.yaml --seed 1                                         # acceptance checks
python3 run_all.py   # runs, for each of work/plan-strict, work/plan-strict-dtc-amazon-only, plan, work/plan-budget25k,
                     # work/plan-budget50k, base, work/base-retail-floor-waived:
                     #   8ball optimize <model> --seed 1 --max-candidates 600 --json > work/opt-<key>.json
                     #   8ball run <model> --seed 1 --json --decision ... (closest point) > work/run-<key>.json
8ball run plan-closest.8ball.yaml --seed 1 --json > work/run-plan-closest.json
8ball run work/plan-budget50k.8ball.yaml --seed 1 --decision amazon_price_per_can=5.0 --decision dtc_price_per_can=4.9 --decision dtc_acquisition_per_month=0 --json
python3 breakpoints.py                                                     # 8ball run per copy in work/bp/
8ball run work/bp/cac-22.2656-on.8ball.yaml --seed 1 --decision dtc_price_per_can=5.0 --decision dtc_acquisition_per_month=5000 --json
8ball run work/bp/target_doors-5000.8ball.yaml --seed 1 --json
8ball run plan.8ball.yaml --seed 1 --decision amazon_price_per_can=8 --json  # price-cap probe
8ball run plan.8ball.yaml --seed 1 --decision dtc_acquisition_per_month=5000 --decision dtc_price_per_can=3.5 --out /tmp/v2out
python3 resim_check.py /tmp/v2out/trials.csv 5000 3.5 4.5                   # OK, max abs diff 0
```
