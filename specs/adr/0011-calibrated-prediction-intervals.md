# ADR-0011 — Calibrated prediction intervals with coverage reporting

- **Status:** accepted; implemented on `v2` (2026-11-02)
- **Date:** 2026-10-28

## Context

v1 intervals come from model theory or bootstrap simulation. We never check how often they contain the actual values, so a user cannot tell whether "80%" means 80%.

## Decision (proposed)

- Use the rolling-origin backtest residuals 8ball already computes to build split-conformal intervals for each horizon step.
- Report the coverage that 80%/95% intervals actually achieved in the backtest next to every interval, in the CLI, desktop, MCP, Python, and reports.
- Keep model-based/bootstrap intervals as the default when there are too few backtest windows. Name the method that was used.
- Forecast-backed assumptions sample from the calibrated residual distribution when it is selected.

## Open questions

- Minimum number of windows per horizon before conformal intervals are offered (suggested: 10).
- Whether to use an adaptive/weighted conformal method for non-stationary series.

## Consequences

Intervals become checkable claims. Backtesting cost grows with the number of windows; reuse the existing validation runs instead of refitting.

## Implementation (2026-11-02)

- Applies to `RollingWindows` validation. The chosen method's fold forecasts give signed errors per lead. Conformal half-widths use the ⌈(n+1)·level⌉-th smallest absolute error, so a level needs enough errors (19 for 95%). Conformal intervals replace model intervals only when every lead has at least 10 errors and a finite quantile; otherwise `calibration.note` says why.
- Coverage is out of sample. Model intervals are simulated from each fold's own training prefix (100 paths). Online conformal intervals for a fold use only errors whose targets were observed before that fold's origin (at least 5). Coverage is reported for 80% and 95% per series and pooled for panels.
- Conformal paths add whole-fold error vectors (keeping cross-lead dependence) to the point forecast; leads a fold did not observe draw independently. Non-negative histories clamp bounds and paths at 0.
- Answers to the open questions: the minimum is 10 per lead. Adaptive/weighted conformal is not implemented: on series whose early folds have much shorter training history, conformal intervals can over-cover, and the coverage report shows it.
- The HTML simulation report does not yet include forecast coverage; CLI, desktop, MCP and Python do.
