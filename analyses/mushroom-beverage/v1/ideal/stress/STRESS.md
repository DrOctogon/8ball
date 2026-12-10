# Stress test of the ideal launch plan

## Bottom line

- **The plan as it stands loses money in every trial.** There is no `ideal-optimized.8ball.yaml` (no plan met the brief), so the plan tested is the builder's closest point, `ideal-phased-closest.8ball.yaml`: pilot phase in months 1–6, retail $3.59, DTC $3.70, Amazon $5.00, 50k runs from month 7, $0/month on DTC ads. It is copied here as `plan.8ball.yaml`.
- No stress case and no single good reading rescues it. Even with base velocity pinned at the top of its range (4.0 u/s/w), P(profit at m18 > 0) is 0% and median profit is −$61k. Its losses come from fixed costs, not from any one uncertainty.
- **Value of information on the plan is $0.** With a go/no-go choice added, the best decision is not to launch, and perfect information on every uncertainty (EVPI) is worth $0. No research can make this plan worth launching. Information only pays off for a plan that might succeed.
- So most of the stress test also runs on **the break-point plan** (`breakpoint.8ball.yaml`), the cheapest "what must be true" world from SUMMARY.md: 477 unpaid DTC 12-packs/month at $3.00-equivalent, retail $3.49, DTC $5.00, Amazon $4.50, 50k runs, $0 ads. My re-run gives P(profit > 0) = 70.9% and P(velocity ≥ 1.5) = 77.6% (SUMMARY says 70.7%; both use seed 1 and 5,000 trials).

Every number below comes from an `8ball` run with seed 1. `run` and the stress cases use 5,000 trials. `discover` and `voi` use their default of 10,000. `sensitivity` uses N = 8,192 (106,496 evaluations). `tornado` uses the model's seed 1 at P10/P90. The raw output is in the `*.txt` files next to this one.

## Stress cases (5,000 trials each; `stress_cases.py` → `stress_cases.txt`)

"Velocity 1.0" pins base velocity (velocity at the $3.49 reference shelf price) at 1.0 u/s/w. "CAC $80" pins CAC per first order at $3.00. "COGS ×1.2" pins the COGS multiplier at its maximum.

| Model | Case | P(break-even by m18) | P(velocity ≥ 1.5) | Profit m18 P10 / P50 / P90 | Peak cash need P50 / P90 |
|---|---|---|---|---|---|
| plan | base | **0.0%** | 74.0% | −$115.5k / −$83.5k / −$60.0k | **$137.5k / $167.8k** |
| plan | velocity 1.0 | 0.0% | 0.0% | −$121.0k / −$82.6k / −$61.1k | $134.4k / $175.5k |
| plan | CAC $80 ($0 ads) | 0.0% | 74.0% | unchanged: −$115.5k / −$83.5k / −$60.0k | $137.5k / $167.8k |
| plan | CAC $80 at $2k/month ads | 0.0% | 74.0% | −$142.5k / −$113.2k / −$90.2k | $165.0k / $195.7k |
| plan | COGS ×1.2 | 0.0% | 74.0% | −$125.2k / −$93.6k / −$67.9k | $154.1k / $185.0k |
| plan | all three | 0.0% | 0.0% | −$129.8k / −$84.5k / −$63.7k | $143.3k / $191.7k |
| breakpoint | base | **70.9%** | 77.6% | −$22.2k / +$16.7k / +$54.9k | **$88.5k / $99.3k** |
| breakpoint | velocity 1.0 | **48.5%** | 0.0% | −$37.9k / −$1.3k / +$42.4k | $85.7k / $97.7k |
| breakpoint | CAC $80 ($0 ads) | 70.9% | 77.6% | unchanged | $88.5k / $99.3k |
| breakpoint | CAC $80 at $2k/month ads | **38.2%** | 77.6% | −$49.7k / −$9.8k / +$30.2k | $100.8k / $114.1k |
| breakpoint | COGS ×1.2 | **53.0%** | 77.6% | −$33.5k / +$2.4k / +$37.8k | $97.3k / $108.6k |
| breakpoint | all three | **35.0%** | 0.0% | −$48.5k / −$12.6k / +$30.0k | $94.4k / $113.0k |

Median break-even month: 19 ("not by month 18") in every case except breakpoint base (month 15) and breakpoint COGS ×1.2 (month 18).

What the cases show:
- **Velocity at 1.0 barely moves profit in the plan** (mean −$88.7k against −$85.3k). Retail earns only $0.30/can at the distributor, so the plan's loss is fixed-cost driven. Low velocity does kill the velocity bar (0%) and cuts mean cans from 48.1k to 17.5k.
- **CAC only matters if you buy DTC customers.** The plan spends $0/month, so CAC $80 changes nothing. At $2k/month of ads, mean profit falls by about $25k (plan: −$85.3k to −$109.9k at base CAC, −$114.8k at CAC $80). The best LTV/CAC in any plan trial is 0.79 (mean 0.35, `run_plan.txt`). Paid DTC loses money across the whole CAC range modeled ($25–80).
- **COGS ×1.2 costs the plan about $10k** (mean −$85.3k to −$95.2k) and raises P50 peak cash by about $17k. In the break-point plan it drops P(break-even) from 70.9% to 53.0%.

## What drives the outcomes

### Tornado (P10 → P90, others at median; `tornado_*.txt`)

| Output | Plan: top swings | Break-point plan: top swings |
|---|---|---|
| total_units | base velocity 64.9k, Amazon packs 15.4k, target doors 14.1k, elasticity 11.9k | base velocity 68.4k, elasticity 33.5k, Amazon packs 18.3k |
| cumulative_profit_m18 | base velocity $51.5k, Amazon packs $28.2k, self-dist doors $25.2k (*more* doors → worse), elasticity $22.0k, target doors $19.4k (*more* → worse), COGS $10.8k | **elasticity $69.5k**, base velocity $28.5k, Amazon packs $18.2k, DTC shipping $16.7k, COGS $12.7k |

In the plan, more doors make profit *worse*: −$69.9k at P10 self-dist doors and −$95.1k at P90. The extra demand tips the plan into another whole 50k run, which then gets written off. This lumpiness is a property of the run-size rule.

### Sobol total-effect indices (`sobol_*.txt`)

| Output | Plan | Break-point plan |
|---|---|---|
| total_units | base velocity 0.86, target doors 0.08, Amazon packs 0.06, elasticity 0.04 | base velocity 0.71, elasticity 0.19, target doors 0.07, Amazon packs 0.06 |
| cumulative_profit_m18 | base velocity 0.62, Amazon packs 0.57, elasticity 0.46, self-dist doors 0.09, COGS 0.04 (≈39% from interactions) | **elasticity 0.73**, base velocity 0.12, Amazon packs 0.10, DTC shipping 0.05, COGS 0.04 |

CAC, repeat share and repeat retention have 0.000 effect on every output in both plans, because both spend $0 on DTC ads.

### Scenario discovery (PRIM; `prim_*.txt`)

| Model | Condition | Base rate | Box found | Coverage / density |
|---|---|---|---|---|
| plan | profit m18 < 0 | **100%** | none: every trial loses money | 100% / 100% |
| plan | velocity < 1.5 | 26.3% | base velocity < 1.55 | 95% / 100% |
| breakpoint | profit m18 < 0 | 29.0% | elasticity < −1.89 **and** base velocity < 2.79 **and** Amazon packs < 415 | 57% / 85% |
| breakpoint | profit m18 < 0 (min coverage 0.8) | 29.0% | elasticity < −1.69 **and** base velocity < 2.92 | 81% / 66% |
| breakpoint | velocity < 1.5 | 22.7% | base velocity < 1.50 | 99% / 100% |
| breakpoint | either (profit < 0 **or** velocity < 1.5; `brief_miss` output) | 40.0% | base velocity < 1.50 | 56% / 100% |

In plain English: if shoppers are more price-sensitive than about −1.7 to −1.9 *and* stores sell under about 2.8–2.9 cans/store/week, the break-point plan loses money. Any store velocity under 1.5 misses the velocity bar on its own.

### Value of information (EVPI / EVPPI; `voi_*.txt`)

The VOI copies (`voi_*.8ball.yaml`) fix prices at the plan's values and leave three pre-launch choices open: **launch or not**, run size from month 7 (50k / 100k / 250k; 25k fails the $0.25 distributor floor at these prices) and paid DTC ($0 / $2k / $5k / $10k per month).

| Model, output | Best choice without more information | EVPI | EVPPI ranking |
|---|---|---|---|
| plan, go/no-go profit | **don't launch** (mean $0) | **$0** | all $0 |
| plan, launched anyway | 50k runs, $0 ads (mean −$85.2k) | $1.1k | all single uncertainties $0 (value only from interactions) |
| breakpoint, go/no-go profit | launch, 50k runs, $0 ads (mean +$16.9k) | **$5.8k** | **elasticity $3.8k (65%)**, base velocity $165 (3%), Amazon packs $29 (1%), COGS multiplier $9, CAC / retention / repeat share / shipping / doors $0 |
| breakpoint, launched anyway | 50k runs, $0 ads | $0.5k | all $0 |

What resolving uncertainty is worth:
- The most valuable uncertainty to resolve before launch is **price elasticity**.
- **DTC CAC and retention are worth $0 to resolve.** No value in their ranges makes paid DTC worth turning on.
- Retail base velocity and the COGS multiplier are worth little *in money terms for the go/no-go decision*, but each moves P(break-even) by about 20 points (see kill criteria).
- Unpaid DTC demand is a fixed input, not an uncertainty, so VOI cannot rank it. The sweep below shows it is the single biggest lever.
- Run size choice is worth more than any information: in the break-point VOI, 100k runs give a mean of −$17.9k against +$16.9k at 50k. Keep runs at 50k.

## What must be true (plain English)

For the plan as it stands, nothing reachable. It loses money in all 5,000 trials. The loss holds with store velocity at the top of its range (4.0, still 0%), and P(break-even) stays at 0% in every stress case. The builder's SUMMARY.md finds the closest it gets is 37% P(break-even), and only with the $50k launch budget and overhead both at $0.

For a plan that *can* break even (the break-point world), all of these must hold together:
1. **People must order on their own, without paid ads, through the DTC store.** At $5.00/can that means about 2,500 cans/month (≈ 210 12-packs/month) from month 1: 477 orders/month at $3.00-equivalent, which the model gives as 2,534 DTC cans/month. At 400 orders/month ($3.00-equivalent; 2,125 cans/month at $5) the odds fall to 49.5%. At 300 (1,594 cans/month) they fall to 18.4%, and at 200 (1,063 cans/month) to 2.1%.
2. **Shoppers must not be very price-sensitive.** With elasticity pinned at −1.5 (the research mode), P(break-even) is 92.3%. At −1.7 it is 73.6%, at −1.9 it is 47.1%, and at −2.2 it is 11.9%. At elasticity −1.7 the model sells 2,402 DTC cans/month at $5.00, against the 5,724 that 477 packs/month would be at $3.00. In other words, the $5.00 price must keep at least about 42% of the $3.00 volume.
3. **Stores must sell at least about 2 cans/store/week.** That is the base velocity at $3.49; the model's velocity at $3.49 shelf is the same figure. At 2.0 the odds are 74.2%. At 1.5 they are 60.3%, and the velocity bar sits right at its edge. At 1.0 they are 48.5% and the velocity bar fails.
4. **Amazon must sell at least about 1,200 cans/month at $4.50**, which is 300 base packs/month at $2.25 (77.5%). At 600 cans/month (150 base packs) the odds are 63.6%, and at 200 cans/month (50 base packs) 50.2%.
5. **Scale COGS must come in at quote, not 20% over.** At ×1.2 the odds are 53.0% instead of 70.9%.
6. **No paid DTC.** At $2k/month of ads, P(break-even) drops to 45.7% at base CAC and 38.2% at CAC $80.
7. **Have about $100k of cash available**: peak cash need P50 $88.5k, P90 $99.3k; at COGS ×1.2, P90 $108.6k. The plan as it stands needs $137.5k (P50) to $167.8k (P90) and does not earn it back by month 18.

## Kill criteria (leading indicators)

The model treats these demand rates as constant from month 1. So the month-3 read is the same quantity as month 6, measured over fewer weeks. Use month 3 as the early warning, where the odds have fallen to about a coin flip. Use month 6 as the hard gate, where the odds fall below the 70% bar, *before* signing for the first 50k scale run in month 7.

| Indicator (pilot phase) | Month 3: stop and re-plan if below | Month 6: do not order the 50k scale run if below | Basis (P(break-even), break-point plan) |
|---|---|---|---|
| Unpaid DTC demand at $5.00/can | ~2,100 cans/month (~177 packs/month) | ~2,500 cans/month (~211 packs/month) | 400 orders/month at $3-equivalent → 49.5%; 477 → 70.9% |
| Price response (volume at $5.00 ÷ volume at $3.00, from a DTC price split) | ~0.38 (elasticity −1.9) | ~0.42 (elasticity −1.7) | −1.9 → 47.1%; −1.7 → 73.6% |
| Retail velocity at the shelf price, self-distributed doors | 1.5 u/s/w | 2.0 u/s/w (also the distributor hand-off gate: below 1.5 the model adds no doors) | 1.5 → 60.3%; 2.0 → 74.2%; PRIM: the box "base velocity < 1.5" covers 99% of velocity misses at 100% density |
| Amazon sell-through at $4.50 | ~600 cans/month | ~1,200 cans/month | 150 base packs → 63.6%; 300 → 77.5% |
| Firm co-packer quote at 50k cans | — | above $1.05 × 1.2 = $1.26/can | COGS ×1.2 → 53.0% |
| Paid DTC | any spend on acquisition | — | LTV/CAC maximum 0.79 in the plan; $2k/month ads → 45.7% |

The ratios 0.38 and 0.42 are arithmetic on CLI output: 2,169 and 2,402 cans/month at $5.00 from the elasticity sweep, each divided by the 5,724 cans/month that 477 packs/month would be at $3.00.

If two or more month-3 indicators miss, the PRIM box (elasticity < −1.69 and velocity < 2.92) says you are in the region that holds 81% of the losing trials. Do not scale.

## Top 3 cheapest experiments before committing to a large run

1. **DTC preorder page with a price split ($3.00 against $5.00 per can), no paid ads.** It measures the two biggest levers at once: unpaid order volume (2.1% → 84.4% P(break-even) across 200 → 550 orders/month) and price elasticity (65% of EVPI; Sobol total 0.73 on break-point profit). It needs no inventory beyond the pilot run. Pass mark: ≥ ~210 packs/month at $5.00, with $5.00 volume ≥ ~0.42 of $3.00 volume.
2. **A 10–15 door velocity read on one 7,200-can pilot run.** Base velocity drives 0.86 (plan) and 0.71 (break-point) of the Sobol variance in cans sold, and it decides the velocity bar: PRIM gives base velocity < 1.5 in 95–99% coverage. Pass mark: ≥ 2.0 u/s/w at the shelf price by month 6.
3. **Firm co-packer quotes at 25k and 50k cans**, which cost only an email. The scale tiers are the builder's inference. A quote 20% over the tier cuts P(break-even) from 70.9% to 53.0% and adds about $9k to P90 peak cash. VOI values this low ($9) only because it rarely flips go/no-go on its own. It is still the cheapest check, and the quote decides which run size clears the $0.25 distributor floor.

The next one if budget allows: an Amazon listing test at $4.50 (Amazon packs: EVPPI $29; sweep 50.2% → 77.5% across 50 → 300 base packs).

## Files

- `plan.8ball.yaml`: copy of `../ideal-phased-closest.8ball.yaml`, unchanged.
- `breakpoint.8ball.yaml`: the plan with `unpaid_dtc_orders: 477`, retail $3.49 / DTC $5.00 / Amazon $4.50, plus a `brief_miss` output used for PRIM.
- `voi_plan.8ball.yaml`, `voi_breakpoint.8ball.yaml`: prices moved to inputs, plus a `launch` go/no-go decision and a `launch_profit` output.
- `case_*.8ball.yaml`, `sweep_*.8ball.yaml`: one or more assumptions pinned as inputs (generated by `stress_cases.py` and `indicator_sweep.py`).
- `run_*.txt`, `tornado_*.txt`, `sobol_*.txt`, `prim_*.txt`, `voi_*.txt`, `stress_cases.txt` / `.json`, `indicator_sweep.txt`: raw CLI output.

## Limits

- The plan's demand rates are flat from month 1. There is no learning curve and no organic DTC ramp, so a slow but growing month-3 read is judged harshly. Treat the month-3 thresholds as warnings, not automatic kills.
- The kill thresholds come from one-at-a-time pins in the break-point plan. Misses that come together (see the "all three" case: 35.0%) are worse than any single row.
- Pinning elasticity also changes Amazon and DTC volume (both priced above their reference price), so each elasticity row mixes those effects.
- EVPPI uses the engine's default 10,000 trials. Values under about $200 are close to noise.
- The VOI copies drop the 25k run size, because it fails the floor, and limit paid DTC to four levels.
