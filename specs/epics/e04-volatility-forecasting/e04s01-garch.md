# Story e04s01: GARCH(1,1) volatility forecasting

**type:** feat · **risk:** P0 (8 BCP, new estimator) · **context:** domain

**Context:** Risk models need forward volatility, and returns cluster: calm and turbulent stretches. The forecaster has no volatility model. GARCH(1,1) is the standard one.

## Requirements

#### ADDED: Forecast method `garch`
Constant mean with GARCH(1,1) variance and normal innovations: yₜ = μ + εₜ, εₜ = σₜzₜ, σₜ² = ω + α·εₜ₋₁² + β·σₜ₋₁². Parameters by maximum likelihood with ω > 0, α, β ≥ 0, α + β < 1. The initial variance is the backcast used by the `arch` package (exponentially weighted mean of the first 75 squared demeaned values, weight 0.94). It is used only when requested (`--methods garch`, MCP/Python `methods`, model `methods: [garch]`); automatic selection is unchanged, because the point forecast is only the mean. Needs at least 30 observations.

#### ADDED: Volatility in results
A `garch` forecast reports `volatility`, the analytic conditional standard deviation per lead: σ²ₜ₊ₖ = σ̄² + (α + β)ᵏ⁻¹(σ²ₜ₊₁ − σ̄²) with long-run variance σ̄² = ω/(1 − α − β), and a note with the fitted ω, α, β, next-period and long-run volatility. Intervals and simulated paths follow the GARCH recursion, so they widen or narrow with current volatility.

#### ADDED: Interfaces
CLI `8ball forecast --methods garch` (volatility column, note, CSV `volatility` column), MCP `forecast_data` (`volatility` per period), Python `forecast(..., methods=["garch"])`, desktop method list.

## Decisions

- Constant mean only (no ARMA mean), normal innovations only. Volatility is reported in the units of the data (returns in percent → volatility in percent).
- Not in automatic selection.

## Zoom-out

- `eightball-forecast::methods` — purpose: fit/run/paths per method. Callers: `forecast()`, holdout, backtests, panels, hierarchy, sim's `from_forecast`. Contract: `run(spec, y, h)` returns fitted and h forecasts; `paths` returns simulated futures; `Spec` serializes into results.
- `Forecast` struct — public result; new optional field skipped when absent.

## Steps

See `e04s01-tasks.yaml`.

## Verification Script

1. `uv run oracles/gen_garch.py` writes `oracles/fixtures/garch.json` and `templates/data/garch-returns.csv`.
2. `8ball forecast templates/data/garch-returns.csv --methods garch --horizon 10` — prints GARCH(1,1) parameters, a volatility column rising or falling toward the long-run level, and intervals that match ±1.96·volatility.

## Acceptance

- On the fixture series, μ, ω, α, β match `arch` within 1e-4 (absolute, percent-scaled data), the log-likelihood within 1e-4, and the 10-step variance forecast within 0.01%.
- Simulated path standard deviation per lead matches the analytic volatility within 3%.
- Non-garch forecasts unchanged; project gates pass.

## Out of scope

- GARCH variants (EGARCH, GJR, t innovations), ARMA mean, multivariate GARCH, garch in automatic selection, hierarchies with volatility clustering (they use the generic residual bootstrap).

## Risks

- Flat likelihood near α + β = 1 → parameters can differ from `arch` while the likelihood agrees; the test checks the likelihood first and tolerances are documented.
