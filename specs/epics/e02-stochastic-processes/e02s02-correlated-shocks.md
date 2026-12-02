# Story e02s02: Correlated per-period shocks

**type:** feat · **risk:** P1 (5 BCP) · **context:** domain

**Context:** Multi-asset and price-and-cost models need shocks that move together within a period (two stocks, fuel price and freight cost). Correlating `per_period` assumptions is rejected today.

## Requirements

#### MODIFIED: `correlations` may pair per-period assumptions and processes
**Before:** any pair involving a `per_period` assumption failed with "correlating per_period assumption '…' is not supported yet".
**After:** pairs where both members are per-period (a `per_period` assumption or a `process`) are applied to their shocks within every period, independently across periods, with the model's correlation `method`. For a process the correlated shock is its diffusion shock z (not the jumps).

#### ADDED: Mixed pairs are rejected clearly
A pair of a per-period and a one-draw assumption is an error: "'a' is per-period and 'b' is drawn once per trial; only assumptions of the same kind can be correlated".

## Decisions

- Cross-sectional correlation only (within a period); no serial correlation, which belongs in a process (`mean_reverting`) or `PREV`.
- Each period gets its own correlation seed, so Iman–Conover rank pairings do not repeat across periods.

## Zoom-out

- `eightball-sim::correlate::Correlator` — purpose: induce rank correlation among a block's uniforms. Contract: unchanged; used twice (one-draw group, per-period group).
- `runner::evaluate` — per-period uniforms are generated in the period loop (same streams as before) so they can be correlated; uncorrelated models stay bit-identical.

## Steps

See `e02s02-tasks.yaml`.

## Verification Script

1. Two GBM processes `a`, `b`, `correlations: { pairs: [[a, b, 0.8]] }`, formulas `ra: LN(a / PREV(a, 100))`, `rb: LN(b / PREV(b, 100))`, outputs `ra`, `rb`.
2. `8ball run --json` — the run succeeds; final-period returns have rank correlation ≈ 0.8.
3. Pair `a` with a one-draw assumption — run fails with the mixed-pair message.

## Acceptance

- Gaussian copula and Iman–Conover give per-period return rank correlation within 0.03 of the target; returns in different periods stay uncorrelated (|r| < 0.03).
- Correlated `per_period` (non-process) assumptions work the same way.
- Mixed pairs fail with the message above; validation already rejects unknown names.
- Bit-identical baseline from e02s01 still holds. Project gates pass.

## Out of scope

- Serial correlation of shocks, correlation of jump components, time-varying correlation.

## Risks

- Iman–Conover needs a block of at least `MIN_IC_BLOCK` trials per period; tiny trial counts skip correlation exactly as one-draw correlation does today.
