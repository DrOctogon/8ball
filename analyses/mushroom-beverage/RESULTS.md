# Mushroom beverage launch pricing: results

Model: `mushroom-pricing.8ball.yaml` (18 monthly periods, 5,000 trials, seed 1). The CLI is `target/release/8ball`.

## Bottom line

**No combination of prices meets the brief.** The optimizer found no feasible point. Two conditions fail at every price in range:

1. **The retail contribution floor cannot be met.** Selling to retail through a distributor at $1.50 COGS, the best result is **$0.15/can at a $4.99 shelf price**, short of the $0.25 floor. Meeting the floor needs an SRP of about **$5.27**. At that price only **16%** of trials stay above the 1.5 u/s/w delist line, against the 70% required. The margin floor and the sell-through requirement pull in opposite directions, and no price satisfies both. This constraint fails before any simulation runs: the optimizer rejected all 300 candidates on it, with a smallest violation of $0.0985/can.
2. **Breaking even by month 18 is out of reach.** P(cumulative profit > 0) is **0%** across the whole retail-price grid. With every price at its cap (the profit-maximizing corner), the best case is **1.3%**. At any shelf price low enough to pass the velocity test, retail loses money on each can, and with the $250k launch budget that keeps profit negative. *(Corrected after review; verified with `optimize --seed 1` on scratch copies.)* Remove the retail floor and the budget becomes the binding constraint. At **$0** budget the brief is feasible at retail $3.39, DTC $2.90 and Amazon $4.70, giving **188k cans**, P(break-even) 70.6% and P(velocity ≥ 1.5) 80%. At **$50k** it is feasible only by pricing DTC and Amazon high (retail $3.59, DTC $4.40, Amazon $4.90), which cuts volume to **129k cans**. At **$100k or more** it is infeasible at $1.50 COGS.

## Recommended prices (closest to the brief that holds up)

| Channel | Price | Contribution/can | Why |
|---|---|---|---|
| DTC 12-pack | **$2.80/can ($33.60)** | $0.28 | Lowest price on the $0.10 grid that clears the $0.25 floor, which maximizes volume. |
| Amazon 12-pack | **$3.80/can ($45.60)** | $0.27 | Lowest price that clears the floor. This is far above the $1.89–2.75 competitors, so in practice it means de-emphasizing Amazon. |
| Retail via distributor | **Don't launch through this route at $1.50 COGS.** If you launch anyway for distribution, use $3.59 SRP. | −$0.34 | $3.59 keeps P(velocity ≥ 1.5) at 74%. That leaves a margin against simulation noise over $3.69, which only just passes at 70.4%. The 70% velocity bar is a modeling choice, not a requirement from the owner. |

Results at these prices (retail $3.59, DTC $2.80, Amazon $3.80):

- **Cans sold over 18 months:** mean 195,000; P10 127,000, P50 190,000, P90 270,000.
- **P(break-even by month 18):** **0%**. Median cumulative profit is −$248k (P10 −$268k, P90 −$225k).
- **Retail velocity:** mean 2.0 u/s/w (P10 1.1, P50 1.9, P90 3.0) against a 1.5 delist line. **P(≥1.5) = 74%**. In this model velocity is constant across months, so the per-trial value equals the mean over the 18 months.

## Price chain, checked by hand (SRP $3.49)

- Distributor price: 3.49 × (1 − 0.40) × (1 − 0.25) = **$1.5705**
- Brand net: 1.5705 × (1 − 0.20 trade) − $0.10 freight − 0.02 × 1.5705 deductions = 1.2564 − 0.10 − 0.0314 = **$1.125**
- Contribution: 1.125 − 1.50 = **−$0.375/can**. This matches the model output exactly.
- Break-even SRP for the floor: (0.25 + 1.50 + 0.10) / (0.45 × 0.78) = **$5.27**

DTC at $2.80: 2.80 × 0.971 − (0.30 + 11.00)/12 − 1.50 = 2.7188 − 0.9417 − 1.50 = **$0.277**.
Amazon at $3.80: 3.80 × (1 − 0.15 − 0.18) − 9.30/12 − 1.50 = 2.546 − 0.775 − 1.50 = **$0.271**.

## Trade-off frontier (retail SRP; DTC $3.00 and Amazon $2.50 at their defaults)

| Retail SRP | Mean cans (18 mo) | P(velocity ≥ 1.5) | Retail $/can | P(break-even) |
|---|---|---|---|---|
| $2.99 | 223,810 | 90% | −$0.55 | 0% |
| $3.39 | 209,007 | 80% | −$0.41 | 0% |
| $3.59 | 203,241 | 74% | −$0.34 | 0% |
| $3.79 | 198,284 | 66% | −$0.27 | 0% |
| $3.99 | 193,986 | 59% | −$0.20 | 0% |
| $4.49 | 185,425 | 39% | −$0.02 | 0% |
| $4.99 | 179,082 | 23% | +$0.15 | 0% |

A 6×6 grid of DTC × Amazon prices (with retail at $4.99) peaks at P(break-even) = **1.3%**, at $5/$5. Volume across that same grid ranges from 215k cans (both channels at $2.50) down to 94k (both at $5).

## What drives the outcome (Sobol first-order share; tornado agrees)

| Driver | Volume | Profit |
|---|---|---|
| DTC base orders/month (100–1,000, **unsourced**) | 66% | 63% |
| Retail base velocity (0.5–4 u/s/w) | 17% | 10% |
| Amazon base packs/month (50–500, **unsourced**) | 12% | 18% |

Doors and elasticity each contribute under 5%. Elasticity matters little near the reference prices but grows as prices move away from them.

## Key assumptions

| Assumption | Value | Source |
|---|---|---|
| COGS | $1.50/can | owner |
| Retailer / distributor margin | 40% / 25% | Power Brands, Opener, Avenor |
| Trade spend | 20% of gross | Power Brands, Big Box Broker |
| Freight; deductions | $0.10/can; 2% | Power Brands example; Opener, Eightx |
| New-door cost | $28.50 (1 free case + ~$1.50 slotting) | Opener (case cost inferred) |
| Doors | 50/150/200 at launch → 300/500/800 by month 12 | Power Brands |
| Velocity at $3.49 | triangular 0.5 / 1.75 / 4 u/s/w | BevNET, Cascadia, Shopra |
| Delist threshold | 1.5 u/s/w | Cascadia, BevNET |
| Elasticity | triangular −2.6 / −1.5 / −0.8 | PMC review, Bijmolt 2005 (inferred for this category) |
| DTC | $11 ship/pick per 12-pack; 2.9% + $0.30 fees; 100/300/1,000 orders/mo at $3.00 | Sagum, Avenor; order volume inferred |
| Amazon | 15% referral, $9.30 FBA/12-pack, 18% average TACoS; 50/150/500 packs/mo at $2.25 | Amazon, Algorift, PPC Spider, Eva; volume assumed |
| Launch marketing (includes DTC CAC) | $250k over 18 months | 5614/Cultivar (inferred) |
| Contribution floor | $0.25/can | covers a $0.05–0.10 swing in deductions and fees, plus about $0.15 toward fixed costs |

Simplifications: contract and fee terms are fixed at their likely values rather than drawn as uncertain. There is no repeat or churn model for DTC; CAC is paid from the marketing budget. There are no cross-channel cannibalization effects and no delisting inside the 18 months.

## What would change the answer

- **COGS of $0.90 combined with a $100k launch budget makes the brief feasible.** I tested this on a scratch copy; it is not part of the deliverable model. The optimizer picked retail $3.59, DTC $3.20 and Amazon $3.60, for 175k cans, P(break-even) 70.7% and P(velocity ≥ 1.5) 74%. COGS of $1.00 is **not** enough with either a $250k or a $100k budget, because the retail floor then needs an SRP of about $3.85, which conflicts with the velocity bar at about $3.65.
- **Going direct to store with no distributor** saves about 25 points in the waterfall. This route is not modeled, and it is the research's own recommendation.
- **Real DTC and Amazon volume data.** These two drivers, both unsourced, account for about 80% of the uncertainty in volume and profit.
- **Dropping the retail floor and cutting the budget to ≤ $50k** also reaches 70% break-even (see Bottom line item 2). Retail then runs as a loss-leader for velocity, and DTC carries the margin. With a budget near $0, though, it is doubtful you can buy the DTC demand the model assumes, so lower COGS remains the more robust lever.
- **DTC + Amazon only (no retail)** is not modeled as a run. At the volume prices, those two channels contribute about $37k, which does not cover a $250k budget.

## Commands run (seed 1)

```
8ball validate mushroom-pricing.8ball.yaml           # ok (3 expected W103: per-can contributions are deterministic)
8ball run mushroom-pricing.8ball.yaml --seed 1
8ball tornado mushroom-pricing.8ball.yaml
8ball sensitivity mushroom-pricing.8ball.yaml --seed 1 --samples 4096
8ball decision-table ... --vars retail_srp --output total_units --points 11 --seed 1
8ball decision-table ... --vars retail_srp --output cumulative_profit_m18 --stat prob_above --threshold 0 --points 11 --seed 1
8ball decision-table ... --vars retail_srp --output retail_velocity --stat prob_above --threshold 1.5 --points 11 --seed 1
8ball optimize mushroom-pricing.8ball.yaml --seed 1 --apply mushroom-pricing.optimized.8ball.yaml   # no feasible solution
```

`--apply` printed "wrote mushroom-pricing.optimized.8ball.yaml", but **no file was written**, because there was no feasible best point. The message is a CLI bug (`crates/eightball-cli/src/optcmd.rs`, around line 185). The relaxed and what-if optimizations ran on scratch copies in `/tmp`.
