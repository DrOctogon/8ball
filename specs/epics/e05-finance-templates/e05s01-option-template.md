# Story e05s01: European call option priced by simulation

**type:** feat · **risk:** P2 (2 BCP, template + test) · **context:** domain

**Context:** An analyst can see a process assumption price a European call and agree with Black–Scholes, which demonstrates and regression-tests e02 GBM paths.

## Requirements

#### ADDED: Template
templates/european-option.8ball.yaml: 12 monthly GBM steps under the risk-neutral drift, discounted call payoff, P(in the money). The simulated price must match the closed-form Black–Scholes price (10.4506 for S=K=100, r=5%, σ=20%, T=1) within 3 Monte Carlo standard errors. It is listed in the template picker, CLI `templates`, MCP `get_template` and Python `Model.from_template`.

## Steps

See `e05s01-tasks.yaml`.

## Verification Script

1. `8ball run templates/option-template.8ball.yaml` and read the headline numbers.
2. Compare with the reference answer stated at the top of the template file.

## Acceptance

- The reference check above passes in the test suite.
- `8ball validate --strict` passes for the template.

## Out of scope

- American options, Greeks, more assets, transaction costs.

## Risks

- Monte Carlo tolerance too tight → flaky test; tolerances are set from the standard error at the template's trial count with a fixed seed.
