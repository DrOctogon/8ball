# The operating plan to follow (v4)

**In one line:** sell the ~35,000 cans already paid for through stores you deliver to yourself and through Amazon. Cut trade spend to 10%. Do not order batch 4 until a written quote shows landed COGS of **$1.30/can or less**. Add a distributor only once COGS is **$1.15 or less**.
If demand stays anywhere near what batch 2 actually sold, this plan clears every per-can floor. It also has a 94–98% chance of being cash-positive at month 18.

Model: `operating.8ball.yaml`. The plan itself: `recommended.8ball.yaml`. The search: `plan.py` (10,800 grid points → `results.json`). The plan and its sensitivities: `recommended.py` → `recommended.json`. All runs use `8ball run`, seed 1, 5,000 trials.
Validation: with no stock and the v2 launch setup, `operating.8ball.yaml` reproduces the v2 actual-COGS central case exactly (asserted).

## What "success" means here
The owner's tests, applied going forward from today:
1. **Every active channel earns at least $0.25/can** at the landed COGS of new batches.
2. **P(retail velocity ≥ 1.5 u/s/w) ≥ 70%**, so stores keep the product.
3. **P(cash at month 18 ≥ 0) ≥ 70%.** The 35,057 cans on hand are already paid for (sunk). The only cash still owed on them is the $5,051 batch-3 co-packer balance, which the model pays in month 1.
4. Objective: as many cans sold as possible.

The owner's original test was accounting break-even (profit ≥ 0) by month 18 with 70% odds. **No plan in the search meets it** except the most optimistic combination. The reason: the stock on hand must be expensed at its actual $1.91/can, about $21k more than the same cans would cost at $1.30. The table reports accounting profit next to cash.

## The plan

| Lever | Setting | Why |
|---|---|---|
| Shelf price | **Hold $3.49** | Higher prices lower velocity. At $3.79, P(velocity ≥ 1.5) falls to 66%; at $3.99, to 59%. Both fail test 2. |
| Trade spend | **10% (from 15%)** | Self-distributed stores then net $1.90/can (from $1.78). That raises the COGS ceiling from $1.23 to $1.34. Without it, the plan fails at $1.30 (table below). |
| Batch 4 | **Order only at landed COGS ≤ $1.30** (hard ceiling $1.34) | Above $1.34, self-distributed cans miss the $0.25 floor. The cost path is below. |
| Retail growth | **Self-deliver: +200 regional doors by month 12**, added only while velocity ≥ 1.5 | Each step from 0 → 100 → 200 doors adds volume and cash. The model has no limit on founder delivery capacity (see risks). |
| Distributor | **None until landed COGS ≤ $1.15** (Gate B) | At $3.49, a distributor at 25% nets the brand $1.40/can. That clears the floor only at COGS ≤ $1.15. |
| Amazon | **$4.50/can** ($54 per 12-pack) | Earns $0.94/can at $1.30. $5.00 is safer if demand is weak; $4.00 sells more but loses on cash. |
| Paid DTC | **Off** | v2 found LTV/CAC of 0.23–0.52; it never pays back. |
| Coffee SKU | **Wait until Gate A is passed** | It would tie up another ~$37k run at today's costs. |

### The gates
- **Gate A: before the batch-4 PO** (around month 7–9 at the current pace). Two conditions:
  1. A signed quote shows landed COGS ≤ $1.30, covering co-packer, cans, juice, extracts and inbound freight.
  2. Trailing 3-month sales are **≥ 3,000 cans/month**.

  If the pace is below that, demand is tracking the research-only scenario. In that case, move Amazon to $5.00 and delay batch 4 until the stock runs low.
- **Gate B: distributor.** Landed COGS ≤ $1.15, or a distributor margin of 20% or less, plus velocity ≥ 1.5 at the 90-day store review.
- **Stop rule.** If no quote reaches $1.34 or less, do not make batch 4 at $3.49. Sell through the stock and stop. The only levers left are a higher shelf price, which fails the velocity test, or retailer margin below 35%.

## Results (recommended plan, 18 months from today)

Demand scenarios (`demand_scale` multiplies every channel):
- **research** = the v2 assumptions, about 1,500 cans/month at launch.
- **observed pace** = ×2.8, which matches the ~21,000 batch-2 cans actually sold in about 5 months (~4,200/month).
- **mid** = ×2.

| Demand | Plan meets success? | P(cash ≥ 0) | Cash at m18 P10 / P50 | P(accounting profit ≥ 0) | Cans (mean) | Peak new cash P50 / P90 | Batch 4 month (P50) | New runs |
|---|---|---|---|---|---|---|---|---|
| research | **No** (66.8%) | 66.8% | −$11.4k / +$6.6k | 0% | 40,006 | $6.0k / $14.5k | 16 | 1 |
| mid | Yes | 93.8% | +$3.0k / +$24.4k | 24.0% | 80,013 | $1.8k / $6.0k | 9 | 2 |
| observed pace | Yes | 97.9% | +$11.8k / +$38.5k | 55.3% | 112,018 | $0 / $3.2k | 7 | 3 |

Per can at $1.30 COGS:

| Channel | Contribution |
|---|---|
| Self-distributed | +$0.30 |
| Amazon at $4.50 | +$0.94 |
| Distributor | +$0.10 (below the floor, which is why there is no distributor) |

Velocity P = 77.6% in every case. The stock sells through by month 8 at the observed pace, or month 17 under research demand.

### Sensitivities (P(cash ≥ 0): research / mid / observed pace)

| Change from the plan | Result | Meets success? |
|---|---|---|
| Trade spend stays 15% | 60.4 / 88.1 / 94.8% | **No in any scenario**: self-distributed cans earn $0.18 |
| COGS $1.20 | 71.4 / 97.3 / 99.4% | Yes in all three |
| COGS $1.35 | 63.9 / 90.8 / 96.1% | **No**: self-distributed cans earn $0.246 |
| COGS $1.50 | 55.2 / 76.1 / 84.5% | **No**: floors fail |
| Amazon $5.00 | 71.1 / 95.5 / 99.2% | Yes in all three, with 6% fewer cans |
| Amazon $4.00 | 57.0 / 87.3 / 95.5% | Yes in mid and observed pace |
| +100 doors (not 200) | 68.3 / 93.2 / 97.7% | Mid and observed pace; 20% fewer cans |
| Gate B: COGS $1.10 + distributor from month 13 | 56.5 / 95.0 / 99.3% | Mid and observed pace; 401 doors; 94k / 132k cans; accounting P 33 / 68% |

From the full search (`results.json`), the highest COGS that still meets success:
- **$1.20** at the owner's terms.
- **$1.40** with retailer margin 30% and trade 10%. That retailer margin is below the 35–45% research range, so it is not recommended.

With the velocity test removed, a $3.99 shelf price allows COGS up to $1.40 (research demand) or $1.50 (mid and observed pace) at the owner's terms.

## How to get to $1.30: cost path from the batch-2 actuals

| Line | Batch 2 actual | Fix the obvious waste | Target | How | Evidence |
|---|---|---|---|---|---|
| Co-packer (tolling, lids, trays, pasteurization, testing) | $0.637 | $0.601 | $0.55 | Enforce the contract's **≤7% process loss**: batch 2 lost 12.3%, 28,057 of 32,000 cans. Then rebid tolling or move up a tier. | Delta Bev Exh. A note C; tier 3 $0.42 vs $0.47; Atlas $0.44, Good Liquid $0.38 (research G13–14) |
| Printed cans | $0.427 | $0.354 | $0.33 | Order planned cans + 3%, not +17% (37,444 bought). Quote larger lots. | Canworks $0.32; CanSource $0.33 |
| Blueberry concentrate | $0.260 | $0.245 | $0.15 | Bid other suppliers, or cut the inclusion rate. Kalon flagged it as expensive. | $73/gal, 100–110 gal/batch |
| Extracts, yerba mate, flavor, other | ~$0.58 (est.) | $0.55 | $0.25 | Bulk extract at forecast volume; organic caffeine in place of yerba mate (Kalon's suggestion) | Lion's mane 8:1 at $0.02–0.30/can (research G16) |
| **Landed COGS** | **~$1.91** | **~$1.75** | **~$1.28** | | |

Inbound freight is not in these numbers because it is unknown; it must fit inside the $1.30.
The extract line is the biggest uncertainty, because its current cost is unknown. **Get the real invoices first.**

## KPIs to track monthly
1. Velocity at each door (target ≥ 1.5 u/s/w; cut doors below it at the 90-day review).
2. Cans sold per month (Gate A ≥ 3,000).
3. Stock left (the batch-4 PO is due about 1 month before stock runs out).
4. Landed COGS quote.
5. Cumulative cash.
6. Amazon units at $4.50.

## Risks and simplifications
- **Demand calibration.** The 2.8× is a guess: the observed ~4,200 cans/month may include sell-in, samples, or the winery. The research scenario (1×) fails the cash test. Knowing where the batch-2 cans sold would settle this.
- **Delivery capacity.** 245 doors served by the founder at $0.15–0.50/can is not tested; the model has no capacity cap.
- **Uniform demand scaling.** `demand_scale` scales stores and Amazon together.
- **Stock timing.** Batch 3 is assumed on hand in month 1, at batch-2 yield.
- **Cash excludes leftover stock.** Cash at month 18 does not count stock on hand at its value, so a late batch reads conservatively.
- **Fixed costs.** Overhead stays $1,500/month. There is no founder pay, no launch budget, and no demos.
