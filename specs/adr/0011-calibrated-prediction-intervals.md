# ADR-0011 — Calibrated prediction intervals with coverage reporting

- **Status:** proposed (v1.1)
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
