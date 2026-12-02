# Story e05s03: Mean-CVaR allocation

**type:** feat · **risk:** P2 (2 BCP, template + test) · **context:** domain

**Context:** An analyst can choose how much to put in a risky asset subject to a tail-risk floor, which demonstrates e03 CVaR optimization.

## Requirements

#### ADDED: Template
templates/cvar-allocation.8ball.yaml: a risky asset N(10%, 10%) and a bond N(5%, 2%); maximize mean return subject to CVaR 95% ≥ −5%. The optimizer must find the analytic optimum w ≈ 0.635 within 0.03 with the floor binding. It is listed in the template picker, CLI `templates`, MCP `get_template` and Python `Model.from_template`.

## Steps

See `e05s03-tasks.yaml`.

## Verification Script

1. `8ball run templates/cvar-allocation.8ball.yaml` and read the headline numbers.
2. Compare with the reference answer stated at the top of the template file.

## Acceptance

- The reference check above passes in the test suite.
- `8ball validate --strict` passes for the template.

## Out of scope

- American options, Greeks, more assets, transaction costs.

## Risks

- Monte Carlo tolerance too tight → flaky test; tolerances are set from the standard error at the template's trial count with a fixed seed.
