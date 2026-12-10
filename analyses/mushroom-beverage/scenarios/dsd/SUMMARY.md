# Direct-to-store retail vs distributor

**Answer.** Going direct to independent stores does not make the brief feasible at either COGS when the $0.25/can retail floor is kept. Dropping the distributor margin lowers the shelf price (SRP) needed for the floor from $5.28 to **$4.71 at $1.50 COGS** and from $4.42 to **$4.06 at $1.20 COGS**. But the 70% velocity bar holds only up to about $3.59–3.74 (74% at $3.59, 68% at $3.74). At the floor prices, P(velocity ≥ 1.5) is only 31% and 56%. The optimizer found no feasible point at $250k, $100k or $50k for either COGS. If retail is allowed to run below the floor, direct-to-store is feasible only at a **$50k** budget:
- **$1.50 COGS:** retail $3.39 / DTC $3.30 / Amazon $4.70, 122k cans, P(break-even) 70%, P(velocity) 80%.
- **$1.20 COGS:** retail $3.19 / DTC $2.70 / Amazon $4.30, 160k cans, P(break-even) 70%, P(velocity) 86%.

In both cases it sells fewer cans than the distributor route at the same settings (129k and 184k), because it reaches 100–200 doors instead of 300–800. Direct-to-store gets closer at $100k (P(break-even) 69% at $1.20 and 55% at $1.50, against 60% and 37% via the distributor), but it does not reach 70%. Retail is a small channel here, about 19–21k of the cans, and self-distribution caps it there.

## Evidence (seed 1, `target/release/8ball`)

```
8ball validate dsd.8ball.yaml                      # ok; 3 expected W103 (per-can contributions are deterministic)
8ball run dsd.8ball.yaml --seed 1                  # retail contribution at $3.49 = -$0.3167 (hand check below)
sh run_grid.sh                                     # 24 optimize runs: {dsd, base} x COGS {1.50,1.20} x budget {250k,100k,50k} x floor {kept, dropped}
python3 summarize.py > summary.txt                 # reads grid/*.opt.json
python3 make_scenario.py                           # writes scenario.json from grid/*.opt.json
python3 floor_check.py > floor_check.txt           # minimum floor SRP, confirmed by 8ball run at SRP* and SRP* - $0.01
8ball optimize grid/c{1.50,1.20}_b50000_floorno.8ball.yaml --seed 1 --apply ...optimized.8ball.yaml
8ball run grid/c{1.50,1.20}_b50000_floorno.optimized.8ball.yaml --seed 1 --json
```

Hand check at SRP $3.49 and COGS $1.50:
- Wholesale: 3.49 × 0.60 = $2.094.
- Net: 2.094 × (1 − 0.20 trade − 0.02 deductions) − $0.10 freight − $0.35 route = $1.183.
- Contribution: 1.183 − 1.50 = **−$0.3167**, which matches the run.
- Floor SRP: (0.25 + COGS + 0.10 + route cost) / (0.60 × 0.78).

**Optimize results, direct to store** (full table in `scenario.json`; distributor rows are in the same file):

| COGS | Budget | Floor kept | Floor dropped |
|---|---|---|---|
| $1.50 | $250k / $100k / $50k | infeasible (P(velocity) 28% at the $4.79 floor price; P(break-even) 0% / 52% / 92%) | infeasible (best P(break-even) 1%) / infeasible (55%) / **feasible: 122k cans, P(break-even) 70%, P(velocity) 80%** |
| $1.20 | $250k / $100k / $50k | infeasible (P(velocity) 54% at the $4.09 floor price; P(break-even) 5% / 73% / 97%) | infeasible (4%) / infeasible (**69%**, 5,000-trial check) / **feasible: 160k cans, P(break-even) 70%, P(velocity) 86%** |

With the floor kept, the budget is not the problem at $50k–100k. Velocity fails, because the floor forces too high a shelf price. The decision grid uses $0.10 steps, so the lowest floor price on the grid is $4.79 and $4.09, not exactly $4.71 and $4.06.

**Minimum SRP that meets the $0.25 floor** (`floor_check.txt`; P(velocity) is measured at that SRP):

| Terms (40% retailer margin unless noted) | COGS $1.50 | COGS $1.20 |
|---|---|---|
| Route $0.35/can, no broker (model) | $4.71 (31%) | $4.06 (56%) |
| + 5% broker | $5.03 (22%) | $4.34 (45%) |
| + 10% broker | $5.40 (14%) | $4.66 (33%) |
| Route $0.20/can | $4.39 (43%) | $3.74 (68%) |
| Route $0.50/can | $5.03 (22%) | $4.39 (43%) |
| Route $0.20/can and 35% retailer margin | $4.05 (56%) | **$3.46 (79%)** |
| Distributor route (for comparison) | $5.28 | $4.42 |

Only the most favourable terms, combined with $1.20 COGS, bring the floor below the velocity limit. That case was not run through optimize, so break-even is unchecked for it.

**Self-distribution capacity and labor.** In the feasible $50k runs, retail moves only 18.7k cans (P10–P90 10k–28k) at $1.50 and 20.7k (11k–31k) at $1.20 over 18 months. At $0.20–0.50/can that pays **$6.5k–7.2k in total** for delivery (P90 $10–11k), or about $84–92 a week over 78 weeks. That covers the founder's time and a personal vehicle, not a paid driver and van. Real route cost is mostly fixed per week, so at these volumes the true per-can cost is likely well above $0.50. Weekly or biweekly service to 100–200 stops is also roughly one person's full route (my unsourced estimate), so going beyond about 200 doors means hiring or moving to a distributor. The model does not cap doors or labor; the door ceiling is the brief's 100–200 assumption.

## Assumptions and sources

| Assumption | Value | Source |
|---|---|---|
| Retailer margin (independents) | 40% (35–45%) | Power Brands (research.md §2) |
| Distributor margin | none; replaced by a route cost of $0.20 / $0.35 / $0.50 per can (triangular, unsourced) | task brief |
| Floor check route cost | $0.35 (likely value) | `optimize` constraints may only use inputs; the uncertain cost enters simulated profit only |
| Broker fee | 0% in the model; 5% and 10% shown above | brief; Opener says brokers charge 3–6% plus a retainer |
| Trade spend, deductions, freight | 20%, 2%, $0.10 inbound | research.md §3, §5; §11 keeps 20% trade for direct-to-store |
| Doors | 30 / 45 / 60 at launch, rising to 100 / 150 / 200 by month 12 | task brief (regional independents) |
| New-door cost | $28.50 (free case + slotting) | Opener, same as the base model |
| Velocity, elasticity, DTC, Amazon | unchanged from base | RESULTS.md, research.md |

## Limits

- The route cost is modeled per can. Real self-distribution is a weekly fixed cost, so the model understates route cost at low volume (see above).
- Velocity at independents uses the same 0.5 / 1.75 / 4 u/s/w as the distributor base. Independents may move fewer cans per store.
- For infeasible rows, `scenario.json` reports the closest point the optimizer simulated. With the floor kept, that is the best P(break-even) at the lowest grid SRP meeting the floor. With the floor dropped, it is the best P(break-even) among points with P(velocity) ≥ 70%. These are search samples, mostly at 1,000 trials, so they carry ±1–2 points of noise.
- The feasible $50k cases rely on Amazon at $4.30–4.70/can, far above the $1.89–2.75 competitors, and on DTC demand that is unsourced. DTC demand accounts for 85% of volume variance in `8ball run dsd.8ball.yaml`.
- Distributor comparison rows come from `base.8ball.yaml` run through the same grid. The $1.50 / $50k / no-floor distributor row matches RESULTS.md (129k cans).
