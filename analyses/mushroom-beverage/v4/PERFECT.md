# Perfect scenario: the best case the research allows

`perfect.py` produces `perfect.8ball.yaml` and `perfect.json`. Runs use `8ball run`, seed 1, 5,000 trials.

It starts from the operating model and changes three groups of inputs:
- **Levers you control, all executed well:**
  - Landed COGS **$0.90** for new batches. Research gives this as the target at 50k+ can scale.
  - Retailer margin 30%, distributor margin 20%, trade spend 10% (the best cell of the v2 terms grid).
  - Delivery cost $0.15/can.
- **Uncertain inputs, narrowed to the favorable end of each researched range:**
  - Velocity 2.0–4.0, centred on 3.0 (Odyssey reports 3–5).
  - Elasticity −0.8 to −1.5.
  - 600–800 distributor doors.
  - 300–500 Amazon packs/month.
  - 45–60 current doors.

  No value goes beyond what the research supports.
- **Facts left unchanged:** the 35,057 cans on hand at $1.91, $1,500/month overhead, and the batch-3 balance.

## Best plan in this world
Shelf price $3.49, +200 self-delivered doors, distributor from month 7, Amazon $3.50.
The search ranked plans by volume; it was not allowed to give up volume for margin.

The table compares this plan with the same decisions run in today's world: owner terms except trade at 10%, research-range inputs, and COGS $1.30.

| | Perfect scenario | Same decisions in today's world |
|---|---|---|
| P(accounting profit ≥ 0 at m18) | **96.4%** | 0% |
| P(cash ≥ 0 at m18) | 100% | 15.9% |
| P(velocity ≥ 1.5) | 100% | 77.6% |
| Cans in 18 months, mean | **151,562** (~8,400/month) | 67,994 |
| Profit at m18, P50 | **+$25.0k** | −$49.7k |
| Cash at m18, P10 / P50 | +$44.4k / +$63.0k | −$28.7k / −$12.4k |
| Peak new cash, P50 / P90 | $1.0k / $1.8k | $26.0k / $33.5k |
| Doors at m18 | 678 | 401 |
| New 3,000-gal batches | 5 | 2 |
| Contribution/can: self-delivered / distributor / Amazon | $1.00 / $0.72 / $0.67 | $0.30 / $0.10 / $0.27 |

This is the **only** setup in all the modeling so far that passes the owner's original test: 70% odds of accounting profit by month 18.

## What the perfect case depends on
Each row puts one input back to today's value while everything else stays perfect.

| Put back to today's value | P(profit) | Cans | Profit P50 |
|---|---|---|---|
| **COGS $0.90 → $1.30** | **0%** | 151,562 | −$22.4k |
| **Velocity centred on 1.75 (not 3.0)** | **41.6%** | 107,537 | −$4.8k |
| Amazon demand at 50–500 packs (not 300–500) | 73.1% | 129,194 | +$9.3k |
| Retailer margin 35% | 84.7% | 151,562 | +$12.4k |
| Trade spend 15% | 88.4% | 151,562 | +$14.9k |
| Elasticity back to the full range | 88.3% | 140,914 | +$17.8k |
| Distributor margin 25% | 88.6% | 151,562 | +$15.1k |
| Distributor doors 300–800 | 88.9% | 131,918 | +$14.3k |
| Delivery cost, current doors | 95.8–96.4% | ~151k | ~+$24k |

Two inputs decide the outcome:
- **COGS of $0.90.** It is required; at $1.30 even the perfect world loses money on paper.
- **Velocity near 3 cans per store per week.** It is what drives the volume.

The trade terms matter about 8–12 points each. The rest is small.

## Reality check
- The perfect case sells about 8,400 cans/month, **twice the ~4,200/month that batch 2 actually sold**.
- $0.90 COGS needs batches of 50k+ cans, or about 2× the current batch size. The model keeps 28,057-can batches, which understates the cash needed per batch.
- Treat this as the ceiling to steer toward, not a forecast. The plan to follow is still `PLAN.md`. This file says where the plan should push: costs to $0.90, and proof of 3 cans per store per week.
