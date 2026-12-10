# DTC cohort scenario: can repeat buyers carry the launch?

**Answer: no.** When DTC demand has to be bought at a $25–80 CAC and kept through 20–40% repeat and 0.6–0.8 monthly retention, a DTC customer is worth less than the cost of acquiring them. Mean lifetime value / CAC is **0.23 at $3.00/can** and peaks at **0.76 at the $5.00/can price cap with a 10% subscription** (COGS $1.50). Only 15% of trials clear 1.0. At COGS $1.20 the peak is 0.87 (27% of trials above 1.0). Each extra dollar of DTC acquisition adds cans but lowers the chance of breaking even, so DTC **cannot carry a loss-leader retail channel**. With retail at $3.59 (P(velocity ≥ 1.5) = 74%) and DTC and Amazon at $5.00, P(break-even by month 18) is **5% with zero DTC spend and 0.2–1.6% with $5–20k/month** at COGS $1.50. At COGS $1.20 the same comparison gives **51% versus 1.9–10.5%**. The main optimization (distributor retail) is **infeasible in all 8 cases**: COGS $1.50 or $1.20, retail floor on or off, $0 or $100k of non-DTC marketing. The best velocity-passing point found reaches 51% break-even (COGS $1.20, no retail floor, no DTC spend) against the 70% target. This is worse than the earlier lumped model, which assumed 100–1,000 DTC orders/month without charging their CAC.

## Evidence (all seed 1; script `run.sh`, outputs in `runs/`)

| Command | Key result |
|---|---|
| `8ball validate dtc-cohort.8ball.yaml` (and every variant in `runs/*.validate.txt`) | ok. The only warnings are 4× W103, expected because per-can contributions are deterministic. |
| `8ball run dtc-cohort.8ball.yaml --seed 1` (defaults: $3.49 / $3.00 / $2.50, $5k/month acquisition, no subscription) | LTV/CAC mean 0.23. DTC 18-month profit −$71k on $90k of spend. DTC 40k cans. Total cans 144k. P(break-even) 0%. |
| `decision-table --vars dtc_price_per_can,subscription_discount --output dtc_ltv_to_cac` (11 points; `runs/ltv_c*.txt`) | COGS $1.50: $3.00 gives 0.23 (no sub) / 0.22 (sub); $5.00 gives 0.53 / **0.76**. P(LTV/CAC > 1) at $5.00 + sub = 15.2%. COGS $1.20: $5.00 + sub gives **0.87**, P(> 1) = 27.3%. |
| Carry test `decision-table --vars dtc_acquisition_per_month,subscription_discount` (retail $3.59, DTC $5.00, Amazon $5.00; `runs/carry.txt`) | P(break-even), COGS $1.50: 5.0% at $0/month; 0.2–1.6% at $5–20k/month. COGS $1.20: 50.7% at $0; 1.9–10.5% at $5–20k/month. Mean cans rise from 73k ($0) to 167k ($20k/month + sub). P(velocity ≥ 1.5) = 74%. |
| `optimize <variant> --seed 1 --max-candidates 600` × 8 (`runs/summary.txt`) | All 8 report "no feasible solution". With the retail floor at COGS $1.50, no candidate passes the floors, because the floor needs SRP ≥ $5.27, above the $4.99 cap. With the floor at COGS $1.20, the floor needs SRP ≥ $4.42, and the best simulated point has P(velocity) 24%. Best velocity-passing P(break-even) without the floor is **4.2%** at $1.50 and **51.4%** at $1.20, both with $0 DTC spend (1,000 trials per candidate). |

Hand check of DTC at $5.00, COGS $1.50: first order 5 × 0.971 − 11.30/12 − 1.50 = $2.41/can, or $28.96 per pack. The repeat order with 10% off is $1.95/can, or $23.38 per pack. At likely values (repeat share 0.30, subscriber retention 0.875), LTV = 28.96 + 0.30/0.125 × 23.38 = $85. Effective CAC = $50 × (5/3)^1.5 = $108. LTV/CAC = 0.79, close to the model mean of 0.76.

## Model changes (`dtc-cohort.8ball.yaml`)

- **New customers per month** = acquisition spend ÷ (CAC × (price / $3.00)^−elasticity). Price elasticity now acts on conversion per ad dollar.
- **First order** is one 12-pack.
- **Repeaters**: a share `repeat_share` of last month's new buyers comes back. After that they reorder monthly with retention r. Implemented as `PREV(repeat, 0) × r + PREV(new, 0) × repeat_share`.
- **Subscription option** (decision 0 or 10% off repeat orders): repeaters retain at subscription rates. The $0.25 floor also applies to the discounted repeat order.
- **Budget split**: DTC acquisition is a monthly decision ($0–20k), and the old $250k lump no longer pays for it. The remaining non-DTC brand/retail marketing lump is tested at $0 and $100k. Retail and Amazon are unchanged from the base model.

## Assumptions and sources

| Assumption | Value | Source |
|---|---|---|
| CAC at $3.00/can | triangular $25 / $50 / $80 | research.md finding 8 (flowsk, Eightx, Avenor) |
| Repeat share (90-day repeat) | 0.20 / 0.30 / 0.40 | Eightx (research.md finding 8) |
| Monthly retention, no subscription | 0.60 / 0.70 / 0.80 | task brief |
| Monthly retention, subscribers | 0.85 / 0.875 / 0.90 | Eightx beverage subscription churn of 10–15%/month |
| Subscription discount | 10% off repeat orders | common practice, **not sourced** |
| Everything else (fees, waterfall, velocity, doors, Amazon) | as base model | RESULTS.md |

## Limits

- LTV is lifetime and undiscounted, so it is generous. Profit is counted only through month 18, so late-acquired customers are cut off. Acquisition spend is flat across all 18 months.
- When the subscription is on, every repeater subscribes, and the subscription does not change the repeat share. Both choices are optimistic.
- There is no organic (unpaid) DTC demand. The old model had 100–1,000 free orders/month, which is what made its $0-budget case feasible.
- At $0 acquisition spend DTC sells nothing, so the DTC price in those rows affects only the LTV/CAC figure.
- Optimizer P values use 1,000 trials per candidate. The carry-test tables use 5,000. The $100k-other rows can only be worse than the $0 rows, because they add a fixed cost.
- The $5.00 DTC cap is already far above competitors ($2.50–3.33). LTV/CAC keeps rising above it in the model, but real conversion at those prices is untested.
