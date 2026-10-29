# ADR-0012 — Intermittent demand classification and methods

- **Status:** proposed (v1.1)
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
