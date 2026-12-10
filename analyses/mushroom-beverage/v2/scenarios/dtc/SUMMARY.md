# Does paid DTC pay back now that COGS is $0.90 after the first run?

## Answer

**No.** Every paid-DTC cell loses money. A customer's lifetime contribution averages only **0.23–0.52× what it cost to acquire**, depending on price. Every dollar of ads lowers the chance of profit by month 18.

- **No ad spend keeps P(break-even at m18) ≥ 70%.** Even $0 gives only 37%, and every higher spend gives less. So no spend maximizes volume within the bar.
- **Best DTC price is $5.00,** the top of the allowed range. A higher price cuts conversions (CAC rises with price), but each can earns more, so LTV/CAC still improves.
- **Ads buy volume at a steep loss.** At $5.00, $2k/month adds 7k DTC cans and moves mean profit from −$2.6k to −$21.8k. $20k/month adds 70k cans and moves it to −$194k.
- **Paid DTC adds profit only when CAC is at most $22.3** (at $5.00; lower prices need a lower CAC). The research range is $25–80, mode $45. To lift P(BE) to 70% with $5k/month at $5.00, CAC must be at most **$18.0**.

COGS was already $0.90 after the first run in the v2 plan, so this confirms v2's finding. Cutting COGS to $0.90 is not enough: shipping ($14/pack), packaging and a $45 CAC (read at $3/can) are what sink DTC.

## Sweep (Amazon $5.00, SRP $3.49, launch budget $0; 5,000 trials, seed 1)

Each cell is `8ball run plan.8ball.yaml --seed 1 --json --decision amazon_price_per_can=5.0 --decision dtc_price_per_can=<p> --decision dtc_acquisition_per_month=<s>` (run by `sweep.py`). Values are means unless marked. LTV/CAC is the lifetime value of one paid customer at $0.90 COGS over its CAC; it does not depend on spend.

| DTC price | Ads / month | LTV/CAC (P10–P90) | DTC cans | Total cans | P(BE m18) | Profit m18 (mean) |
|---|---|---|---|---|---|---|
| any | $0 | – | 0 | 51.2k | 36.6% | −$2.6k |
| $3.00 | $2k | 0.23 (0.17–0.32) | 15.7k | 67.0k | 2.9% | −$31.1k |
| $3.00 | $5k | | 39.3k | 90.6k | 0.0% | −$73.8k |
| $3.00 | $10k | | 78.6k | 129.9k | 0.0% | −$144.9k |
| $3.00 | $20k | | 157.3k | 208.5k | 0.0% | −$287.2k |
| $3.50 | $2k | 0.36 (0.25–0.50) | 12.3k | 63.5k | 4.9% | −$26.8k |
| $3.50 | $5k | | 30.6k | 81.9k | 0.1% | −$63.0k |
| $3.50 | $10k | | 61.3k | 112.5k | 0.0% | −$123.5k |
| $3.50 | $20k | | 122.5k | 173.8k | 0.0% | −$244.3k |
| $4.00 | $2k | 0.44 (0.30–0.61) | 9.9k | 61.1k | 6.8% | −$24.3k |
| $4.00 | $5k | | 24.7k | 76.0k | 0.6% | −$56.7k |
| $4.00 | $10k | | 49.5k | 100.7k | 0.1% | −$110.8k |
| $4.00 | $20k | | 98.9k | 150.2k | 0.0% | −$219.1k |
| **$5.00** | $2k | **0.52 (0.33–0.74)** | 7.0k | 58.2k | 10.0% | −$21.8k |
| $5.00 | $5k | | 17.4k | 68.6k | 2.1% | −$50.5k |
| $5.00 | $10k | | 34.8k | 86.0k | 0.9% | −$98.3k |
| $5.00 | $20k | | 69.6k | 120.8k | 0.6% | −$194.1k |

- **P(velocity ≥ 1.5)** is 77.6% in every cell, because DTC does not touch retail.
- **At $5.00, each ad dollar returns about $0.47 of profit by month 18.** $36k of ads ($2k × 18) lowers mean profit by $19.1k (derived from the table).
- **Floors:** DTC contribution per can at $0.90 / $1.30 COGS is:
  - $3.00: $0.49 / **$0.09**. This fails the strict $1.30 floor, whose floor price is $3.167.
  - $3.50: $0.97 / $0.57.
  - $4.00: $1.46 / $1.06.
  - $5.00: $2.43 / $2.03.

## CAC break points (CAC pinned at the $3/can reference; copies in `work/cac/`; bisection to $0.05)

| DTC price | Paid DTC adds m18 profit ($5k/mo ads beat $0) at CAC ≤ | LTV/CAC there | P(BE) there | Total cans |
|---|---|---|---|---|
| $3.00 | **$9.9** | 1.12 | 46.0% | 239.5k |
| $3.50 | **$15.6** | 1.11 | 42.6% | 144.6k |
| $4.00 | **$19.0** | 1.11 | 42.2% | 113.4k |
| $5.00 | **$22.3** | 1.11 | 43.7% | 88.4k |

- **Pay-back needs LTV/CAC of about 1.1, not 1.0.** Lifetime value counts repeat orders beyond month 18 that the m18 profit does not.
- **CAC that meets the owner's 70% bar:** with $5k/month at $5.00, **CAC ≤ $18.0** gives P(BE) 70.2%, 97.4k cans, mean profit +$19.1k and LTV/CAC 1.37. Command: `8ball run work/cac/cac-17.9639.8ball.yaml --seed 1 --json --decision amazon_price_per_can=5.0 --decision dtc_price_per_can=5.0 --decision dtc_acquisition_per_month=5000`.
- **Even the highest of these CACs ($22.3) is below the bottom of the $25–80 research range.**

## Acceptance checks (`8ball run plan.8ball.yaml --seed 1 --json`, all match)

- wholesale_price 2.2685; self_dist_net 1.7829; self-distributed contribution 0.1829 / 0.5829.
- distributor_price 1.7014; distributor_net 1.3121; distributor contribution 0.0121 / 0.4121.
- DTC floor price 3.1668 / 2.7549; Amazon floor price 3.4701 / 2.8731.
- P(velocity ≥ 1.5) 77.58% (analytic 77.14%; sampling error, as in v2).

## Assumptions and limits

- **The model is `../../plan.8ball.yaml`, copied here unchanged.** It already encodes all owner facts:
  - 10k MOQ runs and FIFO $1.30/$0.90 COGS, with cash paid at production;
  - no expiry write-off;
  - SRP $3.49 fixed and staged retail;
  - paid-only DTC: new customers = spend / CAC, CAC 25/45/80 rising with price^−elasticity, repeat cohort via PREV;
  - launch budget $0.
- **Amazon is held at $5.00,** the v2 closest plan's price, so the cells differ only in DTC.
- **Ad spend is flat across months 1–18.** Front-loading or stopping ads early is not tested.
- **The CAC break points pin CAC but keep elasticity uncertain.** The payback point is tested at $5k/month only; the gain is close to linear in spend.
- **Unconfirmed inputs carry over from v2:** overhead ($1,500/month), Amazon demand and DTC shipping are not confirmed by the owner.

## Files and commands

- `plan.8ball.yaml`: a copy of the v2 plan.
- `sweep.py`: the 20-cell sweep plus the CAC bisections. Writes `work/sweep.json` and `work/cac/*.8ball.yaml`.
- `scenario.json`: the scenario rows.

```
8ball validate plan.8ball.yaml                       # ok (W103 on constant outputs only)
8ball run plan.8ball.yaml --seed 1 --json > work/run-plan-default.json   # acceptance checks
python3 sweep.py   # 20 x 8ball run plan.8ball.yaml --seed 1 --json --decision amazon_price_per_can=5.0 \
                   #      --decision dtc_price_per_can={3,3.5,4,5} --decision dtc_acquisition_per_month={0,2000,5000,10000,20000}
                   # + 8ball run work/cac/cac-<c>.8ball.yaml ... (spend 5000 vs 0) per bisection step
```
