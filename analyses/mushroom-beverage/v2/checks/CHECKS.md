# v2 robustness checks: horizon, payment terms, Amazon price

All runs are `8ball run` on copies of `../plan-closest.8ball.yaml` (seed 1, 5,000 trials, fixed decisions: no DTC ads, $0 launch budget, overhead $1,500/month). Reproduce with `python3 checks.py`; raw numbers are in `results.json`. The script asserts that the base case reproduces the audited 36.62% and that payment timing changes cash but not profit.

## Answer

The "close but not yet" verdict holds only while Amazon sells at $5.00 a can. At a market-level Amazon price the plan is far from break-even.

## 1. Later break-even date (Amazon $5.00, overhead $1,500)

| Judged at month | Chance of profit | Mean profit | Mean cans |
|---|---|---|---|
| 18 | 36.6% | −$2.6k | 51k |
| 21 | 46.5% | +$0.9k | 64k |
| 24 | 53.9% | +$4.5k | 77k |
| 27 | 58.5% | +$8.0k | 90k |
| 30 | 62.1% | +$11.6k | 103k |
| 36 | 66.6% | +$18.6k | 129k |

More time helps, but the plan does not reach 70% by month 36. It first reaches 70% at month 42 (70.1%; 72.2% at month 48). A third of trials are still unprofitable at month 36.

At month 24 with lower overhead: $875 gives 82.9%, $1,000 gives 77.5%, $1,250 gives 65.8%, $2,000 gives 31.8%.

## 2. Payment terms and stock (month 18)

| Case | Chance of profit | Peak cash, P50 | Peak cash, P90 |
|---|---|---|---|
| Paid at once (plan) | 36.6% | $22.2k | $30.8k |
| Stores and distributor pay in 30 days | 36.6% | $26.8k | $37.5k |
| Pay in 60 days | 36.6% | $30.8k | $45.1k |
| Hold 2 months of stock (stand-in for a 6–8 week lead time) | 35.3% | $25.7k | $35.5k |
| 60 days and 2 months of stock | 35.3% | $34.5k | $51.7k |

Late payment does not change profit. At the median it raises the cash needed by 21% (30 days), 38% (60 days) and 55% (60 days plus two months of stock). Holding two months of stock also lowers the chance of profit slightly (35.3%), because of storage cost. In a bad case (P90) plan for about $52k of working capital, against $31k when paid at once.

Limits: Amazon is treated as paying in the same month. A co-packer deposit before production is not modeled beyond the 2-month stock case.

## 3. Amazon price (month 18)

| Amazon price per can | Chance of profit | Mean profit | Amazon cans | Amazon contribution per can at $0.90 / $1.30 |
|---|---|---|---|---|
| $2.50 | 0.0% | −$26.6k | 42k | $0.00 / −$0.40 (fails the floor) |
| $2.90 | 1.6% | −$17.6k | 33k | $0.27 / −$0.13 |
| $3.00 | 2.9% | −$16.0k | 31k | $0.34 / −$0.07 |
| $3.50 | 15.9% | −$10.0k | 25k | $0.67 / $0.27 |
| $4.00 | 26.5% | −$6.3k | 20k | $1.01 / $0.61 |
| $4.50 | 32.9% | −$4.1k | 17k | $1.34 / $0.94 |
| $5.00 (plan) | 36.6% | −$2.6k | 14k | $1.68 / $1.28 |

Competitors sell at $1.89–2.50 a can on Amazon. Near that level, Amazon barely covers its fees, and the plan loses $16–27k.

At month 24 the same pattern holds: $3.00 gives 16.8%, $3.50 gives 33.8%, $4.00 gives 44.7%, $5.00 gives 53.9%.

Limit: Amazon demand at each price comes from one elasticity curve around an unconfirmed base of 50 / 150 / 500 packs a month at $2.25.
