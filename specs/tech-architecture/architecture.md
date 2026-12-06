# Architecture

This describes the implemented source on `v2`, including the current reconciliation work. It is not a claim that v2 or the v1 testing candidate has been published. Future features are identified separately in the [release plan](../release-plan.md).

## Interfaces and shared code

```text
Desktop React UI → Tauri commands/events ──┐
CLI commands ─────────────────────────────┤
MCP stdio → eightball_mcp::call ───────────┼→ Rust domain libraries
Desktop Panel view → engine_call (allow-list) ┘
Python → PyO3 → eightball_mcp::call ───────┘
               + native trial-values access
```

There is no `eightball-api` facade crate. Tauri and CLI handlers call the libraries directly; the desktop Panel view uses `engine_call`, which forwards only an allow-list of read-only analysis tools (`forecast_data`, `reconcile_forecasts`, `classify_items`, `decision_table`, `two_dimensional_simulation`) to the shared MCP implementations. The MCP server also serves guided workflow prompts (`prompts/list`, `prompts/get`). Python reuses the MCP tool implementations in-process; it does not launch an MCP subprocess. The browser test bridge calls the same desktop command functions, but is a feature-gated Cargo example and is not bundled in production.

## Workspace

| Crate | Implemented responsibility |
|---|---|
| `eightball-model` | Types, YAML/JSON, generated schema, validation, model hashing |
| `eightball-formula` | IronCalc parser front end, own DAG and block-column evaluator |
| `eightball-stats` | Distributions, Philox RNG, LHS/Sobol sampling, fitting and summaries |
| `eightball-sim` | Monte Carlo/timeline execution, correlations, sensitivity, capability, PRIM, bootstrap and receipts |
| `eightball-forecast` | Screening, smoothing, ARIMA/SARIMA, regression/events, intermittent demand, validation, calibrated intervals, learned ensembles, data-quality checks, ABC/XYZ, panels, rolling backtests and hierarchical reconciliation |
| `eightball-opt` | Grid, CMA-ES, NSGA-II, Bayesian search, constraints, VOI, decision tables and 2D simulation |
| `eightball-data` | CSV/TSV/text, Excel/ODS, JSON, Parquet and read-only SQLite import; profiles and time-axis extraction |
| `eightball-connectors` | Explicit HTTP data requests, including Prometheus-compatible range queries |
| `eightball-store` | File-backed model snapshots, branches, run summaries, receipts and diffs |
| `eightball-report` | Self-contained HTML reports |
| `eightball-ai` | Local-first LLM providers, validated authoring/repair, explanations, review and elicitation |
| `eightball-tsfm` | Local Chronos-Bolt Tiny ONNX inference and pinned/checksummed model cache |
| `eightball-secrets` | OS credential-store access with environment-variable precedence |
| `eightball-templates` | Shared embedded examples and supporting datasets |
| `eightball-cli` | `8ball` executable |
| `eightball-mcp` | Stdio JSON-RPC and tool dispatch |
| `eightball-py` | PyO3 bindings for the `eightball` Python package |

The desktop app is under `apps/desktop`. Oracle fixtures/scripts are under `oracles/`; models and the JSON reconciliation example are under `templates/`.

## Model and frontend state

YAML/JSON models are the source of truth ([format](model-format.md), ADR-0003). The desktop uses React state, an HTML model sheet and CodeMirror. The sheet and editor update the same model text. History retains raw text snapshots, including comments; model formatting/reserialization may not preserve comments.

The shipped frontend uses React, TypeScript, Vite, CodeMirror and ECharts, with project CSS and a custom command palette. It does not currently use Glide Data Grid, Yjs, Tailwind, Radix or cmdk. LAN collaboration remains proposed (ADR-0006).

## Simulation pipeline

1. Parse and validate the model; compile formula dependencies and detect cycles.
2. Construct assumptions and compile formulas into the block-column evaluator.
3. Run trial blocks with rayon. Philox streams are derived from seed/name/trial identity; MC, LHS and Sobol draws feed Iman-Conover or Gaussian/t copulas and the evaluator.
4. Merge results in trial order, expose progress and check precision stopping targets.
5. Calculate finite-value summaries, certainty, percentiles, sensitivity and capability; emit a reproducibility receipt.

The runner retains trial values in memory for analysis/export; it is not a bounded-memory t-digest pipeline. The Clayton copula is exchangeable (one common coefficient) and sampled by Marshall–Olkin. Timeline behavior and current per-period restrictions are documented in the model-format reference.

## Forecasting and validation

The single-series engine supports classical smoothing, ARIMA/SARIMA, regression, events and opt-in Chronos-Bolt. Forecast paths can feed model `from_forecast` assumptions.

Validation modes are not interchangeable:

| Mode | Behavior |
|---|---|
| In-sample | Rank using fitted one-step errors |
| Holdout | Fit preprocessing, seasonality, parameters and regression/event preparation on a raw prefix; score original observed tail values |
| Simple/weighted lead | In-sample lead diagnostics; not expanding-window refits |
| Legacy `RollingOrigin` / CLI `rolling:N` | Fit parameters once, update one-step states over the tail; retains legacy preprocessing limitations |
| `RollingWindows` | Refit on each raw prefix over a tail span using a horizon and stride; expose fold metadata, predictions and per-lead metrics |

Expanding-window validation scores finite observed targets only. Its first origin defines candidate eligibility, and unavailable methods cannot win. It currently rejects regressors, events, regression, Chronos and ensembles. Failed ARIMA fits are excluded rather than mislabeled as naive fallbacks. No finite validation score means no selected winner.

Error measures include RMSE, MAD, MAPE, MASE, Gaussian CRPS and WAPE. WAPE pools absolute-error/actual totals; it is undefined for an all-zero denominator. Fold MASE uses training-only scales. Weighted-lead ranking averages remain distinct from the accumulated totals used for panel WAPE.

### Panels

`eightball_data::panel` extracts long-format series in first-seen ID order, sorts date/numeric axes and checks duplicates and supported regular grids. It does not resample missing periods. Exact large integer IDs are preserved as text by integer-aware readers. Numeric time extrapolation uses the observed cadence with floating-point tolerance.

`forecast_panel` runs independent per-series fitting/selection in parallel and preserves input order. Fitting errors are isolated; structural input errors fail extraction. Results summarize chosen-method counts and pooled WAPE. The CLI clears shared seasonal hints so a series cannot inherit the first series' frequency.

Panels do not establish a joint cross-series predictive distribution. Their marginal paths must not automatically be treated as statistically aligned joint scenarios.

### Bottom-up reconciliation

`reconcile::bottom_up` accepts a JSON membership edge list and exactly one forecast per leaf. It validates a closed tree/forest, aligned labels and dimensions, finite values and bounded output before summing. Traversal is iterative, so deep valid hierarchies do not require recursive calls.

Parent points are sums of child points. Optional scenario row k must already describe the same joint scenario for every leaf. Parent paths sum those rows, and aggregate interval endpoints come from empirical quantiles of the summed paths—not sums of marginal bounds. Point-only inputs get no invented aggregate intervals.

Output is capped at 16 million numeric values, including point forecasts, paths and bounds.

Other methods (`reconcile::reconcile`, selected by `method`) take a base forecast for every node. `top_down` and `middle_out` split anchor forecasts by forecast proportions. `ols`, `wls_struct`, `wls_var` and `mint_shrink` compute leaves = (SᵀW⁻¹S)⁻¹SᵀW⁻¹ŷ with a dependency-free Cholesky solver; S is used sparsely for diagonal W, and MinT shrinkage follows `hts::shrink.estim`. Every method then sums leaves upward, so all levels are coherent; scenario rows pass through the same map. Projection methods are capped at 500 leaves / 2,000 nodes (MinT shrink 1,000). A numpy reference fixture checks every method. Grouped structures pass `aggregates` (leaf sets) instead of edges and reuse the same projection and summation code.

`hierarchy::forecast` is the end-to-end workflow: aggregate histories from leaves, forecast every node through `forecast_panel`, block-bootstrap one-step residuals at shared dates through each node's model (`methods::paths_with`, `arima::paths_with`), then reconcile. `eightball-sim` calls it for model forecasts with a `hierarchy` block. See the [forecast guide](../../docs/guide/forecast.md).

### Forecast trust and intermittent demand

- `quality::check` reports per-series findings before fitting; panels skip series with blocking findings.
- `intermittent` classifies demand (Syntetos–Boylan) and implements Croston/SBA/TSB with zero-keeping paths; `classify::abc_xyz` adds ABC/XYZ classes.
- `calibrate` turns rolling-window errors into split-conformal intervals and reports out-of-sample coverage of model and online-conformal intervals.
- `ensemble` fits per-lead simplex weights on earlier folds and keeps them only if they win on later folds.

### Decision table and 2D simulation

`eightball_opt::tools` re-runs the simulator with the same seed: across a grid of one or two decisions (decision table), or with uncertainty assumptions fixed as inputs per outer draw while the remaining assumptions vary (two-dimensional simulation).

## Optimization

Algorithms propose decision values; the simulator evaluates objective statistics, deterministic constraints and chance requirements. Common random numbers make candidates comparable. Adaptive trial counts refine leading solutions. Single-objective search returns a best solution; multi-objective search returns a Pareto front and solution log.

## Data, storage and network boundaries

- Data readers use `csv`, `calamine`, `parquet` and `rusqlite`; there is no embedded DuckDB or Arrow IPC reader (ADR-0009).
- SQLite is an input reader, not the model-history database. History uses content-addressed YAML objects, `log.jsonl`, branch refs and related files next to the model.
- CLI run export writes `receipt.json`, `results.json` and `trials.csv` to the chosen directory. Parquet import does not imply a Parquet result writer.
- Reports are local HTML; Python can optionally convert trial values to pandas. There is no implemented Arrow result transport.
- AI, connector and model-download HTTP clients use `ureq`. Requests are explicit; local inference works offline after weights are installed.
- Chronos model/export revisions, SHA-256 and cache details are pinned separately from Cargo dependency licensing.
- Prometheus-compatible imports validate endpoints, preserve label IDs/timestamps, bound compressed/decoded input and CSV amplification, and fail closed on partial results. Authenticated remote requests require HTTPS; literal-loopback HTTP bypasses proxies. See [SECURITY.md](../../SECURITY.md).

## Dependency choices

The manifests and lockfiles are authoritative. Important current choices are rayon, statrs, serde/serde-saphyr, schemars, calamine, parquet, rusqlite, ureq, ort, keyring and PyO3/maturin. Bottom-up reconciliation needs no matrix library; linear-algebra choices for future MinT are not yet an implementation commitment.

The project is MIT licensed. `deny.toml` defines the explicit dependency-license/source/advisory policy; model-weight licensing is a separate gate. Documented advisory waivers are not proof that every API in those dependencies is safe to expose to untrusted data.

## Verification and limits

- SciPy/statsmodels fixtures check distribution, smoothing, ARIMA and regression numerics.
- Determinism, invalid-input and statistical tests exercise simulation, fitting and replay.
- Backtest tests check origins, training-only preparation, observed-target scoring and pooled/per-horizon metrics.
- Reconciliation fixtures check exact multilevel totals, anticorrelated joint paths, validation errors, deep-tree output bounds and every method against a numpy reference.
- Calibration, intermittent-demand, learned-ensemble and quality-gate tests use hand-computed values and synthetic series with known coverage; inventory and pricing templates are checked against closed-form optima.
- `scripts/offline-check.sh` runs local engine operations with networking disabled; `scripts/bench.py` is the performance pass.
- Scripted HTTP tests exercise metrics encoding, credentials, proxy behavior, gzip limits and partial-result failures.
- MCP stdio tests and Python tool-enumeration tests check shared operation coverage; this is not a claim of complete desktop parity.
- Playwright DOM/accessibility checks cover the browser bridge, not native dialogs, installer behavior or a full screen-reader audit.

Latest implementation evidence is recorded in [state.yaml](../state.yaml). CI is configured for multiple OSes, but local macOS tests are not evidence of a successful remote Windows/Linux installer run. Exact proprietary tutorial parity still requires the missing source workbooks.
