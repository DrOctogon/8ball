# Story e01s01: VaR and CVaR on any output

**type:** feat · **risk:** P0 (5 BCP, model-format change) · **context:** domain

**Context:** Analysts need tail-risk numbers next to certainty and percentiles. An output that declares `risk:` gets Value at Risk and Conditional VaR (expected shortfall) in every interface. Outputs without `risk:` behave and serialize exactly as before.

## Requirements

#### ADDED: An output can declare a risk measure
`outputs.<name>.risk: { confidence: 0.95, tail: lower }`. `confidence` defaults to 0.95 and must lie strictly between 0 and 1 (error `E004` otherwise). `tail` is `lower` (default; low values are bad: profit, NPV) or `upper` (high values are bad: cost, loss).

#### ADDED: Results report VaR and CVaR in the output's own units
- Lower tail: VaR is the `(1 − confidence)` quantile; CVaR is the mean of the worst `floor((1 − confidence)(n − 1)) + 1` trials (empyrical's rule).
- Upper tail: VaR is the `confidence` quantile; CVaR is the mean of the same number of highest trials.
- Quantiles use the existing linear-interpolation `percentile` (Excel `PERCENTILE.INC`, NumPy default). NaN trials are excluded, as for other statistics.
- The result field `risk: { confidence, tail, var, cvar }` is present only when the output declares `risk:`.

#### ADDED: Every interface shows it
CLI text and `--json`, HTML report, MCP `run_model`, Python (`OutputStats.var`, `.cvar`), desktop Results view.

## Decisions (user-approved 2026-12-01)

1. Computed only when declared. 2. Lower tail by default, `tail: upper` opt-in. 3. Reported in output units as the tail quantile, not as a positive loss. 4. Existing `percentile()`; CVaR is the tail mean.

## Zoom-out

- `eightball-stats::summary` — purpose: descriptive statistics of a sample. Callers: `eightball-sim` runner, bootstrap, tornado, lint. Contract: inputs are ascending and NaN-free.
- `eightball-model::Output` — purpose: output declaration. Callers: validation, runner, report, schema export, desktop. Contract: `deny_unknown_fields`; committed schema must match generated; optional fields are skipped when absent.
- `eightball-sim::OutputResult` — purpose: per-output result. Callers: CLI, report, MCP (and Python through MCP JSON), desktop. Contract: serialized shape is the public result API; new optional fields must be skipped when absent.

No new dependencies.

## Steps

See `e01s01-tasks.yaml`.

## Verification Script

1. Save a model whose output has `risk: { confidence: 0.95 }` (e.g. copy `templates/futura-apartments.8ball.yaml` and add it under `outputs.profit`).
2. `8ball run model.8ball.yaml` — the profit block shows a `VaR 95%` line with VaR and CVaR; VaR equals the reported P5 and CVaR is lower than VaR.
3. `8ball run model.8ball.yaml --json` — `outputs[0].risk` has `confidence`, `tail`, `var`, `cvar`.
4. `8ball run templates/futura-apartments.8ball.yaml --json` — no `risk` key.
5. Set `confidence: 1.5` — `8ball validate` reports `E004`.
6. Open the model in the desktop app and run — VaR and CVaR appear under the statistics.

## Acceptance

- VaR/CVaR match the empyrical-reloaded fixture (`oracles/fixtures/risk.json`) to 1e-12.
- Models without `risk:` produce byte-identical result JSON structure (no `risk` key).
- fmt, clippy `-D warnings`, workspace tests, template validation and schema-staleness test pass.

## Out of scope

- CVaR in the optimizer (e03). Grid/form authoring of `risk:` in the desktop model sheet (YAML editing covers it). Parametric (normal) VaR. Live VaR recomputation while dragging certainty grabbers.

## Risks

- CVaR uses a trial-count rule, not "values ≤ VaR", so ties at the VaR value do not change the tail size. The oracle generator must pass exact cutoffs (`0.1`, not `1 - 0.9`).
- Small samples: CVaR with very few tail points is noisy; nothing is hidden, the trial count is already reported.
