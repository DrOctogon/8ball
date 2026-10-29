# ADR-0015 — Ensemble weights learned from out-of-fold backtests

- **Status:** proposed (v2)
- **Date:** 2026-10-28

## Context

v1 offers an equal-weight Chronos/classical ensemble. Equal weights are robust but leave accuracy unused when one method is consistently better at some horizons.

## Decision (proposed)

- Use the predictions that rolling-origin backtests already produce on data each method did not see during fitting.
- Fit weights per horizon step with non-negative least squares, constrained to sum to 1. Do not use a general meta-learner, to keep it explainable and small.
- Score the ensemble on a later holdout that was not used to fit the weights. Keep it only if it beats both the best single method and the equal-weight ensemble. Otherwise report why it was dropped.
- Show the weights in results and reports.

## Consequences

Accuracy can improve where it is supported by the data, without black-box stacking. It needs enough backtest windows; with too few, keep equal weights.
