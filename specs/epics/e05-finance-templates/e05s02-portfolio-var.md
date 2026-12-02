# Story e05s02: Multi-asset portfolio VaR and CVaR

**type:** feat · **risk:** P2 (2 BCP, template + test) · **context:** domain

**Context:** An analyst can measure the 10-day tail risk of a three-asset portfolio with correlated GBM prices, which demonstrates e01 risk measures on e02 correlated paths.

## Requirements

#### ADDED: Template
templates/portfolio-var.8ball.yaml: three correlated GBM assets over 10 trading days, portfolio P&L with risk 99%, max drawdown on the value path. VaR and CVaR must lie within 5% of the delta-normal (parametric) values computed from the same weights, volatilities and correlations; small daily volatilities keep the lognormal close to normal. It is listed in the template picker, CLI `templates`, MCP `get_template` and Python `Model.from_template`.

## Steps

See `e05s02-tasks.yaml`.

## Verification Script

1. `8ball run templates/portfolio-var.8ball.yaml` and read the headline numbers.
2. Compare with the reference answer stated at the top of the template file.

## Acceptance

- The reference check above passes in the test suite.
- `8ball validate --strict` passes for the template.

## Out of scope

- American options, Greeks, more assets, transaction costs.

## Risks

- Monte Carlo tolerance too tight → flaky test; tolerances are set from the standard error at the template's trial count with a fixed seed.
