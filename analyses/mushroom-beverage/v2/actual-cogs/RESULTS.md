# Actual COGS from past batches → v2 model re-run

Source: Google Drive folder "Manfacturing Batches" (shared link), read via the public folder view.
Every figure in the ledger below comes from a document there. The per-can maths is in `actual_cogs.py`,
which asserts the ledger, reproduces the audited v2 result (36.62%) before changing anything,
and writes `results.json` and `plan-actual.8ball.yaml`. Settings match earlier runs: `8ball run`, seed 1, 5,000 trials.

The product in these batches is the same drink: Solis (2025, 2026 Q2), renamed Sunstone Elixir (2026 Q3).
It is "Sparkling Blueberry Lemon" in 12oz sleek cans, co-packed by Delta Bev / ILLA Canna / Blaze Life
(one billing group at 9035 Canoga Ave). The cans come from Canworks and the blueberry juice concentrate from NW Naturals.

## Ledger

| Batch | Item | Amount | Document |
|---|---|---|---|
| 2 (2026 Q2), fully invoiced | Co-packer: tolling $0.47 + batching + pasteurization + test | $15,489.07 | Delta Bev final invoice (07/07/26), Exh. D |
| | Co-packer materials: lids, trays, pallets | $2,392.01 | same, Exh. C (deposit $16,973.16 + balance $907.92 = total ✓) |
| | Printed cans, 37,444 × $0.32 | $11,982.08 | Canworks CW_INV15027 |
| | Blueberry concentrate, 100 gal × $73 | $7,300.00 | PO SOLIS060826 (FOB WA, freight extra) |
| | **Finished cans** | **28,057** of 32,000 planned (87.7% yield) | Delta Bev final invoice, Exh. B |
| 3 (2026 Q3, Elixir) | Co-packer quote, 32,000 cans | $20,203.55 (75% deposit paid) | Delta Bev SR261027-12, Blaze inv. 2291 |
| | Printed cans, 34,408 × $0.32 | $11,010.56 (paid 11/20/26) | Canworks CW_INV17192 |
| | Blueberry concentrate, 110 gal × $73 | $8,030.00 | PO 112026Elixir |
| 1 (2025 Q2) | Printed cans, 26,312 × $0.31 | $8,156.72 | Canworks CW_INV10216 |
| | Blueberry concentrate, 100 gal × $73.70 | $7,370.00 | NW Naturals SORD-25-00924 |
| | "Current COGS per can of ingredients approx $.74" | estimate | Kalon Baird email, 7/8/2025 |

Not in the folder: invoices for the mushroom extracts (lion's mane, cordyceps), yerba mate, flavor and other ingredients;
freight; the batch-1 final co-packer invoice; and batch 3's final count.
Canworks charged $852 (batch 2) and $729 (batch 3) for pallets and dunnage. That is a refundable deposit, so it is excluded.

## Per finished can (batch 2)

| Component | $/can |
|---|---|
| Co-packer, all services and materials | 0.637 |
| Printed cans: all 37,444 bought ÷ 28,057 filled. $0.32 if the 9,387 unfilled cans are still usable | 0.427 |
| Blueberry concentrate | 0.260 |
| **Documented total** | **1.32** |
| Other ingredients, estimated. Kalon's $0.74/can read as all ingredients incl. juice → $16,380 per 3,000-gal batch | 0.58 |
| **Central estimate** | **1.91** |
| High: if the $0.74 excluded the juice | 2.17 |

A run is one 3,000-gallon batch, which yields about 28,000 cans. It costs about $37k in documented cash and about $54k at the central estimate.
The co-packer's minimum is Tier 1 = 24,000 units (2,250 gal). Batch 3 quotes 32,000. Moving to 64,000 units only lowers tolling from $0.47 to $0.42.

## What changes in the model

The v2 model assumed 10,000-can runs at $1.30 for the first run and $0.90 afterwards.
The invoices show runs about 2.8× larger, no first-run premium, and every run costing roughly what the first did.
The re-run changes only `run_size`, `first_run_cogs` and `later_run_cogs`. Demand, prices and the constraints are unchanged.

Decisions: Amazon $5.00 (the old closest point) or $3.50 (the v3 choice), DTC dormant, $1,500/mo overhead.

| Case | COGS/can | P(profit) m18 / m24 / m36 (Amazon $5) | Same, Amazon $3.50 | Profit P50 m18 | Peak cash P50 / P90 |
|---|---|---|---|---|---|
| Old owner facts (10k runs, $1.30 then $0.90) | — | 36.6 / 53.9 / 66.6% | 15.9 / 33.8 / 50.9% | −$4.7k | $22k / $31k |
| Documented only (extracts free; a floor, not realistic) | 1.32 | 3.5 / 4.4 / 5.6% | 0 / 0 / 0% | −$23.7k | $61k / $75k |
| Batch 3 if it hits 32,000 cans, plus other ingredients | 1.74 | 0 / 0 / 0% | 0 / 0 / 0% | −$44.3k | $95k / $123k |
| **Central** | **1.91** | **0 / 0 / 0%** | 0 / 0 / 0% | **−$51.9k** | **$99k / $136k** |
| High | 2.17 | 0 / 0 / 0% | 0 / 0 / 0% | −$64.1k | $115k / $166k |

Contribution per can at the central $1.91. The floor is +$0.25 in every channel.
- Self-distributed retail: −$0.43
- Distributor retail: −$0.60
- DTC: +$1.32
- Amazon at $5: +$0.67

At the fixed $3.49 shelf price, retail through a distributor nets the brand **$1.31/can**. Any landed COGS above $1.31 loses money on every retail can, and above about $1.06 it misses the $0.25 floor.

Landed COGS needed (28,000-can runs, Amazon $5), from the sweep:

| COGS | $0.90 | $1.00 | $1.10 | $1.20 | $1.30 | $1.40 | $1.60 | $1.80+ |
|---|---|---|---|---|---|---|---|---|
| P(profit) m18 | 42.0% | 27.5% | 15.7% | 8.5% | 4.3% | 2.0% | 0.4% | 0% |
| m24 | 56.5% | 39.9% | 23.5% | 11.5% | 5.3% | 2.4% | 0.4% | 0% |
| m36 | 66.9% | 53.6% | 33.5% | 16.1% | 6.7% | 2.8% | 0.4% | 0% |

Even at $0.90 every run, no horizon up to 36 months reaches the 70% bar on the current demand assumptions.

## Checks
- The ledger arithmetic is asserted: invoice totals, deposits = 75% of quote, cans × price.
- The unmodified plan reproduces the audited 36.62%.
- `plan-actual.8ball.yaml` reproduces the central m18 case exactly.
- Hand checks: distributor net $3.49×0.65×0.75×0.83 − $0.10 = $1.312, so contribution is −$0.012 at $1.32 (CLI −0.012). Amazon at $5: $5×0.67 − $9.30/12 − $1.32 = $1.250 (CLI 1.250).

## Owner answers (follow-up)
1. Extract, yerba mate and flavor costs: **unknown**. They stay estimated. The central case uses $0.58/can; "documented only" ($1.32) is the floor.
2. Unfilled batch-2 cans: **not usable**. All 37,444 cans are charged to the 28,057 filled ($0.43/can), as the central case already assumed.
3. Freight: **unknown**. It is excluded, so every COGS here is a lower bound. Outbound freight to stores ($0.10/can) is still in the model.
4. Batch-2 cans unsold: **about 7,000**. Batch 3 (Elixir) is paid or committed and adds about 28,057 more at batch-2 yield.

## Starting stock
The model now starts with cans on hand that are already paid for:
- The profit view still charges each can its COGS when sold (accounting).
- The cash view treats those cans as sunk, so they cost no new cash.

`cash_m18` = cumulative cash at the horizon. It excludes the value of stock left on hand, so it is conservative.

Amazon $5, DTC dormant.

| COGS | Stock at start | P(profit) m18 / m24 / m36 | P(cash ≥ 0) m18 / m24 / m36 | Cash P50 m18 | Peak new cash P50 / P90 (m18) | New runs P50 (m18) |
|---|---|---|---|---|---|---|
| $1.91 central | 0 | 0 / 0 / 0% | 0 / 0 / 0% | −$85.6k | $99k / $136k | 2 |
| $1.91 central | 7,000 | 0 / 0 / 0% | 0 / 0 / 0% | −$73.6k | $87k / $121k | 2 |
| **$1.91 central** | **7,000 + batch 3** | **0 / 0 / 0%** | **21.4 / 13.6 / 7.0%** | **−$21.4k** | **$35k / $69k** | **1** |
| $1.32 documented | 7,000 + batch 3 | 3.3 / 4.1 / 5.4% | 42.7 / 36.7 / 24.5% | −$3.2k | $15k / $29k | 1 |

How to read this:
- The stock on hand cannot fix profitability. Profit P50 barely moves (−$51.9k → −$52.6k), because each can still loses money in retail.
- The stock does cut the new cash needed, since about 35,000 cans are already paid for.
- The cash odds get worse the longer the horizon. Each new run at these costs loses money, so selling more means losing more.
- The useful decision is therefore: sell through what is on hand, and do not order batch 4 at these costs and prices.

## Still open
- **The model starts as a launch** (self-distribution in months 1–6, a distributor from month 7). The product has already sold about 21,000 batch-2 cans. Where those sold, and how fast, would replace the demand assumptions with real data.
- **Coffee SKU (v3):** it still uses the $1.30/$0.90 tiers. It has not been re-run on these actuals; there is no coffee batch data.
