# Coffee mushroom elixir: second product launched in month 7

Model: `two-sku.8ball.yaml`, built by `build.py` from the audited `../plan-closest.8ball.yaml`. All numbers are `8ball run`, seed 1, 5,000 trials, no DTC ads, $0 launch budget, overhead $1,500/month. Raw numbers are in `results.json`.

## Answer

Adding the coffee product roughly doubles the chance of profit **only if coffee also sells on Amazon as well as the first drink does**. With coffee in stores only, it lowers the chance at month 18. Either way the plan misses the 70% bar at month 18. With both products at $3.50 a can online and coffee's Amazon demand equal to its store demand ratio:

| | One product | Two products |
|---|---|---|
| Chance of profit by month 18 | 15.9% | **30.3%** |
| Chance of profit by month 24 | 33.8% | **56.7%** |
| Chance of profit by month 30 | 44.3% | 69.4% |
| Chance of profit by month 36 | 50.9% | 75.9% |
| Mean profit at month 18 | −$10.0k | −$6.3k |
| Cans by month 18 | 62k | 98k (47k first drink, 51k coffee) |
| Peak cash, P50 / P90 | $27k / $33k | $42k / $52k |

How much the result depends on coffee's Amazon sales (chance of profit, two products):

| Coffee's Amazon demand | Month 18 | Month 24 | Month 30 | Month 36 |
|---|---|---|---|---|
| None (stores only) | 12.7% | 37.4% | 52.0% | 59.9% |
| Half the first drink's | 20.5% | 46.9% | 61.1% | 68.9% |
| Equal to the first drink's (table above) | 30.3% | 56.7% | 69.4% | 75.9% |
| *One product, for reference* | *15.9%* | *33.8%* | *44.3%* | *50.9%* |

Two things get worse with the second product:
- **The first drink's sell-through.** Once coffee is on the shelf, the chance the first drink stays at 1.5 units/store/week or more falls from 77.6% to **46.1%**, below the 70% bar. Coffee itself clears 1.5 in 72.2% of trials.
- **Cash.** With stores paying in 60 days, peak cash is $57k (P50) and $81k (P90). With two months of stock as well it is $64k and $95k, and the month-18 chance of profit falls from 30.3% to 27.9% because of storage cost.

## What the model assumes

Owner facts: same can, $1.30 for the first 10,000 coffee cans and $0.90 after, its own 10k minimum run, $3.49 shelf price, 3-year shelf life, launch in month 7 alongside the first drink.

Choices made here:
- **Online price $3.50 a can for both products.** It is the lowest 10-cent price that clears the $0.25 floor on first-run cans on Amazon (floor price $3.47), and it is 40% above the top of the competitor range ($2.50).
- **Coffee demand** is the first drink's demand times a ratio drawn from 0.5 / 1.0 / 1.5, in stores and on Amazon. No data supports this.
- **Cannibalization:** 10% / 25% / 50% of coffee cans replace a can of the first drink. No data supports this.
- Coffee sells in the same stores from month 7, all through the distributor, with one free case per store ($28.50).
- Overhead is shared. Coffee has no paid DTC.

## Floor on first-run coffee cans

Every coffee can sold in stores goes through the distributor, where a $1.30 can earns $0.01. About 4.8k first-run coffee cans sell that way, $0.24 short each: **$1,152** in total. The first drink's shortfall is $286 at this Amazon price. Amazon at $3.50 clears the floor on first-run cans ($0.27).

## Sensitivity to the two coffee assumptions (chance of profit)

Month 18:

| Coffee demand ratio | Cannibalization 10% | 25% | 50% |
|---|---|---|---|
| 0.5 | 14.1% | 9.9% | 5.0% |
| 0.75 | 27.1% | 20.3% | 9.9% |
| 1.0 | 41.0% | 32.0% | 16.8% |
| 1.25 | 52.8% | 43.0% | 24.0% |
| 1.5 | 63.1% | 52.8% | 32.0% |

Month 24:

| Coffee demand ratio | Cannibalization 10% | 25% | 50% |
|---|---|---|---|
| 0.5 | 40.7% | 35.3% | 25.3% |
| 0.75 | 55.3% | 48.2% | 35.3% |
| 1.0 | 66.8% | 59.4% | 44.0% |
| 1.25 | 75.5% | 68.5% | 52.2% |
| 1.5 | 81.4% | 75.5% | 59.4% |

One product alone gives 15.9% at month 18 and 33.8% at month 24. At month 18, coffee lowers the chance in every cell where it sells half as well as the first drink, and at a ratio of 0.75 with 50% cannibalization. At month 24 it lowers the chance only at a ratio of 0.5 with 50% cannibalization.

## Overhead (two products, $3.50 online)

| Overhead per month | Month 18 | Month 24 |
|---|---|---|
| $875 | 57.5% | **81.1%** |
| $1,000 | 51.5% | **76.6%** |
| $1,250 | 40.1% | 66.8% |
| $1,500 | 30.3% | 56.7% |
| $2,000 | 15.0% | 39.2% |

## At $5.00 online (the earlier plan's price)

Two products: 51.7% at month 18, **73.7%** at month 24. One product: 36.6% and 53.9%. Amazon demand at $5.00 is the least reliable number in the model.

## Checks

- With coffee switched off, the model reproduces the audited single-product plan exactly (36.62%, mean profit −$2,625).
- An independent month-by-month re-implementation in Python matches the CLI on all 5,000 trials for profit, peak cash and cans. It was run four ways: two products at 18 and 24 months, two products at $5.00, and coffee off. The largest relative difference is 9e-12.
- Payment timing changes cash but not profit (asserted).

## Limits

- The coffee demand ratio and cannibalization are guesses; the tables above show how much they matter.
- Both products use one price-sensitivity draw. Coffee's Amazon demand is the first drink's times the coffee demand ratio; the table near the top shows the result with none or half of that.
- Store expansion depends on the first drink's sales speed before coffee launches. The chance both drinks hold 1.5 units/store/week is lower than either alone (the audit puts it at 43.1%).
- No production lead time. The first coffee run is paid for in month 7.
- Demand does not ramp up, and stores do not drop a slow product.
