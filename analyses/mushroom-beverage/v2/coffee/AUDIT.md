# Independent audit: two-product model (coffee launched in month 7)

Audited: `build.py`, `two-sku.8ball.yaml`, `RESULTS.md`, `results.json`, `../plan-closest.8ball.yaml`, `../checks/checks.py`, `../checks/CHECKS.md`, `../checks/results.json`. Only `8ball run`, seed 1, 5,000 trials. Nothing but this file was changed.

## Verdict: sound with caveats

The model does what the owner facts say and every table number reproduces. Two sentences in the write-ups are wrong (D1, D2), and the headline "coffee roughly doubles the chance of profit" comes almost entirely from one unsourced Amazon assumption (C1).

## How it was checked

- I wrote my own month-by-month Python model from the YAML and the owner facts. It does not reuse `build.py`'s `resim`. It tracks real production lots for FIFO and an explicit cash ledger.
- It matches the CLI trial by trial on 29 outputs for the requested run (largest relative difference 2.7e-12).
- It also matches trial by trial on 91 further CLI runs covering every scenario in both `results.json` files (largest relative difference 1.3e-11). Aggregates recomputed from my model equal every published value.
- Re-running `build.py` and `checks.py` in a scratch copy reproduces `two-sku.8ball.yaml` and both `results.json` files byte for byte.

## Specific checks, all passed

| Check | Result |
|---|---|
| Owner facts in the YAML | All present: same can, $1.30 then $0.90, own 10k run, $3.49 shelf, launch month 7, distributor from month 7, no write-off, no unpaid DTC, overhead $1,500 charged once |
| Cannibalization | Applied once to retail and once to Amazon, only from month 7 |
| Coffee door cost | $28.50 once per store: every current door in month 7, then each new door |
| Coffee first run | Costed separately from the first drink's; only its own first 10,000 cans carry $1.30 |
| Cash | Pays for both products' runs when made |
| Double counting | None. My independently built contribution and costs match the CLI's, and contribution − costs = profit in all 5,000 trials |
| Coffee off = base plan | Yes, trial by trial on all 48 columns of the base plan's trials (draws and outputs), at $5.00 and $3.50 (largest difference 9e-13; 36.62%, −$2,625) |
| Pins in `model(pins=...)` | The assumption is removed and replaced by a fixed input. Coffee velocity ÷ first-drink velocity equals the pinned ratio in every trial, and the other draws are unchanged |
| NET60 receivable | Correct for both products. Peak cash matches my ledger, where invoices net of trade spend and deductions are collected two months later |
| `RESULTS.md` numbers | All match: one vs two at months 18/24/30/36, overhead table, all 30 grid cells, cash rows, 77.6% / 46.1% / 72.2%, $1,152 / $286, the $5.00 section |
| `CHECKS.md` numbers | All table numbers match: horizon, payment terms, Amazon price (including Amazon cans and per-can contributions), month-24 rows |

## Discrepancies

**D1. `RESULTS.md` line 60 is wrong.** It says "Coffee hurts when it sells half as well as the first drink and takes a quarter or more of its sales from it." The grid above it says otherwise.
- Month 18: coffee lowers the odds in every ratio-0.5 cell (14.1% / 9.9% / 5.0% against 15.9%) and at ratio 0.75 with 50% cannibalization (9.9%).
- Month 24: it lowers them only at ratio 0.5 with 50% (25.3% against 33.8%). Ratio 0.5 with 25% gives 35.3%, which is slightly better than one product.
- Fix: replace the sentence with those two statements.

**D2. `CHECKS.md` line 20 is wrong.** It says "In about a third of trials the business loses money every month, so waiting does not fix it."
- Correct value: about 18%. 17.1% of trials lose money in each of the first 36 months, and 18.0% lose money over months 25–36.
- The third (33.4%) is the share still unprofitable at month 36. About half of those earn money monthly and recover later.
- The plan does pass 70% with more time: 70.1% at month 42, 72.2% at month 48, 74.6% at month 60, 79.1% at month 120. The month-42 figure is from my model; the others are CLI runs.
- Fix: "In about 18% of trials the business loses money every month, so waiting does not fix those. The plan reaches 70% at about month 42."

**D3. `CHECKS.md` line 34 is loose (minor).** "About 40–55% at the median" covers only two of the three late-payment rows.
- Correct values: +21% (30 days), +38% (60 days), +55% (60 days plus two months of stock).
- "$50k, not $22k" compares a P90 with a P50. Like for like it is $22.2k → $34.5k at P50 and $30.8k → $51.7k at P90.

**D4. `two-sku.8ball.yaml` header is stale (minor).** The first lines, `name` and `description` are still the single-product plan's. They say "closest point", "Amazon $5.00/can" and "18-month", while this file is two products at $3.50.
- Fix: add an edit in `build.py` that replaces the header, name and description.

**D5. The `optimize` block in `two-sku.8ball.yaml` is not valid for two products.** It was not run, so no published number is affected.
- There is no $0.25 floor on `coffee_amazon_price_per_can` and no velocity requirement on either product after launch.
- With unequal Amazon prices, `amazon_units` can go negative (for example first drink $5.00, coffee $2.50, elasticity −2.6, ratio 1.5, cannibalization 0.5).
- Fix before anyone optimizes this file: add the coffee Amazon floor and the velocity requirements, and stop first-drink Amazon units going below zero.

**D6. `RESULTS.md` omits one effect (minor).** Holding two months of stock also lowers the month-18 chance of profit from 30.3% to 27.9% (mean −$7,251), through storage cost. The 60-day case alone leaves profit unchanged, as stated.

## Caveats on the modeling choices

**C1. Coffee's Amazon demand is the misleading choice.** Coffee gets a second helping of the first drink's Amazon base demand (ratio × the same draw), from month 7, with no ramp. That base is the "no benchmark found" number. Almost all of the gain comes from it:

| Two products at $3.50 (CLI) | Month 18 | Month 24 | Month 36 |
|---|---|---|---|
| As published | 30.3% | 56.7% | 75.9% |
| Coffee Amazon demand at half the first drink's | 20.5% | 46.9% | 68.9% |
| Coffee in stores only, no coffee Amazon listing | 12.7% | 37.4% | 59.9% |
| One product | 15.9% | 33.8% | 50.9% |

In stores alone, coffee makes month 18 worse than one product (12.7% against 15.9%, mean profit −$13.6k against −$10.0k). Its free cases and its $1.30 first run are not paid back in 12 months. Amazon is 32% of coffee cans but nearly all of the month-18 gain. `RESULTS.md` should say this next to the headline; the line in Limits is not enough.

**C2. Door expansion uses the first drink's velocity before coffee.** This contradicts the model's own 1.5 rule. In 31.4% of trials the first drink is above 1.5 alone and below it once coffee is on the shelf, yet doors still expand. Coffee is below 1.5 in 27.8% of trials and still gets every door. The effect on the headline is small: gating each product on its own velocity gives 31.7% at month 18 and 54.9% at month 24 (my model only). Not wrong enough to change the answer.

**C3. The per-product velocity bar is the right test,** since stores drop products one at a time. `RESULTS.md` reports it correctly. The chance that both products hold 1.5 is 43.1%. These figures depend only on the two guessed coffee assumptions.

**C4. The headline rests on two guesses.** The coffee ratio is centred on 1.0 (parity with the first drink) and cannibalization on 25%. The grid runs from 5% to 63% at month 18. `RESULTS.md` says so in Limits.

**C5. Smaller points.**
- Coffee is in every door at full velocity from its first month. Listed in Limits.
- `build.py` switches coffee off by setting launch month 99, so a horizon of 99 months or more would switch it on. No published run goes past 36.
- `build.py`'s own check compares 5 outputs and its coffee-off check compares only the two aggregates. Both hold under my wider checks.
- Output names and labels still say "m18" and "18 months" at longer horizons.
- No can is older than 36 months inside any published horizon, so no write-off is consistent.
