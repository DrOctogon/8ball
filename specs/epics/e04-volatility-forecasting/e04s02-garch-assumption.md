# Story e04s02: A GARCH forecast backs an assumption

**type:** feat · **risk:** P1 (3 BCP) · **context:** domain

**Context:** The point of a volatility forecast in 8ball is to feed a risk model: next month's return distribution should reflect today's volatility, not a long-run average.

## Requirements

#### ADDED: `garch` in model forecasts
`forecasts.<name>.methods: [garch]` is accepted, and an assumption with `from_forecast` draws from the GARCH paths (any `aggregate`: sum, mean, last, period).

## Steps

See `e04s02-tasks.yaml`.

## Verification Script

1. Model with `data: { r: { source: data/garch-returns.csv, value: ret } }`, `forecasts: { vol: { series: r, horizon: 10, methods: [garch] } }`, `assumptions: { ten_day: { from_forecast: { forecast: vol, aggregate: sum } } }`, output `ten_day` with `risk: {}`.
2. `8ball run` — the note names GARCH(1,1); the standard deviation of `ten_day` ≈ √(Σ σ²ₖ) from the forecast's volatility.

## Acceptance

- Standard deviation of the summed assumption within 3% of √(Σ σ²ₖ); mean within 4 standard errors of 10μ, where the error comes from the 5,000 forecast paths the assumption resamples (not the trial count).
- Validation accepts `methods: [garch]`; schema regenerated; project gates pass.

## Out of scope

- A dedicated volatility-forecast template beyond the test model.

## Risks

- None beyond e04s01.
