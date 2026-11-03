# ADR-0012 — Intermittent demand classification and methods

- **Status:** accepted; implemented on `v2` (2026-11-02)
- **Date:** 2026-10-28

## Context

Spare parts and slow-moving SKUs have many zero periods. Smoothing and ARIMA methods produce biased forecasts and unrealistic intervals for such series. Predictor has no specific method for this case.

## Decision (proposed)

- Classify each series with the Syntetos–Boylan scheme: average demand interval (ADI) and squared coefficient of variation of non-zero demand (CV²). The cutoffs are 1.32 and 0.49, giving four classes: smooth, erratic, intermittent, lumpy.
- Add Croston, SBA (Syntetos–Boylan approximation), and TSB as forecast methods. Rank them with the same holdout/rolling-origin rules and MASE as the other methods.
- For intermittent and lumpy series, include these methods by default and say why. Simulation paths keep zero periods, not a smoothed mean.
- Show the class in the data profile.

## Open questions

- Oracle source: an R `tsintermittent` or statsforecast fixture generated offline. Only the outputs are stored, no code.

## Consequences

A common supply-chain use case gets credible forecasts. The inventory templates (EOQ, safety stock, (s,Q) policy) can use these paths directly.

## Implementation (2026-11-02)

- `classify` returns class, ADI (periods per non-zero demand), CV² (population variance of sizes / mean²), zero share and recommended methods (intermittent: SBA, Croston; lumpy: SBA, TSB). Negative or non-finite values, or fewer than two demands, give no class.
- Croston/SBA/TSB start at the first demand (size = first demand, interval = its position, TSB probability = 1/interval). α (and TSB β) minimise one-step squared error. The intermittent methods join the default candidates when the cleaned (holdout: training-prefix) series is intermittent or lumpy; they are skipped for negative data.
- Paths draw occurrence (1/p, or d for TSB) and a historical non-zero size rescaled to the current smoothed size. SBA scales the output by (1 − α/2) while the state sees the unbiased draw.
- Oracle: hand-computed recursions, not an R/statsforecast fixture (initialization conventions differ between packages). Exit check: on the shipped `templates/data/spare-parts.csv` (lumpy, 96 months), the best intermittent method beats SES on rolling-window MASE (0.679 vs 0.691, 36 origins, horizon 3). The margin is modest; this is evidence for this series, not a general claim.
- The desktop data profile does not show the class yet; panels and single-series results do, and so does `classify_items`.
