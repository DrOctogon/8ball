# Story e03s01: CVaR as an optimizer statistic

**type:** feat · **risk:** P1 (3 BCP) · **context:** domain

**Context:** Analysts want to choose decisions (allocations, order sizes, capacity) by tail risk, not only by mean or standard deviation. The optimizer already accepts any output statistic in `optimize.objectives` and `optimize.requirements`, and two objectives already give a Pareto front. Adding one statistic, `cvar`, therefore delivers a CVaR objective, a CVaR constraint and a mean-CVaR efficient frontier.

## Requirements

#### ADDED: `stat: cvar` in objectives, requirements and the decision table
`{ output: X, stat: cvar }` is the Conditional VaR of output `X`, computed exactly as in simulation results (story e01s01), using the confidence and tail that `X` declares in `outputs.X.risk`.

#### ADDED: `cvar` needs `risk` on the output
If output `X` does not declare `risk`, validation reports `E011` ("cvar needs `risk` on output 'X'"). This mirrors capability statistics, which need `spec`.

#### ADDED: Direction is the user's choice
With `tail: lower` (profit-like) a larger CVaR is better: `maximize` it, or require `op: ge`. With `tail: upper` (cost-like) a smaller CVaR is better: `minimize` it, or require `op: le`. The optimizer does not guess.

## Decisions

- Confidence and tail come from `outputs.*.risk`, not from new fields on the statistic: one source of truth, and the optimized number equals the reported one. Follows the existing `cpk` → `spec` pattern.
- No separate `var` statistic: VaR is the existing `percentile` (and `var` would read as variance).

## Zoom-out

- `eightball-model::StatKind` — purpose: names a statistic of an output. Callers: validation (`check_stat`), `eightball-opt::eval::stat`, CLI/desktop labels (via serde name), MCP `decision_table` enum list, JSON Schema. Contract: snake_case serde names; committed schema matches generated.
- `eightball-opt::eval::stat` — purpose: compute a statistic from trial values. Callers: the candidate evaluator and `tools::decision_table`. Contract: NaN when there are no finite values.

No new dependencies.

## Steps

See `e03s01-tasks.yaml`.

## Verification Script

1. Save a model with two assets and a weight decision, `outputs.ret.risk: {}`, and `optimize.objectives: [{ maximize: { output: ret, stat: cvar } }]`.
2. `8ball optimize model.8ball.yaml` — the header shows `max cvar(ret)` and the best weight is the minimum-risk mix.
3. Add a second objective `maximize mean` — the command prints a Pareto front trading mean against CVaR.
4. Remove `risk: {}` — `8ball validate` reports `E011`.

## Acceptance

- Objective: for two independent normal assets with equal means and standard deviations 10 and 20, maximizing CVaR finds the weight 0.8 (analytic minimum-variance mix) within 0.03 at 5,000 Latin-hypercube trials per candidate.
- Requirement: maximizing the mean subject to `cvar >= floor` returns a feasible plan whose CVaR sits at the floor, not the unconstrained optimum.
- Frontier: objectives `maximize mean` and `maximize cvar` return a Pareto front that excludes weights below the maximum-CVaR mix.
- `E011` when the output lacks `risk`. Project gates pass.

## Out of scope

- Mean-CVaR allocation template (e05s03). Linear-programming (Rockafellar-Uryasev) CVaR solver; the existing derivative-free optimizers are used. Desktop form controls for choosing the statistic (objectives are edited as model text today).

## Risks

- CVaR from few trials per candidate is noisy and can mislead the search; common random numbers already make candidates comparable, and the docs advise more trials per candidate for tail statistics.
