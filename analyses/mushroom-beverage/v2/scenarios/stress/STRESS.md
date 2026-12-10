# Stress test: v2 staged launch plan (closest point, infeasible)

**Plan tested:** `plan.8ball.yaml`, a copy of `../../plan-closest.8ball.yaml`. No `plan-optimized` exists because no plan meets the brief (see `../../SUMMARY.md`).
- Shelf price $3.49 (fixed), Amazon $5.00/can, DTC $4.90 with $0 ads (so DTC sells nothing), launch budget $0.
- Owner facts are unchanged: $1.30 first-run COGS then $0.90, FIFO, no expiry write-off, the staged retail route and paid-only DTC.

**Headline:** the plan has a **37%** chance of profit by month 18. The bar is 70%. Under stress it falls to between **0% and 35%**. Two things drive the result: Amazon demand at $5.00 and price elasticity. Retail velocity matters less. **Month 3 already shows which way the plan is going.**

All runs use CLI `/Users/tylerkrebs/workspace/8ball/target/release/8ball`, seed 1 and 5,000 trials, unless a row says otherwise.

## Acceptance checks (to the cent)

Source: `out/run-base.json`, from `8ball run plan.8ball.yaml --seed 1 --json`.

| Check | Hand value | Model |
|---|---|---|
| Wholesale price | 2.2685 | 2.2685 |
| Self-distributed net | 1.7829 | 1.7829 |
| Self-distributed contribution at $1.30 / $0.90 | 0.1829 / 0.5829 | 0.1829 / 0.5829 |
| Distributor price / net | 1.7014 / 1.3121 | 1.7014 / 1.3121 |
| Distributor contribution at $1.30 / $0.90 | 0.0121 / 0.4121 | 0.0121 / 0.4121 |
| DTC floor price at $1.30 / $0.90 | 3.167 / 2.755 | 3.1668 / 2.7549 |
| Amazon floor price at $1.30 / $0.90 | 3.470 / 2.873 | 3.4701 / 2.8731 |
| P(velocity ≥ 1.5) | 77.14% analytic | 77.58% (sampling noise, SE about 0.6 points) |

## Stress cases

Source: `out/stress.json`, written by `python3 stress.py`. That script runs `8ball run work/stress-<case>.8ball.yaml --seed 1 --json [--decision …]`, and each run's raw output is in `out/run-<case>.json`. Peak cash and sell-out month are P50 values, with P10–P90 in brackets. Sell-out month 19 means the first run has not sold out by month 18.

| Case | P(profit m18 > 0) | P(velocity ≥ 1.5) | Cans (mean) | Peak cash need | First 10k sold out |
|---|---|---|---|---|---|
| Plan as is | **36.6%** | 77.6% | 51.2k | $22.2k ($12.1k–$30.8k) | month 8 (6–12) |
| Base velocity 1.0 u/s/w, all months | **22.4%** | 0% | 17.7k | $17.6k (P90 $27.4k) | month 12 (7–19) |
| CAC $80 (plan has $0 DTC ads) | 36.6% | 77.6% | 51.2k | $22.2k | month 8 (no effect) |
| CAC $80 with $5k/month DTC ads at $5.00 | **0.0%** | 77.6% | 61.6k | $79.4k (P90 $95.2k) | month 7 (5–9) |
| *Reference: $5k/month DTC ads at $5.00, CAC as planned* | 2.1% | 77.6% | 68.6k | $64.2k | month 6 (4–8) |
| Elasticity −2.2 | **8.7%** | 77.6% | 45.7k | $27.5k (P90 $33.3k) | month 9 (8–16) |
| Self-distribution cost $0.50/can | 35.3% | 77.6% | 51.2k | $22.7k (P90 $31.2k) | month 8 (6–12) |
| Slow first-run sell-out: velocity 1.0 in months 1–6, normal from month 7 | 34.5% | 77.6%* | 50.0k | $22.9k (P90 $31.5k) | month 9 (7–12) |

\*Measured on the velocity from month 7 onward, which also controls door expansion.

What the table shows:
- **Elasticity is the killer stress.** At −2.2, Amazon at $5.00 (more than twice the $2.25 reference price) loses most of its demand, and P falls to 8.7%. Retail is not affected, because $3.49 is the reference price.
- **A slow first-run sell-out costs little.** It moves sell-out by one month and P by 2 points. Most first-run cans sell on Amazon.
- **Low velocity hurts volume more than profit.** Cans drop from 51k to 18k, but P only falls to 22%. Below 1.5 u/s/w no doors are added, so door costs vanish too. The 70% velocity bar fails completely.
- **Paid DTC destroys value at any plausible CAC.** At $80 CAC and $5k/month, P is 0% and peak cash is $79k. Keep DTC ads at $0.
- **Self-distribution cost barely matters** (36.6% falls to 35.3%). Months 1–6 retail volume is small.

## What drives the outcome

**Sobol** (`out/sobol.txt`, from `8ball sensitivity plan.8ball.yaml --seed 1`, N = 8,192). Values are first-order / total:
- **Total cans:** base velocity 0.84 / 0.87, target doors 0.06 / 0.08, Amazon packs 0.05 / 0.05.
- **Profit at month 18:** Amazon packs 0.52 / 0.57, elasticity 0.25 / 0.30, base velocity 0.17 / 0.18, everything else ≤ 0.01.

**Tornado** (`out/tornado.txt`, from `8ball tornado plan.8ball.yaml`, P10 to P90). Profit at month 18 is −$6.5k with every assumption at its median. The swing for each lever:
- Amazon packs $25.8k
- elasticity $17.3k
- base velocity $14.2k
- target doors $0.8k
- self-distribution doors $0.8k
- self-distribution cost $0.5k
- CAC, repeat and shipping $0, because DTC is off

**PRIM** (`8ball discover … --seed 1`, 10,000 trials):
- **Loss at month 18** (`out/prim-profit.txt`) happens in 63.2% of trials. The box *elasticity < −1.33 and base velocity < 2.79 and Amazon packs < 238* covers 56% of losses at 99% density.
- **Velocity < 1.5** (`out/prim-velocity.txt`) happens in 22.7% of trials. The box *base velocity < 1.495* covers 99% at 100% density. Because the shelf price equals the reference price, velocity is only the draw.

**VOI** (`out/voi.txt`, from `8ball voi plan.8ball.yaml --output cumulative_profit_m18 --seed 1`):
- **EVPI is only $157.** Of that, $21 comes from elasticity and $0 from every other assumption.
- The model's decisions are nearly dominant whatever the facts turn out to be: Amazon at the $5.00 cap and DTC ads at $0. No research changes the prices.
- **What information is worth is the go/kill call.** That call is not a decision variable in the model, so the leading indicators below carry that value.

## What must be true

From the break points in `../../SUMMARY.md`, one lever at a time. Each one alone lifts the plan to 70%:
- **Amazon demand of at least 321 twelve-packs/month** at $2.25/can. The model's range is 50 / 150 / 500, which is unconfirmed.
- **Overhead of at most $875/month.** It is $1,500 now, and that figure is my assumption.
- **Retail velocity of at least 3.26 u/s/w** at $3.49. BevNET's start benchmark is 1.75.
- **More doors do not help on their own:** 64% even at 5,000 doors.

Also true: the $1.30 first run must really be all-in. A $5k co-packer setup fee drops P to 26% (SUMMARY).

**What this plan can observe** (`python3 kill.py` on `out/indicators/trials.csv`). The trials come from `8ball run work/plan-indicators.8ball.yaml --seed 1 --out out/indicators`. That model is this plan plus month-3 and month-6 outputs, with the same draws: P(profit) is 36.6% in `out/indicators/results.json`.
- **Amazon sells at least 62 packs/month at $5.00:** P(profit) 71%. This happens in 46% of trials.
- **Cans sold in months 1–3 total at least 3,400:** P(profit) 73%. This happens in 50% of trials.
- **Velocity alone is a weak signal:** 3.0 u/s/w or more still gives only 71%.

## Kill criteria (from this plan's trials, `kill.py`)

Month 3 and month 6 are separate checks. Monthly sales are flat in months 1–6 in the model, so a straight doubling of the month-3 cut-offs would give < 5,000 cans and < 40 packs. The month-6 kills (< 6,000 cans, < 50 packs) are deliberately tighter, because by month 6 the plan must be on track for the scale run. Month 6 also tests whether the run-rate held.

**Month 3.** Plan P50: 3,385 cans in months 1–3 (1,176 of them retail) and 59 Amazon packs/month (`out/indicators/results.json`).

| Indicator (months 1–3) | Kill if | P(profit) when below | Go if | P(profit) when at or above |
|---|---|---|---|---|
| Total cans sold | < 2,500 | 0% (21% of trials) | ≥ 3,400 | 73% |
| Amazon 12-packs/month at $5.00 | < 40 | 2% (25% of trials) | ≥ 62 | 71% |
| Retail velocity, self-distributed doors | < 1.5 u/s/w | 21% (no distributor expansion follows) | ≥ 3.0 | 71% |
| Overhead run-rate | > $1,500/month | (assumed in the plan) | ≤ $875/month | 70% (SUMMARY break point) |

**Month 6.** Plan P50: 6,770 cans and cash at −$10.6k (P10 −$15.2k). The first run is not yet sold out; the P50 sell-out is month 8 (`out/indicators/results.json`, `out/stress.json`).

| Indicator | Kill if | P(profit) when below | Go if | P(profit) when at or above |
|---|---|---|---|---|
| Cans sold, months 1–6 | < 6,000 | 0% (38% of trials) | ≥ 6,800 | 73% |
| Amazon packs/month at $5.00 | < 50 | 4% | ≥ 62 | 71% |
| Retail velocity before signing the distributor | < 1.5 u/s/w | 21% | ≥ 3.0 | 71% |
| Cumulative cash | worse than −$15.2k (the plan's P10) | (signals costs or sales off plan) | | |

Read it this way:
- **Kill:** any one kill line triggers. Do not order a second 10k run, and do not sign the distributor expansion.
- **Go:** at least one go line holds, with no kill line.
- **Between the two:** fix overhead or Amazon before the second run.

## Top 3 cheapest experiments

1. **Quote the real overhead and confirm that $1.30 is all-in.** This costs $0 and takes about a week: insurance, software and accounting quotes, plus one email to the co-packer.
   - Overhead at or below $875/month alone gets the plan to 70%.
   - A separate $5k setup fee drops it to 26%.
2. **Amazon demand at $5.00 in the first 4–8 weeks.** Use a listing with the first-run cans and TACoS held at 18%.
   - Amazon packs and elasticity explain 0.57 and 0.30 (total Sobol) of profit variance.
   - Read it against **≥ 62 packs/month (go)** and **< 40 (kill)**. This one test measures both the Amazon level and the price response at $5.00.
3. **Weekly scan data from 10–15 self-distributed doors in months 1–2.** Read velocity at $3.49 against 1.5 (kill) and 3.0 (go).
   - It costs only route time already in the plan, about $0.30/can.
   - It tells you whether to sign the distributor in month 7. Door costs ($28.50/door) only follow velocity of 1.5 or more.

## Limits

- **The plan is already below the 70% bar.** These criteria tell you when to stop early, not how to protect a passing plan.
- **The thresholds are conditional odds within this model's ranges.** They are only as good as the Amazon range (50 / 150 / 500, unconfirmed) and the $1,500 overhead assumption.
- **Velocity and Amazon demand are one draw per trial,** with no month-to-month noise. Real month-3 readings are noisier, so read the kill lines as trends, not single weeks.
- **Production lead time and receivable terms are ignored,** so peak cash is slightly understated.
