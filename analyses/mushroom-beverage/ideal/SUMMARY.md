## Supervisor addendum: verified ideal plan (supersedes the "no plan" headline)

The audit (AUDIT.md, finding 1) showed that two levers together make the brief feasible. I re-ran it myself (`8ball run`, seed 1, 5,000 trials) on `ideal-plan.8ball.yaml`. The plan is:
- **Production:** pilot runs of 7.2k cans in months 1–6, then 50k-can runs.
- **Prices:** retail $3.49, DTC $5.00, Amazon $4.50.
- **Spend:** $0 launch budget and $0 paid DTC.

The P(break-even by month 18) / mean cans for each combination of launch budget and unpaid DTC 12-pack orders per month (counted at the $3 reference price):

| Launch budget | 150 orders | 200 | 250 | 300 | 400 |
|---|---|---|---|---|---|
| $0 | 39% / 68k | 58% / 73k | **74% / 78k** | **86% / 82k** | **97% / 92k** |
| $25k | 7% / 68k | 18% / 73k | 35% / 78k | 53% / 82k | **80% / 92k** |
| $50k | 0% / 68k | 2% / 73k | 8% / 78k | 18% / 82k | 50% / 92k |

What the plan requires:
- **Roughly 250 or more unpaid DTC orders a month** (no paid acquisition) with $0 launch spend. Every $25k of launch spend needs about 100 more orders a month.
- **$5.00/can DTC ($60 per 12-pack),** well above competitors at $2.50–3.17. That is a premium-positioning bet.
- **Retail velocity around 2 u/s/w.** It drives 79% of the variance in volume.
- **Peak cash** of about $51k median ($38k at P5, $70k at P95), mostly the inventory runs. Plan for $70k of working capital.

At a 30% distributor margin the floor gets tighter. Get a quote first.

# Ideal launch plan, end to end: supply, phased retail, DTC cohorts and Amazon in one model

## Answer

**No plan meets the brief, even with every favourable lever pulled together.** The brief is: maximize 18-month cans, keep a $0.25/can floor in every channel, P(profit at month 18 > 0) ≥ 70%, and P(retail velocity ≥ 1.5 u/s/w) ≥ 70%. The levers pulled together are scale COGS, negotiated terms (retailer 35%, distributor 25%, trade 15%), a direct-to-store launch, and honest paid DTC. **The best P(profit > 0) is 0%** with the plan's $50k launch budget. The velocity bar can be met; the profit bar cannot. In 18 months this launch sells only about **48k cans (P10 15k, P50 46k, P90 84k)**. Contribution of about $28k cannot cover about $82k of fixed launch costs plus door costs and write-offs.

### A vs B (CMA-ES, 600 candidates, seed 1; points re-run at 5,000 trials)

| | A: as specified (one run size from month 1) | B: pilot phase m1–6, scale runs from m7 (**pilot-phase floor exempt**) |
|---|---|---|
| Result | infeasible | infeasible |
| Closest point (max mean profit under floors + velocity) | retail $3.59 / DTC $3.00 / Amazon $5.00, 50k runs, $0 DTC ads | retail $3.59 / DTC $3.70 / Amazon $5.00, 50k runs from m7, $0 DTC ads |
| Cans, 18 mo (P10 / P50 / P90) | 14.7k / 45.6k / 84.2k (mean 48.1k) | same: 14.7k / 45.6k / 84.2k (mean 48.1k) |
| Profit at m18 (P10 / P50 / P90) | −$127k / −$110k / −$83k | −$116k / −$84k / −$60k |
| P(profit > 0) / P(velocity ≥ 1.5) | 0% / 74.0% | 0% / 74.0% |
| Peak cash need (P10 / P50 / P90) | $141k / $161k / $178k | $118k / $137k / $168k |
| Break-even month | never by m18 (P10, P50 and P90 all "19") | never by m18 (P10, P50 and P90 all "19") |
| Cans written off (mean) | 36.6k | 15.9k |

Why A fails: in months 1–6, demand is only about 1.1k cans/month. By hand: 45 self-distributed doors × 1.94 u/s/w × 4.33 ≈ 380, plus Amazon at about 790/month (14.2k ÷ 18). Even a 25k run then outlasts the 9-month sellable window and loses 11.4k cans (probe at $3.59). The first 50k run loses 36.6k cans to write-off (mean), and a 100k run loses 86.1k (probe at $3.49 SRP). B fixes most of that with 7.2k-can pilot runs, which leaves fixed costs as the binding gap. Both were run at the closest point, and their costs reconcile to the mean profit:

| Mean, 18 months | A | B |
|---|---|---|
| Retail contribution | +$9.4k | +$8.5k (pilot cans at $1.50 COGS) |
| Amazon contribution | +$21.1k | +$19.1k |
| New-door costs ($28.50/door) | −$9.0k | −$9.0k |
| Write-offs | −$39.7k | −$17.3k |
| Storage | −$7.2k | −$4.6k |
| Fixed: $50k launch + $1.5k/mo overhead + $5k co-packer setup | −$82.0k | −$82.0k |
| **Profit at m18** | **−$107.4k** | **−$85.3k** |

**DTC paid acquisition never pays back here.** Lifetime value / CAC is 0.35 on average (P90 0.48) at B's prices. Every plan reported here spends $0/month on DTC ads, so DTC contributes 0 cans unless demand arrives unpaid.

### What must be true (break points for B; one lever at a time, everything else at the plan values)

| Lever | Break point (≥ 70% P(profit > 0)) | Plan at the break point | Versus evidence |
|---|---|---|---|
| **Unpaid DTC orders** (organic or referral 12-packs/month at $3.00) | **≈ 477/month** | retail $3.49 / DTC $5.00 / Amazon $4.50, 50k runs, 99k cans, P(profit > 0) 70.7%, P(velocity) 77.6% | Above the 50–300/month research guess for a pre-retail brand (G23, inference) |
| **Retail base velocity** (whole triangular scaled; mode shown) | **mode ≈ 8.65 u/s/w** (×4.95: 2.5 / 8.65 / 19.8) | retail $4.99 / DTC $4.80 / Amazon $5.00, 50k runs, 151k cans, P(profit > 0) 70.3% | Far above BevNET's 1.75 start and Odyssey's 3–5. The one 6.5 figure is unverified |
| **Scale COGS** (tier table scaled) | **none**: at ×0.2 ($0.15–0.24/can) the best is P(profit > 0) 17% | n/a | Not feasible at any plausible COGS: the gap is volume against fixed cost, not unit cost |
| **Sellable window 12 months instead of 9** | **not enough**: P(profit > 0) 0%, mean profit −$67k | n/a | Removes write-offs (36 cans mean) but leaves 66k cans in stock at m18 |
| Extra: launch budget $0 **and** overhead $0 | not enough: **37.1%** P(profit > 0), mean −$8.3k | retail $3.59 / Amazon $5.00, 50k runs | |

The two feasible break points sit right at the line (70.3–70.7%), and each needs an assumption well beyond the research. Both cut through volume: something has to bring 50–100k more cans in 18 months at no acquisition cost.

## The operating playbook (B, closest point; not feasible against the brief)

1. **Months 1–6, test market.** Self-distribute to about 30–60 regional independents at **$3.59 SRP**. Make **7.2k-can pilot runs at $1.50**. Here the floor is relaxed, an explicit exception to the brief: the brand nets $0.04/can, and the launch budget absorbs it. Launch **Amazon at $5.00/can ($60/12-pack)**. Spend **$0 on paid DTC ads** (LTV/CAC 0.35). Keep the DTC store live at **$3.70/can**, which clears the floor.
2. **Gate at month 6.** Move to a distributor from month 7 only if velocity is above 1.5 u/s/w. Expand doors in proportion to velocity: full expansion to 300–800 doors at 3 u/s/w, and none below 1.5 (74% of trials pass). Switch to **50k-can runs at about $1.05/can**. The distributor channel then clears the floor at $0.30/can. At 25k ($1.20) it fails: $0.15/can at $3.59. At 100k and 250k, write-offs outweigh the COGS saving (mean profit −$121k and −$216k, against −$85k at 50k).
3. **Cash.** Budget for a peak cash need of **about $137k (P90 $168k)**, including inventory.
4. **What must be true before committing to this plan:** about **480 unpaid DTC orders/month** (≈ 5.7k cans/month at $3), or retail velocity near **8–9 u/s/w**. Without one of them, the 18-month break-even target is not reachable at any price, run size or COGS tested. The plan only comes close (37%) if the $50k launch budget and the overhead both go to zero.

## Evidence

### Price chain and COGS tier, checked by hand (B closest point, 50k runs, tier $1.05)

- Distributor (from m7): 3.59 × 0.65 = 2.3335 retailer cost; × 0.75 = 1.7501 distributor price; × (1 − 0.15 − 0.02) = 1.4526; − $0.10 freight = 1.3526; − 1.05 = **$0.3026**. The model gives 0.30 ✓. The floor needs SRP ≥ (0.25 + 0.10 + 1.05) / (0.65 × 0.75 × 0.83) = **$3.46**, so $3.49 is the lowest grid price that clears it.
- Self-distributed (pilot): 2.3335 × 0.83 − 0.10 − 0.30 route − 1.50 pilot = **$0.0368** (model 0.04 ✓; not constrained).
- DTC $3.70: 3.70 × 0.971 − (0.30 + 4)/12 − 14/12 − 1.05 = 3.5927 − 0.3583 − 1.1667 − 1.05 = **$1.0177** (model 1.02 ✓).
- Amazon $5.00: 5 × (1 − 0.15 − 0.18) − 9.30/12 − 1.05 = 3.35 − 0.775 − 1.05 = **$1.525** (model 1.52 ✓).
- The 50k tier of $1.05 is built from tolling $0.33 + can $0.30 + lid, tray and PakTech $0.10 + ingredients $0.25 + freight and QA $0.07. The 25k tier of $1.20 is $0.44 + $0.33 + $0.10 + $0.25 + $0.08. The 250k tier of $0.75 is research's likely value. The 100k tier of $0.92 is log-interpolated.
- Break-point plan (477 unpaid DTC orders): distributor at $3.49: 3.49 × 0.65 × 0.75 × 0.83 − 0.10 − 1.05 = **$0.2621** (model 0.26 ✓, which clears the floor).

### Nearby alternatives (B, same prices, run size varied; `scenario.json`)

| Run size from m7 | COGS | Distributor $/can | Mean profit m18 | Cans written off | Peak cash need (P50) | Status |
|---|---|---|---|---|---|---|
| 25k | $1.20 | $0.15 (**fails floor**) | −$75.5k | 2.7k | $110k | bad |
| **50k** | **$1.05** | **$0.30** | **−$85.3k** | **15.9k** | **$137k** | **closest** |
| 100k | $0.92 | $0.43 | −$121.3k | 56.3k | $220k | bad |
| 250k | $0.75 | $0.60 | −$216.4k | 180.4k | $429k | bad |

Cans sold are the same (48.1k) at every run size, because production always covers demand. Run size changes only cost, write-offs and cash.

## Assumptions (G = research-gapfill.md finding, R = research.md finding)

| Assumption | Value | Source |
|---|---|---|
| COGS by run size | 25k $1.20, 50k $1.05, 100k $0.92, 250k $0.75; × triangular 0.9 / 1.0 / 1.2 | G13–G17. Tiers above 15k cans are **inference** (no published quotes) |
| Pilot runs (B, m1–6) | 7,200 cans at $1.50 | GLBC 300-case quote (G13); owner's COGS |
| Co-packer setup | $5,000 in month 1 | Atlas $5k/SKU, GLBC $4,250–7,500 (G13, G14) |
| Sellable window | 9 months (12-month shelf life less about 3 months of code date) | **inference**; 12 months tested |
| Production rule | whole runs whenever stock < 2 months of demand | inference (co-packer lead time) |
| Storage | $0.01 per can-month | **inference** (about $20 per pallet-month) |
| Retailer / distributor / trade / deductions | 35% / 25% / 15% / 2% | R2, R3, R5 (Power Brands, Opener, Avenor, Big Box Broker, BevNET G18): negotiated low-to-likely values |
| Freight | $0.10/can | Power Brands $0.08 example; $0.05–0.20 inferred (R5) |
| Self-distribution route cost | triangular $0.15 / $0.30 / $0.50 per can (planned $0.30) | G20, **inference** |
| Doors | months 1–6 self-distributed: 30 / 45 / 60. From month 7, distributor doors build to 300 / 500 / 800 by month 12, scaled by 0 below 1.5 u/s/w and min(1, v/3) above | dsd scenario brief; base model (Power Brands); delist line Cascadia/BevNET; 3 u/s/w Shopra (G10) |
| New-door cost | $28.50 | Opener (base model) |
| Velocity at $3.49 | triangular 0.5 / 1.75 / 4.0 u/s/w | BevNET 1.75 (G9), Odyssey 3–5 (G8) |
| Elasticity | triangular −2.6 / −1.5 / −0.8 | base model (PMC review, Bijmolt 2005) |
| DTC CAC | triangular $25 / $45 / $80 at $3.00/can; effective CAC rises with price^−elasticity | Cascadia (G21) |
| DTC repeat share / monthly retention | 20 / 25 / 35%; 0.60 / 0.70 / 0.80 | G21 table; dtc-cohort scenario; Recharge (G22) |
| DTC shipping + packaging | triangular $10 / $14 / $18 per 12-pack (planned $14) + $4; card fees 2.9% + $0.30 | Cascadia (G21); base model |
| Amazon | referral 15%, FBA $9.30/pack, TACoS 18%; 50 / 150 / 500 packs/month at $2.25 | R9 (Amazon, Algorift, PPC Spider, Eva); volume **assumed** (base model) |
| Launch budget | $50k, spent evenly over months 1–6 (non-DTC: demos, sampling, POS) | brief cap ≤ $100k; cogs scenario feasible only at ≤ $100k |
| Overhead | $1,500/month (insurance, software, admin; founder unpaid) | **inference**; $1M+ liability requirement (G20) |
| Floors | $0.25/can at planned (likely) costs and the run-size COGS tier | brief; uncertain cost draws hit simulated profit only |

## Limits

- **The COGS tiers, sellable window, storage, overhead and route cost are inferences.** The break points show the answer does not depend on COGS. It does depend on volume.
- Inventory age is tracked as months since the last run (FIFO shortcut, commented in the model). Stock left at month 18 (40k cans mean in B) counts as an asset, not a loss, so m18 profit is if anything optimistic.
- Cash: cans are paid for at production, and receivable terms (distributor net 30) are ignored. Peak cash need is therefore slightly understated.
- No delisting inside 18 months. Velocity is constant per trial, and door expansion is gated on the same velocity draw (perfect foresight at month 6).
- The run size is one decision from month 7. A schedule of runs that grows as volume grows is not modeled.
- The break points come from bisection (CMA-ES, 600 candidates, seed 1). Feasibility is checked two ways: the volume objective, and a max-mean-profit search re-run at 5,000 trials. Both feasible break points are knife-edge (70.3–70.7%): at velocity ×4.906 the result was 69.9%, so a different seed could move them by a few percent. Levers were not tested in combination, for example a $0 budget plus some unpaid DTC.
- `8ball optimize --apply ideal-optimized.8ball.yaml` printed "wrote …" on both models, but no file was written because no plan is feasible. This is the same CLI message bug noted in ../RESULTS.md. **No `ideal-optimized.8ball.yaml` exists.** `ideal-phased-closest.8ball.yaml` holds the closest point.
- `validate` prints W103 on `inventory_writeoff` ("no uncertainty"). It is spurious: the PREV recursion hides the dependency, and the output varies across trials (P90 37k cans).

## Files

- `ideal.8ball.yaml`: A, as specified.
- `ideal-phased.8ball.yaml`: B, the pilot phase (adds `pilot_run_size`, `pilot_cogs`, and `unpaid_dtc_orders`, which is 0 in the plan).
- `ideal-phased-closest.8ball.yaml`: B with the closest-point decisions applied.
- `scenario.json`: rows for A, B, the B run-size alternatives, the break points and the $0 budget case.
- `probe.py`, `opt.py`, `bp.py` and `final.py`: the scripts. `work/` holds every variant file, the optimize JSON and `bp_results.json`. `final.txt` has the P10/P50/P90 for every row.

## Commands run (all seed 1; CLI `/Users/tylerkrebs/workspace/8ball/target/release/8ball`)

```
8ball validate ideal.8ball.yaml ideal-phased.8ball.yaml ideal-phased-closest.8ball.yaml   # ok (W103 only)
8ball run ideal.8ball.yaml --seed 1
8ball optimize ideal.8ball.yaml --seed 1 --max-candidates 600 --apply ideal-optimized.8ball.yaml         # no feasible solution
8ball optimize ideal-phased.8ball.yaml --seed 1 --max-candidates 600 --apply ideal-optimized.8ball.yaml  # no feasible solution
python3 bp.py      # break points: per lever, sed copies in work/, optimize (CMA-ES, 600) + max-profit check, bisection
python3 final.py   # 8ball run --seed 1 --json for every row -> scenario.json, final.txt
8ball run ideal-phased-closest.8ball.yaml --seed 1
```
