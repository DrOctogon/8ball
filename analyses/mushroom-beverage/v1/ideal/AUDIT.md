# Audit: ideal launch plan (ideal/)

**Verdict: sound, with caveats.** The model's mechanics are correct, and every number in SUMMARY.md and scenario.json matches the CLI. The headline goes further than the evidence, though. A combination of levers the builder did not test turns the brief feasible: a lower launch budget plus unpaid DTC demand within the research range (issue 1).

All runs used `/Users/tylerkrebs/workspace/8ball/target/release/8ball` with seed 1. Scratch files are in `/tmp/audit`, and nothing under `ideal/` was modified except this file. No Bayes runs; CMA-ES only, at 600 candidates.

## What I re-ran

| Command | Result |
|---|---|
| `validate ideal.8ball.yaml ideal-phased.8ball.yaml ideal-phased-closest.8ball.yaml` | ok on all three. The only warnings are W103 (no uncertainty) on the four contribution outputs and on `inventory_writeoff`. |
| `run ideal-phased-closest.8ball.yaml --seed 1` | cans mean 48,102; profit mean −$85,270; P(profit ≥ 0) 0.00%; P(velocity ≥ 1.5) 74.02%; peak cash median $137,474 |
| `optimize ideal.8ball.yaml --seed 1 --max-candidates 600 --json` | 0 of 600 candidates feasible; the best P(profit > 0) among all candidates is 0.0 |
| `optimize ideal-phased.8ball.yaml --seed 1 --max-candidates 600 --json` | 0 of 600 candidates feasible; the best P(profit > 0) among all candidates is 0.0 |
| `optimize ideal-phased.8ball.yaml … --apply /tmp/audit/x.yaml` | prints "wrote /tmp/audit/x.yaml" but writes no file. This is the CLI message bug SUMMARY describes, reproduced. |
| `run work/row0…row9.8ball.yaml` (the rows of final.txt), `work/probe_*` | every mean, P10/P50/P90 and certainty matches final.txt |
| Independent Python re-implementation of every formula (`/tmp/audit/resim.py`), run against `trials.csv` from `run --out` | **exact match on all 5,000 trials** (max abs diff 0) for profit, peak cash, write-off, ending stock, cans and break-even month. Checked on A, on B's closest point, and on B with $5k/month DTC ads (exercises the cohort path). As a sanity check, setting `sellable_months` to 8 produces diffs of up to $55k, so the match is not trivial. |
| Scratch combinations: launch budget × unpaid DTC orders (`/tmp/audit/c.yaml`, `run --decision …`) | see issue 1 |

## Checklist

- **COGS tier vs run size:** the `tier_cogs` IF chain maps 25k/50k/100k/250k to $1.20/$1.05/$0.92/$0.75. The stacks reproduce: 0.44+0.33+0.10+0.25+0.08 = 1.20 and 0.33+0.30+0.10+0.25+0.07 = 1.05. The 250k tier is the gap-fill's likely value of $0.75. The 100k tier is linear in log(run size): 1.05 − 0.30 × ln2/ln5 = 0.921. Tolling and can costs match G14, G15 and G17 and the parameter table (tolling 50k–100k likely $0.33, can about $0.30). In B, pilot cans cost $1.50 in months 1–6 and tier × multiplier from month 7. ✓ (see issues 3 and 5)
- **Inventory, write-off and cash:**
  - Stock age resets on the month after a run, and cans from a month-t run can be sold in months t to t+8 (9 months).
  - The whole of the previous ending stock is written off when the age reaches 9.
  - Runs are whole multiples whenever available stock is below 2 months of demand.
  - Cash = profit + (sold + written off − produced) × COGS, so cans are paid for at production.
  - The resim match confirms all of this. The FIFO shortcut is valid because a run only triggers when leftover stock is at most 2 months of demand, and those cans sell first. ✓
- **Phased retail switch:** `PERIOD() < 7` selects self-distribution net − route cost, pilot COGS and pilot run size. The door ramp is 0 before month 7, then 1/6 … 5/6 for months 7–11 and 1 from month 12. The launch budget is spent in months 1–6, the co-packer setup in month 1. ✓ (issue 6: the switch is unconditional)
- **DTC cohorts:**
  - repeat_t = repeat_{t−1} × retention + new_{t−1} × share, and units = 12 × (new + repeat).
  - The LTV formula 1 + share/(1 − retention) is consistent with that recursion.
  - Ad spend is subtracted once, as `dtc_acquisition_per_month`. The $50k launch budget is non-DTC, and the ad spend is not part of the margin, so nothing is double counted.
  - LTV/CAC at $3.70: 12 × 1.0177 × 1.833 / (45 × 1.2333^1.5 = 61.6) = 0.36, against the model's mean of 0.35. ✓
- **Elasticity sign:** demand = (p/ref)^e with e in [−2.6, −0.8] for retail, Amazon and unpaid DTC. Effective CAC = cac × (p/ref)^(−e), so CAC rises with price. ✓
- **Units:** 4.33 weeks/month; 12 cans per pack for DTC and Amazon; FBA fee, card fixed fee, packaging and shipping are each divided by 12; storage is per can-month. ✓
- **Floors and requirements:**
  - A has all four channel floors at the tier COGS; B drops the self-distribution floor, as approved.
  - The objective is mean cans. The requirements are P(profit at m18 > 0) ≥ 0.70 and P(velocity ≥ 1.5) ≥ 0.70.
  - The floors use planned costs, which is documented. ✓ (issue 11)
- **Hand checks in SUMMARY:** I recomputed each one.
  - Distributor: $0.302604.
  - Floor SRP: 1.40 / 0.404625 = $3.46.
  - Pilot: $0.036805.
  - DTC: $1.0177.
  - Amazon: $1.525.
  - Break-point distributor: $0.26214.
  - Months 1–6 demand: 45 × 1.94 × 4.33 = 378, plus about 787 from Amazon. ✓
- **SUMMARY and scenario.json numbers against the CLI:**
  - The A/B table, the cost bridge (resim means: A retail +9,440, Amazon +21,071, doors −9,033, write-off −39,739, storage −7,169; B +8,471, +19,121, −9,033, −17,269, −4,560; fixed −82,000), the run-size table, the break points and the $0 budget row all match.
  - The write-offs at 25k and 100k (11.4k and 86.1k) match the `work/probe_*` runs.
  - "×4.906 → 69.9%" matches `bp_results.json`.
  - The scenario.json schema matches the other four scenarios. ✓ (issue 10 is a label, not a number)

## Issues

1. **High: the headline overstates infeasibility.** The untested combination below is feasible at values inside the research range.
   - **What SUMMARY says:** "No plan meets the brief, even with every favourable lever pulled together." "Each [break point] needs an assumption well beyond the research." "The plan only comes close (37%) if the $50k launch budget and the overhead both go to zero."
   - **What I found:** I ran fixed-decision runs (no search) on B at retail $3.49 / DTC $5.00 / Amazon $4.50 with 50k runs, overhead kept at $1,500/month. The floors are met at these prices (distributor $0.26, DTC $2.28).
     - **$0 launch budget and 300 unpaid DTC orders/month at $3:** P(profit > 0) **85.5%**, P(velocity) 77.6%, **82k cans**. That is feasible.
     - **$25k budget and 300 orders:** 53.0%.
     - **$0 budget and 150 orders:** 38.8%.
   - **Why these values count as in range:**
     - 300 orders is the top of G23's 50–300 guess for a brand with no paid media. It is also the mode of the base model's `dtc_base_orders`.
     - The $50k launch budget is the builder's choice (the brief caps spend at ≤ $100k).
     - The budget has no modeled effect on demand, so it acts as a pure cost (C1 in the prior scenarios audit).
   - **Fix:**
     - Run a 2-D max-profit and volume search over launch budget ($0–100k) × unpaid DTC (0–500).
     - Restate the headline as: infeasible at a $50k budget with no unpaid DTC demand; feasible with budget ≤ about $X and unpaid DTC ≥ about Y orders/month.
     - Change the recommended next step: evidence for unpaid DTC demand of about 300/month is enough if the launch spend is cut. It does not need to be about 480.
2. **Medium: break points are stated at the reference prices, while the plans price far above them.**
   - **Unpaid DTC:** 477 orders/month at $3.00 comes to about **211 orders/month at the plan's $5.00 DTC price**. That is 45.6k DTC cans ÷ 18 ÷ 12 in work/row5, inside G23's 50–300 by raw count. G23 gives no price basis for its range.
   - **Velocity:** a mode of 8.65 u/s/w at $3.49 is a realized velocity of **median 5.6 (mean 5.8) u/s/w at the plan's $4.99 shelf price**. That is the top of Odyssey's 3–5 and inside Shopra's 5–7+ for cold RTD. It is still well above BevNET's 1.75 start.
   - **Extrapolation:** both points also rely on constant elasticity extrapolated 43–67% above the reference price. That puts them above competitor prices: a $5/can DTC price against $2.33–3.17, and a $4.99 shelf price against $3.50+.
   - **Fix:** in the break-point table and in step 4 of the playbook, show both the reference-price figure and the realized figure ("477 at $3 ≈ 211 at $5"; "8.65 at $3.49 ≈ 5.6 at $4.99"). Soften "well beyond the research" for the DTC lever.
3. **Medium: the scale COGS tiers may be about $0.20–0.30 too low, which makes the "50k clears the floor" claim fragile.**
   - The same bottom-up stack at the 7.2k pilot gives about $1.20: tolling $0.38–0.48, can $0.36, other packaging about $0.13 (G13), ingredients $0.25 and freight $0.08. Yet the model uses $1.50 for the pilot (the owner's actual), and research puts all-in 7k COGS at a likely $1.40.
   - So the stack leaves out about $0.20–0.30: process authority, pallets, small-lot ingredient premiums, QA.
   - If the 50k tier is really about $1.25, the distributor channel nets $0.10 at $3.59. The floor would then need SRP ≥ $3.95, where the 70% velocity bar is likely missed (SUMMARY: $3.69 only just passes).
   - The direction strengthens the verdict, but the playbook's floor claim depends on this.
   - **Fix:** reconcile the tier stack with the $1.50 pilot (state what drops out at scale), or add a ±$0.20 tier check on floor feasibility.
4. **Low–medium: no reconciliation with the earlier scenarios.**
   - The cogs and terms scenarios were feasible because the base model assumed unpaid `dtc_base_orders` tri(100, 300, 1000), a mean of 467 orders/month at $3. That is essentially the 477 break point.
   - This is the main reason the "ideal" model turns infeasible. SUMMARY never says so, and the model header still cites "cogs: feasible only at COGS ≤ ~$0.90".
   - **Fix:** add one sentence to the Answer section.
5. **Low: pilot stock left at month 6 is revalued at the scale COGS from month 7.**
   - `cogs_per_can` depends on the period, not on the lot. About 4.6k pilot cans (mean) left at month 6 are expensed at about $1.08 instead of $1.50.
   - Profit is overstated by about **$1.9k on average (max $4.8k)**. Cash is correct.
   - **Fix:** add a `shortcut:` comment, or carry the pilot lot separately.
6. **Low: the model and the playbook disagree on the distributor switch.**
   - The playbook says "move to a distributor from month 7 only if velocity > 1.5". The model switches every trial to distributor margins at month 7.
   - In the 26% of trials below 1.5, staying self-distributed would add about $119 on average (max $1.3k). The effect is immaterial.
   - **Fix:** align the wording, or gate on `expansion_share > 0`.
7. **Low: stock left at month 18 counts as an asset.** This is acknowledged in Limits.
   - It also affects the break-point rows: 35k and 40k cans are left at month 18, and part of that will expire. The knife-edge 70.3–70.7% results are therefore slightly optimistic.
   - **Fix:** apply an expiry haircut to ending stock in the break-point checks.
8. **Low: "at any price" means at any price within the decision bounds.**
   - Amazon sits at its $5.00 cap at every closest point, and DTC at $5.00 at the break point. At e = −1.5, the profit-maximizing Amazon price is about $8.17.
   - Without the cap, Amazon profit would rise by about $5.1k on average, so the 0% does not change.
   - **Fix:** say "within the $2.50–5.00 price range".
9. **Low: the DTC price at the closest point is arbitrary.** DTC is dormant there ($0 ads, 0 unpaid orders), so $3.70 is not an optimized result; any price ≥ $2.98 clears the floor.
   - **Fix:** in the playbook and the builder report, say the DTC price is undetermined at this plan.
10. **Low: status label in scenario.json.** The B closest point is infeasible and relaxes the floor, yet it is labeled `warn`, while A (also infeasible) is `bad`.
    - **Fix:** use `bad`, or add a reason.
11. **Low: in B, the DTC and Amazon floors are checked only at the tier COGS, never at the $1.50 pilot COGS in months 1–6.**
    - The COGS ×0.2 row has DTC at $2.60, which is −$0.50/can at pilot COGS. DTC volume is 0 there, so there is no numeric effect.
    - **Fix:** state that the pilot exemption covers all channels, or add pilot-COGS floors.
12. **Low: only one co-packer setup fee is modeled.** Moving from the pilot co-packer to a scale co-packer at month 7 likely adds another $4–7.5k (G13, G14), which strengthens the verdict.
    - **Fix:** add the second fee, or note it in Limits.
13. **Info, confirmed:**
    - The W103 warning on `inventory_writeoff` is a false positive: the output varies (B P10 0, P90 37k).
    - The `--apply` "wrote" message with no file written is a CLI bug.
    - No `ideal-optimized.8ball.yaml` exists, which is correct.

## Bottom line

The arithmetic, the time-series logic and the reported numbers are reliable: an independent re-implementation matched all 5,000 trials exactly. The narrower conclusion holds: the plan is infeasible at a $50k launch budget with no unpaid DTC demand, and no COGS, run size or shelf window rescues it. The broader claims need rewording before the summary is used for the decision: "even with every lever" and "each break point is well beyond research". Combining a cut launch budget with unpaid DTC demand of about 150–300 orders/month (inside G23) gives 39–86% P(profit > 0) in my scratch runs, and $0 budget with 300 orders clears the brief.
