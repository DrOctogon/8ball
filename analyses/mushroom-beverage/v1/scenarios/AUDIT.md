# Scenario audit and synthesis

I re-ran the key commands with `target/release/8ball` and seed 1. My scratch outputs are in `/tmp/aud`. Every re-run `optimize --json` was **byte-identical** to the stored `*.opt.json`: 8 cogs cells, 10 dsd cells, 3 dtc-repeat variants, 9 terms cells, plus the base model. All four `scenario.json` files parse, and each has `title`, `headline` and `rows`. Every row has `scenario, cogs, budget, retail_floor, prices, cans, p_velocity, p_breakeven, status`. Each scenario's `base.8ball.yaml` is identical to `../mushroom-pricing.8ball.yaml`.

## Base-model logic (inherited by all four scenarios)

- **Price chain:** SRP × (1−0.40) × (1−0.25) gives the distributor price. Trade (20%) and deductions (2%) come off that price, then $0.10 freight and COGS. At $3.49 this gives −$0.375/can, which matches the hand check. Trade and deductions are each charged once, so nothing is double counted. The DTC CAC sits in the lump budget and is not charged per order.
- **Units:** doors × u/s/w × 4.33 gives cans/month. DTC orders × 12 and Amazon packs × 12 give cans. The units are consistent.
- **Elasticity sign:** `(price/ref)^elasticity` with elasticity in [−2.6, −0.8]. Demand falls as price rises, which is correct.
- **Constraints vs brief:** the $0.25 floor applies to all three channels. The model also requires P(cumulative profit > 0 at m18) ≥ 0.70, and P(velocity ≥ 1.5) ≥ 0.70 as the sell-through proxy. The objective is mean 18-month cans. This encodes the brief.
- **Cross-cutting caveats.** C1–C4 are optimistic, C5 is neutral and C6 is conservative. In order of impact:
  1. **C1 – Budget does not drive demand.** `launch_marketing_budget` is a pure cost, so the optimizer always does better at a lower budget. The $0 and $50k cells assume 100–1,000 DTC orders/month and 50–500 Amazon packs/month arrive unpaid. Both volumes are unsourced, and they drive about 66% and 12% of volume variance. dtc-repeat shows that *paid* DTC demand loses money (LTV/CAC 0.23–0.76).
  2. **C2 – Amazon priced far above the market.** Every feasible point puts Amazon at $3.60–4.90/can, against $1.89–2.50 for Odyssey (gap-fill §1). Constant elasticity extrapolated to 1.6–2.2× the reference price probably overstates demand there.
  3. **C3 – Terms are optimistic relative to the gap-fill.** The model uses a 25% distributor margin; BevNET puts it at 30–35%, likely 30%. Broker fees (5% plus $1–3k/month) are omitted. DTC ship and pick is $11, against $12–18.
  4. **C4 – No velocity ramp, reorder lag or delisting** within the 18 months.
  5. **C5 – BE is at the threshold by construction.** The optimizer maximizes volume subject to P(BE) ≥ 70%, so feasible points land at 70–71% (SE ≈ 0.65 pt at 5,000 trials). Raising DTC or Amazon prices buys headroom at the cost of cans; that is not fragility in itself.
  6. **C6 – `door_launch_cost` is $28.50 at every COGS.** It should scale with COGS for the free case, so low-COGS cells are slightly conservative.

## Per-scenario verdicts

### cogs: **sound, with caveats** (1 data error in scenario.json)
- **Reproduced:**
  - $0.80/$0: $3.29/$2.50/$2.80, 240,955 cans, BE 100%, vel 83.5%
  - $0.80/$50k: 94.8% BE
  - $0.80/$100k: $3.29/$2.70/$4.00, 209,416 cans, BE 70.9%
  - $0.90/$0 and $0.90/$50k: $3.59/$2.50/$2.90, 230,032 cans, BE 100% / 87.3%, vel 74.0%
  - $0.90/$100k: $3.59/$3.20/$3.60, 174,531 cans, BE 70.7%
  - $0.94: infeasible, max vel 69.0%, max BE 100/99.4/81.8% at $0/$50k/$100k
  - $0.80/$250k: max BE 16.3%
  - Base model: no candidate passes the floors; smallest violation $0.0985
- **The ceiling algebra checks out:** at $3.59 the floor holds for COGS ≤ $0.910.
- **Issue (error):** the `scenario.json` row "$0 budget, highest feasible COGS" says prices `$3.59 / $2.90 / $2.90`. The optimizer gives **`$3.59 / $2.50 / $2.90`**, and SUMMARY.md agrees with the optimizer. **Fix:** change the DTC price to $2.50.
- **Issue (minor):** the $0 row (BE 100%) is `warn` while the $50k row (87%) is `good`, and no reason is given. **Fix:** add the reason (C1: the demand is unpaid) to the row label, or make the statuses consistent.
- **Issue (logic):** C1 applies directly. The $0 and $50k "feasible" cells are only as good as the unpaid DTC and Amazon demand assumption. C3 also matters: with my scratch re-run at a **30% distributor margin**, $0.90/$100k becomes **infeasible** (max vel 61.7%; the floor needs a $3.82 SRP). $0.80/$100k stays feasible at $3.59/$2.80/$3.60, 196,930 cans, BE 71.0%, vel 74.0%. The COGS ceiling at 30% is about **$0.83**, not $0.91. **Fix:** state this in the Limits section.

### dsd: **sound, with caveats** (status labels)
- **Reproduced:**
  - `run dsd.8ball.yaml`: retail −$0.3167/can, vel 77.6%
  - $1.50/$50k with no floor: $3.39/$3.30/$4.70, 121,862 cans, BE 70.1%, vel 80.4%; retail is 18.7k cans and self-distribution spend is $6.5k
  - $1.20/$50k with no floor: $3.19/$2.70/$4.30, 160,023 cans, BE 70.3%, vel 85.9%
  - Distributor comparisons: 128,839 cans at $1.50 and 183,919 cans ($3.49/$3.00/$4.00, BE 70.8%) at $1.20
  - Floor-kept maximum velocities: 27.8% and 53.6%
  - `floor_check.txt` SRPs: $4.71 and $4.06
- **Logic:** wholesale = SRP × 0.6. Trade, deductions and broker come off wholesale. Freight is inbound, and the route cost is separate. The planned route cost is used for the floor and the uncertain one in profit, which is correct given the constraint rules. Nothing is double counted.
- **Issue:** route cost is modeled per can, but real routes are mostly a fixed weekly cost. The author flags this; at about 18–21k retail cans it understates cost. **Fix:** model route cost as $/week, or keep the flag. The conclusion only gets stronger either way.
- **Issue (labels):** the feasible rows have `status: good` but **drop the owner's $0.25 retail floor**, so they do not meet the brief. RESULTS and `build_review.py` mark the same distributor loss-leader row as `warn`. **Fix:** set every floor-dropped feasible row to `warn`.
- **Minor:** SUMMARY uses $5.28 and RESULTS uses $5.27 for the distributor floor SRP. These are the ceiling and the rounding of 5.2707; pick one.

### dtc-repeat: **sound, with caveats** (one mislabeled number)
- **Reproduced:**
  - `run dtc-cohort.8ball.yaml`: 143,715 cans, P(BE) 0%
  - LTV/CAC: 0.2319 at $3.00; 0.7615 at $5.00 with a subscription
  - Carry test P(BE): 4.98% at $0 and 0.2–1.6% at $5–20k/month for $1.50; 50.72% at $0 and 1.9–10.5% for $1.20
  - All optimizer variants: infeasible. With no floor, the best velocity-passing BE is 4.2% at $1.50 (vel 76.4%) and 51.4% at $1.20 (vel 72.6%).
  - The LTV hand check (0.79) matches.
- **Logic:**
  - `effective_cac = cac × (p/3)^(−elasticity)`: a higher price raises CAC, which is the correct direction.
  - Each cohort carries over through `PREV` and is used once. The LTV formula `first + repeat_share/(1−r) × repeat` is right.
  - Acquisition comes out of the lump budget, so it is not counted twice.
- **Issue (label):** "floor needs SRP ≥ $4.42; best simulated velocity 24%" (SUMMARY and the scenario.json row). 24.3% is the velocity *at the best-BE candidate ($4.89)*. The best velocity among floor-passing candidates is **37.8% at $4.49**. **Fix:** report 38%. The verdict does not change.
- **Issue (logic):** repeat orders are price-insensitive, so LTV/CAC rises monotonically with price and pins at the $5 cap; the author flags this. The model also has **no organic DTC demand**. That makes it a pessimistic bound, just as the base model's unpaid 100–1,000 orders/month is an optimistic one, and the truth lies between the two. The key takeaway stands: *paid* DTC acquisition cannot fund the launch.

### terms: **sound, with caveats** (scenario.json label error)
- **Reproduced:**
  - All 5 two-concession cells and the all-four cell at $1.20/$100k: 145,382 / 142,669 / 138,154 / 133,063 / 133,063 / 170,204 cans, BE 70.0–71.0%
  - $1.50/$100k and $1.20/$250k with all four concessions: infeasible
  - The control cell (current terms, $1.20/$100k): infeasible
  - `sweep.csv`: 30 of 288 cells feasible
  - runstats at all four, $1.50/$100k, $3.69/$5/$5: BE 67.1%, 115,764 cans
  - Fixed vs uncertain profit P10–P90 width: $42,964 vs $44,473
- **Logic:** the closed-form SRP_min matches the model chain. Its self-assert reproduces $5.27. I grepped all 288 grid files, and every one keeps `retail_contribution >= 0.25`.
- **Issue (error):** the scenario.json rows "Current terms" and "Any single concession" (both COGS levels, 4 rows) have `retail_floor: "No"`. Every terms run keeps the floor; infeasibility *is* the floor. **Fix:** change them to `"Yes"`.
- **Issue:** the "closest miss at $3.69" rows show vel 70%. That is 70.4% at 5,000 trials but 69% in the optimizer's 1,000-trial screen, so it is borderline and not a clear pass. **Fix:** add a note.
- **Issue (logic, C3):** the "current" 25% distributor margin sits below the gap-fill's likely 30%. A drop to 15–20% is therefore a bigger ask than the scenario implies. A 30% retailer margin implies conventional slotting, which is not modeled; the author flags this.

## Synthesis: the best path to the owner's goal

**Goal:** maximize cans and sell-through with a $0.25/can floor in every channel and P(break-even by m18) ≥ 70%. Only two levers produce feasible points under the full brief: **COGS ≤ $0.90** (cogs) and **$1.20 COGS with two or more trade concessions** (terms). Direct-to-store (dsd) never meets the floor. Paid DTC (dtc-repeat) loses money on every acquired customer.

### Best path: scale COGS to about $0.80, distributor retail, launch spend ≤ $100k
- **Prices:** retail $3.29 / DTC $2.70 per can ($32.40 per 12-pack) / Amazon $4.00. **209k cans, P(BE) 70.9%, P(vel ≥ 1.5) 83%** at the modeled 25% distributor margin.
- **Under the gap-fill's likely 30% distributor margin (my scratch re-run):** $3.59 / $2.80 / $3.60 gives **197k cans, P(BE) 71.0%, P(vel) 74%**.
- **Why $0.80 and not $0.90:**
  - $0.90 works only at a 25% distributor margin ($3.59/$3.20/$3.60, 175k cans, P(BE) 70.7%, vel 74%) and fails at 30%. **The real ceiling is about $0.83.**
  - $0.80 also gives the most cans of any compliant ≤$100k plan.
  - Its high velocity odds (83%) make it the best result on sell-through.
- **How to get there:** the gap-fill puts all-in COGS at $1.10–1.90 for a 7k run and $0.55–0.95 (likely $0.75, low confidence) at 250k–500k runs. 50k–100k runs need tolling of about $0.33, a can of about $0.30 and extract of $0.03–0.15, so they reach $0.80 only with bulk extract. This plan sells about 200k cans in 18 months, so $0.80 means 100k+ runs, or one run of about 250k with the cash and shelf-life exposure that brings. **Action:** get the co-packer quotes at 50k, 100k and 250k from gap-fill next step 1 before committing.
- **Risks:**
  - Volume depends on unsourced DTC and Amazon demand arriving without paid acquisition (C1). If it has to be bought, dtc-repeat shows it destroys value.
  - Amazon at $3.60–4.00 is far above the $1.89–2.50 market (C2). Treat Amazon as a token listing.
  - Broker fees are not modeled.
  - **Kill criterion:** if the 90-day velocity is under 1.5 u/s/w, or DTC is below about 300 organic orders/month, the plan's break-even no longer holds.

### Runner-up: $1.20 COGS plus two trade concessions, $100k launch
Distributor 15% + retailer 30% gives **$3.59 / $3.80 / $4.50: 145k cans, P(BE) 70.1%, P(vel) 74%**. If all four concessions land (distributor 15%, retailer 30%, trade 10%, freight $0.05): **$2.99 / $3.70 / $4.30, 170k cans, P(BE) 71.0%, P(vel) 90%**. This path needs no scale-up in production, but every pair needs at least one term at the bottom of the research range. A retailer margin of 30% implies a conventional channel with slotting that is not modeled. Against the gap-fill's 30% distributor baseline, these are steep asks. It sells about 25–30% fewer cans than the best path, and DTC and Amazon prices sit above the market ($3.80–4.20 DTC vs $2.33–3.17 for competitors).

### Outside the brief (only if the owner relaxes the retail floor)
Running retail as a loss-leader at **$1.20 COGS / $50k via the distributor** gives $3.49 / $3.00 / $4.00: **184k cans, P(BE) 70.8%, P(vel) 78%**, with retail at about −$0.08/can (3.49 × 0.351 − 0.10 − 1.20). It beats direct-to-store at the same settings (160k cans), because the distributor reaches more doors. At $1.50 COGS no compliant path exists at any tested budget, terms or channel.
