# Trade-term negotiation sensitivity (distributor route)

**Answer.** At **$1.50 COGS, no tested concession or combination of concessions makes the brief feasible**, at either a $100k or a $250k budget. If all four terms go to their best tested values (distributor 15%, retailer 30%, trade 10%, freight $0.05), the $0.25 retail floor needs only a $3.44 SRP, which passes the velocity bar. Break-even still fails: the best price corner that passes velocity reaches **67%** P(break-even) at $100k and **2%** at $250k, against the 70% required. At **$1.20 COGS with a $100k budget**, 30 of the 72 term combinations are feasible. No single concession is enough. The smallest combinations that work take **two concessions**: distributor 15% + retailer 30%, retailer 30% + trade 10%, distributor 15% + trade 10%, distributor 20% + retailer 30%, or retailer 30% + trade 15%. Each of these lands right at the line (P(break-even) 70.0–70.3%) with 133k–145k cans. Every one also needs at least one term at the bottom of the research range. Nothing is feasible at a $250k budget at either COGS. Making the terms uncertain barely widens the profit range: P10–P90 grows by **$1.5k (+3.5%)**. Profit uncertainty comes from demand, not from terms.

## Method

- **Minimum SRP for the floor (closed form; the model is linear in SRP):**
  `SRP_min = (0.25 + COGS + freight) / [(1 − retailer) × (1 − distributor) × (1 − trade − 0.02 deductions)]`
  Check at current terms and $1.50 COGS: 1.85 / (0.60 × 0.75 × 0.78) = **$5.27**, which matches RESULTS.md. A spot check of one variant at $1.50 COGS (distributor 15%, retailer 30%, trade 10%, freight $0.05) at a $3.49 SRP: 3.49 × 0.70 × 0.85 × 0.88 − 0.05 − 1.50 = **$0.2774**. The 8ball run gives the same $0.2774.
- **Velocity cap.** Velocity depends only on SRP. Terms do not affect it. `decision-table` puts P(velocity ≥ 1.5) at 77.6% at $3.49, 74.0% at $3.59, **70.4% at $3.69** and 66.2% at $3.79. So the retail floor and the velocity bar can only both hold when SRP_min ≤ $3.69.
- **Grid.** `sweep.py` writes one variant of `base.8ball.yaml` for each combination of COGS {1.50, 1.20}, budget {$100k, $250k}, distributor {15, 20, 25, 30%}, retailer {30, 35, 40%}, trade {10, 15, 20%} and freight {$0.05, $0.10}. That is 288 files, and only those six inputs change. It validates each file, runs `optimize --seed 1`, and writes `grid/*.opt.json` and `sweep.csv`.

## One concession at a time (others at current terms: 25% / 40% / 20% / $0.10)

| Concession | SRP_min @ $1.50 | SRP_min @ $1.20 | Feasible? ($100k or $250k) |
|---|---|---|---|
| none (current) | $5.27 | $4.42 | No / No |
| distributor 15% | $4.65 | $3.90 | No / No |
| distributor 20% | $4.94 | $4.14 | No / No |
| distributor 30% (worse) | $5.65 | $4.73 | No / No |
| retailer 30% | $4.52 | $3.79 | No / No |
| retailer 35% | $4.87 | $4.08 | No / No |
| trade 10% | $4.67 | $3.91 | No / No |
| trade 15% | $4.95 | $4.15 | No / No |
| freight $0.05 | $5.13 | $4.27 | No / No |
| all four best | $3.44 | $2.87 | $1.50: No / No. $1.20: **Yes** at $100k, No at $250k |

Each single concession leaves SRP_min above the $3.69 velocity cap. Freight barely matters: each $0.05 moves SRP_min by only about $0.10–0.14.

## Combinations that make it feasible (COGS $1.20, $100k; optimize seed 1, 5,000-trial refine)

| Concessions (others at current terms) | SRP_min | Prices retail / DTC / Amazon | Cans | P(vel ≥ 1.5) | P(BE) |
|---|---|---|---|---|---|
| distributor 15% + retailer 30% | $3.34 | $3.59 / $3.80 / $4.50 | 145,382 | 74.0% | 70.1% |
| retailer 30% + trade 10% | $3.36 | $3.49 / $4.00 / $4.50 | 142,669 | 77.6% | 70.3% |
| distributor 15% + trade 10% | $3.45 | $3.49 / $4.10 / $4.90 | 138,154 | 77.6% | 70.1% |
| distributor 20% + retailer 30% | $3.55 | $3.59 / $4.20 / $4.90 | 133,063 | 74.0% | 70.2% |
| retailer 30% + trade 15% | $3.56 | $3.59 / $4.20 / $4.90 | 133,063 | 74.0% | 70.0% |
| all four (15% / 30% / 10% / $0.05) | $2.87 | $2.99 / $3.70 / $4.30 | 170,204 | 90.0% | 71.0% |

All 30 feasible combinations are listed in `sweep.csv`. To pay back a $100k budget, the optimizer raises DTC and Amazon prices well above the $2.80 and $3.80 in RESULTS.md, so volume (133k–170k cans) comes in below the 195k of the base plan. I re-ran the "retailer 30% + trade 10%" and "all four" rows with `8ball run` at those prices, and both reproduced exactly.

**Why $1.50 fails even with every concession.** With all four terms at their best values ($100k budget), retail earns $0.28–0.38 per can at $3.49–3.69. With DTC and Amazon both at $5.00, P(break-even) is 63.7%, 65.7% and **67.1%** at $3.49, $3.59 and $3.69. Raising retail price further helps break-even but fails velocity. For example, the optimizer reached 76.5% P(break-even) at $4.99, where velocity is only 21.7% (1,000-trial screening values). At $250k the best is 2.5%.

## How realistic is each concession (research.md)

- **Retailer 30%:** low realism. Natural/independent runs 35–45%, so 30% is only the bottom of the conventional and convenience ranges (30–40%). Getting there means changing channel, and conventional chains bring cash slotting ($5k–75k per SKU). The model doesn't include that slotting: door cost is fixed at $28.50. Retailer 35% is plausible, because it is the conventional likely value or the bottom of natural.
- **Distributor 15%:** low to medium. Opener and Avenor go as low as 15%, but Power Brands' range is 22–30%, and a new brand has little leverage. Distributor 20% is medium (inside Opener's and Avenor's ranges).
- **Trade 10%:** low. It is the bottom of the research range (Eightx 10–20 pts; Power Brands 15–30%; Big Box Broker 15–25%), and a launch usually needs heavier promotion. Trade 15% is medium (the bottom of Big Box Broker's range).
- **Freight $0.05:** low to medium, and it hardly matters. The only sourced figure is the $0.08 example; $0.05–0.20 is inferred.

Every feasible two-concession combination needs **retailer 30% or trade 10% or distributor 15%**, each at the low end of its research range. The least demanding pair is probably **distributor 20% + retailer 30%**, since distributor 20% sits mid-range. It works only in a conventional channel, and only at $1.20 COGS.

## Uncertain terms (`terms-uncertain.8ball.yaml`)

The terms were drawn from triangular distributions using the research low/likely/high values: retailer 35/40/45%, distributor 15/25/30%, trade 10/20/30%, freight $0.05/0.10/0.20. Run at COGS $1.50 and $250k, with the RESULTS.md prices ($3.59 / $2.80 / $3.80), seed 1, 5,000 trials:

| | Profit P10 | P50 | P90 | P10–P90 width |
|---|---|---|---|---|
| Fixed terms (`base.8ball.yaml`) | −$268,380 | −$248,328 | −$225,416 | $42,964 |
| Uncertain terms | −$268,731 | −$247,025 | −$224,259 | $44,473 (+$1,509, +3.5%) |

- Retail contribution per can spreads to −$0.455 (P10) through −$0.195 (P90), against a fixed −$0.340. Even at P90 it stays below zero, far from the floor.
- Together the four terms explain about 10% of profit variance: trade 4.8%, distributor 2.5%, retailer 2.0%, freight 1.1%. DTC orders explain 63%.
- Mean cans are unchanged at 195,021, because the terms do not affect demand.

## Assumptions

- Everything not listed above follows `base.8ball.yaml` and RESULTS.md: deductions 2%, door cost $28.50, demand distributions, and DTC and Amazon fees. Term ranges come from research.md findings 2, 3 and 5 and its parameter table.
- Feasibility here means what the 8ball optimizer reports: CMA-ES, 300 candidates, 1,000 trials per candidate, leaders refined at 5,000 trials, seed 1, on the existing price grids. SRP is on $0.10 steps from $2.99.

## Limits

- **Feasible results sit on a knife edge.** P(break-even) is 70.0–70.3% for every two-concession combination. A different seed or sample size could flip some of them. Treat them as borderline.
- **Some near-misses may be search misses.** The optimizer found no solution for 8 combinations at $1.20 and $100k whose SRP_min rounds to $3.69 (velocity 70.4%). They are also borderline on break-even, so I did not search them exhaustively.
- **Lower retailer margin is modeled with no other change.** In a conventional channel, slotting would also rise. That cost is not modeled, so the "retailer 30%" combinations are optimistic.
- **The uncertainty widening was measured at one price point (COGS $1.50, $250k).** I did not test it at the $1.20 feasible points.

## Commands run (all seed 1)

```
8ball validate base.8ball.yaml terms-uncertain.8ball.yaml            # ok (expected W103 warnings only)
8ball decision-table base.8ball.yaml --vars retail_srp --output retail_velocity --stat prob_above --threshold 1.5 --points 21 --seed 1
python3 sweep.py        # 288 x (8ball validate + 8ball optimize --seed 1 --json) -> grid/, sweep.csv; "30 feasible of 288"
python3 runstats.py grid/c1.50_b100000_dm0.15_rm0.30_ts0.10_fr0.05.8ball.yaml {3.49,3.59,3.69} 5 5
python3 runstats.py grid/c1.50_b250000_dm0.15_rm0.30_ts0.10_fr0.05.8ball.yaml 3.69 5 5
python3 runstats.py grid/c1.20_b250000_dm0.15_rm0.30_ts0.10_fr0.05.8ball.yaml 3.69 5 5
python3 runstats.py grid/c1.20_b100000_dm0.25_rm0.30_ts0.10_fr0.10.8ball.yaml 3.49 4.0 4.5
python3 runstats.py grid/c1.20_b100000_dm0.15_rm0.30_ts0.10_fr0.05.8ball.yaml 2.99 3.7 4.3
python3 runstats.py {base,terms-uncertain}.8ball.yaml 3.59 2.80 3.80   # runstats.py wraps `8ball run --seed 1 --json --decision ...`
```

`optimize` exits with status 1 when it finds no feasible solution, so `sweep.py` treats that exit code as a result rather than an error. In the JSON, `best` is a 0-based index into `candidates`, not a candidate id.
