# COGS × launch-budget feasibility frontier (distributor model)

**Answer.** With the retail $0.25/can floor kept, the brief (floors in all three channels, P(break-even by month 18) ≥ 70%, P(retail velocity ≥ 1.5 u/s/w) ≥ 70%) is feasible only at **COGS ≤ $0.90** and a **launch budget ≤ $100k**. At $0.90 it works at $0, $50k and $100k (best at $100k: retail $3.59 / DTC $3.20 / Amazon $3.60, 175k cans, P(break-even) 70.7%, which is thin). At **$250k no tested COGS works, not even $0.80** (best P(break-even) 16%). **Every COGS from $0.94 up fails at every budget.** Above about $0.92, the retail floor pushes SRP to $3.69 or more, and there velocity drops below the 70% bar. **Negotiate a co-packer COGS of $0.90 or less; ask for $0.80.** At $0.80, SRP can be $3.29, which buys about 5–20% more cans (241k vs 230k at $0–50k; 209k vs 175k at $100k), 83% velocity odds and more room on break-even.

## Full grid (`optimize --seed 1`, 300 candidates; feasible bests re-checked at 5,000 trials)

Prices are retail SRP / DTC per can / Amazon per can. "Why" for infeasible cells uses the best value among the 300 searched candidates (1,000 trials each) that pass all three per-can floors.

| COGS | $0 | $50k | $100k | $250k |
|---|---|---|---|---|
| 0.80 | ✅ 3.29/2.50/2.80 · 241k cans · BE 100% · vel 83% | ✅ 3.29/2.50/2.80 · 241k · BE 94.8% · vel 83% | ✅ 3.29/2.70/4.00 · 209k · BE 70.9% · vel 83% | ❌ break-even: max 16% |
| 0.90 | ✅ 3.59/2.50/2.90 · 230k · BE 100% · vel 74% | ✅ 3.59/2.50/2.90 · 230k · BE 87.3% · vel 74% | ✅ 3.59/3.20/3.60 · 175k · BE 70.7% · vel 74% | ❌ break-even: max 12% |
| 0.94* | ❌ velocity: max 69% | ❌ velocity: max 69% | ❌ velocity: max 69% | ❌ both: BE max 12%, vel max 69% |
| 0.95* | ❌ velocity: max 65% | ❌ velocity: max 65% | ❌ velocity: max 65% | ❌ both |
| 1.00 | ❌ velocity: max 62% | ❌ velocity: max 62% | ❌ velocity: max 62% | ❌ both: BE max 11% |
| 1.10 | ❌ velocity: max 49% | ❌ velocity: max 49% | ❌ velocity: max 49% | ❌ both: BE max 8% |
| 1.20 | ❌ velocity: max 38% | ❌ velocity: max 38% | ❌ velocity: max 38% | ❌ both: BE max 5% |
| 1.30 | ❌ velocity: max 28% | ❌ velocity: max 28% | ❌ velocity: max 28%; BE max 68% | ❌ both: BE max 0% |
| 1.50 | ❌ retail floor (best candidate still $0.0985/can short) | ❌ same | ❌ same | ❌ same |

\* Boundary probes added because the frontier falls between the 0.90 and 1.00 grid points.

**Highest working COGS by budget:** $0 → $0.90; $50k → $0.90; $100k → $0.90; $250k → none (≤ $0.80 is not enough).

## Why the frontier is where it is

- Retail floor: brand net = 0.351 × SRP − $0.10, so the floor needs SRP ≥ (COGS + 0.35) / 0.351. At COGS 0.80 that gives $3.28 (grid $3.29). At 0.90 it gives $3.56 ($3.59), at 0.94 $3.68 ($3.69) and at 1.00 $3.85 ($3.89).
- The velocity bar holds only up to SRP $3.59 (74%). In the search, $3.69 scored 69% at 1,000 trials, a fail. The base RESULTS run at 5,000 trials scored it 70.4%, so it is a coin flip. Working through the same formula, a COGS of $0.91 still clears the floor at $3.59. **$0.90–0.91 is the true ceiling** (0.91 itself was not run).
- At $250k, the contribution at prices that keep velocity up cannot pay back the budget in 18 months. At $100k, break-even only just clears (70.7–70.9%), and at $0.80 COGS the optimizer had to raise Amazon to $4.00 to get there.

## Commands run (all seed 1)

```
./run_grid.sh        # per cell: sed COGS + budget into grid/c<COGS>_b<budget>.8ball.yaml, then
                     #   8ball validate <file>   (all 36 ok; 3 expected W103 warnings each)
                     #   8ball optimize <file> --seed 1 --json > grid/c<COGS>_b<budget>.opt.json
python3 summarize.py # best feasible prices, mean cans, P(BE), P(vel) per cell
python3 why.py       # for infeasible cells: which requirement fails, and by how much
```

## Assumptions (all inherited from base.8ball.yaml; sources in ../../RESULTS.md and ../../research.md)

- Only `cogs` and `launch_marketing_budget` vary. Everything else is the base model: 40% retailer and 25% distributor margins, 20% trade, $0.10 freight and 2% deductions (Power Brands, Opener, Avenor, Eightx), velocity of 0.5/1.75/4 u/s/w at $3.49 (BevNET, Cascadia, Shopra), elasticity of −2.6/−1.5/−0.8 (PMC review, Bijmolt 2005), and DTC and Amazon volumes (inferred, unsourced).
- The research brief already flags "COGS of about $1.00 or less" as the condition for distributor wholesale to work (research.md summary, finding 11 and next step 3). This grid sharpens that to about $0.90.

## Limits

- DTC and Amazon demand do not depend on budget. That makes the $0 and $50k cells optimistic, since DTC paid acquisition is meant to come out of the budget.
- DTC sits at its $2.50 lower bound in several cells, so volume there is capped by the decision range, not by economics.
- The infeasible "max" values come from a 300-candidate CMA-ES search at 1,000 trials, not an exhaustive grid. The budget where break-even fails, somewhere between $100k and $250k, was not pinned down.
- The 70% velocity bar is a modeling choice. If it moved to 65%, the frontier would shift to about $0.94 (0.95 scored 64.7%).
