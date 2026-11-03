# ADR-0015 — Ensemble weights learned from out-of-fold backtests

- **Status:** accepted; implemented on `v2` (2026-11-02)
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

## Implementation (2026-11-02)

- Attempted when validation is `RollingWindows`, there are at least 6 folds and 2 methods valid at every origin, and the method list is the default or includes `learned_ensemble`.
- The last third of folds is the test set. Fit folds are earlier folds whose targets were all observed before the first test origin (at least 3). Weights per lead come from simplex-constrained least squares (projected gradient); a lead with fewer than 2 rows gets equal weights.
- The ensemble is kept only if its test-fold score beats both the best single member and equal weights on those folds. If kept, it is ranked first with its test-fold metrics (other methods keep all-fold scores; a note says so). `learned_ensemble` in results reports members, weights, fold counts, scores and the keep/drop reason either way.
- Learned-ensemble intervals stay model-based (weighted member paths); conformal intervals are not used because the weights were fit on the same folds.
