# Spike: time-indexed (multi-period) models

Date: 2026-10-22 · Status: design proposal (no code yet; schema change is additive)

Analysts build multi-period models such as DCFs, budgets and cohort models. Crystal Ball does this
with spreadsheet columns. 8ball needs a first-class axis so the vectorized engine stays fast and
formulas stay readable.

## Proposal
```yaml
timeline: { periods: 10, start: 2027, step: year }   # optional; absent = scalar model
assumptions:
  growth:
    dist: { type: normal, mean: 0.05, sd: 0.02 }
    per_period: true          # independent draw each period (default false = one draw broadcast)
formulas:
  revenue: PREV(revenue, 1000) * (1 + growth)   # PREV(x, initial) = previous period's value
  cash: revenue - costs
  npv: NPV(0.08, cash)        # aggregates reduce the period axis to a scalar
outputs:
  npv: {}
  cash: { per_period: true }  # trend chart / fan chart across periods
```

## Engine shape
Each node is either a scalar `[trials]` vector or a `[trials × periods]` matrix. Shapes are
inferred statically: scalars broadcast, aggregates such as NPV, IRR, SUM and AVERAGE reduce,
and `PREV` creates a recurrence that is evaluated period by period within a block.
Cycles through `PREV` are allowed; any other cycle is an error.

## Open items
- `INDEX(x, t)` / `x[t]` addressing; period labels in the grid (columns = periods).
- Per-period correlation (autocorrelation via AR(1) shorthand `ar1: 0.6`).
- Feeding forecast paths (`from_forecast`) directly as per-period assumptions.

Target: M1 implements scalar models first; the timeline lands in M1's second half (before M2's grid).
