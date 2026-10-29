# Release Plan — v1

Milestones are vertical slices; each ends with something runnable and tested. Effort is relative.

## M0 — Foundations ✅ (2026-10-22)
- Cargo workspace + `apps/desktop` Tauri 2 shell; CI (fmt, clippy, test, cargo-deny, JS lint) on macOS/Windows/Linux.
- `eightball-model`: types, YAML round-trip, JSON Schema export, validation, hashing.
- Spikes (time-boxed, output = notes in `specs/archive/spikes/`): IronCalc vs own parser (ADR-0004); time-indexed `periods:` axis design; YAML crate choice.
- `oracles/` harness generating SciPy fixtures.
- **Exit:** `8ball validate model.8ball.yaml` works; schema published.

## M1 — Simulation engine + CLI ✅ (2026-10-22; Packaging Pump template pending source values)
- Formula parser → IR → vectorized evaluator; DAG, cycle detection.
- Philox RNG; MC/LHS/Sobol; 22 Crystal Ball distributions + truncation + Metalog; fitting (MLE, AD/KS/χ², AIC/BIC).
- Correlation: Iman-Conover, Gaussian/t/Clayton copulas, PSD repair.
- Streaming accumulators, certainty, percentiles, process capability, precision control.
- Sensitivity: rank correlation, contribution to variance, Sobol (Saltelli).
- Receipts; Parquet results; `8ball run` / `8ball replay`.
- **Exit:** Futura Apartments & Vision Research run via CLI; determinism + oracle tests green; perf targets measured.

## M2 — Desktop UI (simulation) ✅ (2026-10-22)
- Grid (Glide) ↔ code (CodeMirror) split view synced through Yjs doc.
- Distribution gallery (live preview, search, fit-from-data); define assumption/output/decision from grid.
- Run controls with streaming charts: forecast histogram with certainty grabbers, stats, percentiles, sensitivity, tornado/spider, overlay/trend/scatter; linked brushing.
- Version history, branches, result diffs; model linter v1; command palette; dark/light.
- HTML report export.
- **Exit:** analyst can build Futura Apartments from scratch in the grid in < 10 min.

## M3 — Forecasting + data
- DuckDB embedding; importers (CSV/TSV/XLSX/ODS/JSON/Parquet/Arrow/SQLite/DuckDB); data view with types/labels; profile panel.
- Screening, seasonality (ACF/Ljung-Box), events.
- Methods: SMA, DMA, SES, DES, seasonal additive/multiplicative, Holt-Winters add/mult, damped; auto/custom ARIMA/SARIMA; MLR standard/stepwise with lags.
- Validation: holdout, simple/weighted lead, rolling origin; RMSE/MAD/MAPE/Theil's U/DW/CRPS/MASE; prediction intervals.
- Multi-series batch; forecast → simulation assumption.
- **Exit:** Predictor guide examples (Toledo Gas, Shampoo Sales) reproduced; statsmodels oracle tests green.
- **Status (2026-10-23):** done except the tutorial reproduction — the example data exists only as workbook screenshots, so `toledo-gas` and `tropical-shampoo` templates use synthetic stand-ins. statsmodels oracles (Holt-Winters, SARIMAX, OLS) are green. DuckDB/Arrow IPC deferred (ADR-0009).

## M4 — Optimization
- Decisions, objectives, constraints, chance constraints; CMA-ES, NSGA-II, Bayesian opt; common random numbers; adaptive trials.
- Solution log, apply-best, Pareto frontier chart.
- **Exit:** Packaging Pump (DFSS) tutorial optimization reproduced.
- **Status (2026-10-23):** done except the Packaging Pump reproduction (its formulas exist only in workbook screenshots). Correctness is tested on the newsvendor problem against its analytic optimum.

## M5 — AI, agents, connectors
- `eightball-mcp` server and `eightball` Python package (PyO3/maturin, Arrow results); interface-parity test.
- LLM layer (Ollama default; cloud opt-in, keychain); assistant panel: NL model builder, explain results, AI review/lint, expert elicitation (Metalog).
- Scenario discovery (PRIM), value of information, bootstrap tool.
- Local TSFM via ONNX: pinned/checksummed Chronos-Bolt Tiny, downloaded on demand and holdout-ensembled with classical methods. TimesFM/Granite deferred to v1.1 by ADR-0010.
- Connectors: FRED, World Bank, SEC EDGAR, Alpha Vantage/Polygon/Tiingo (BYO key).
- **Exit:** an agent builds, runs, and reports a model end-to-end via MCP only.
- **Status (2026-10-28):** complete. MCP/Python/assistant/connectors/PRIM/VOI/bootstrap, OS-keychain credentials, and local Chronos-Bolt with numerical oracle are implemented. Real Ollama qwen2.5:3b build-repair/explain/review smoke passed.

## M6 — Hardening & v1.0 release
- Four Crystal Ball tutorial templates + Process Quality; docs site; signed installers; offline test pass; performance pass; accessibility pass.
- **Exit:** v1.0.0 tagged.

## Post-v1

Prior art reviewed 2026-10-28: databricks-industry-solutions/many-model-forecasting (Databricks-only license), hsh819/stats-modeling (no license), mikeblythe/supply-chain-ops (MIT), heka-ai/claude-code-workshop (no license). **Ideas only — no code, data, or text is copied from the unlicensed or restricted repos.** Textbook formulas (EOQ, safety stock, ABC) are implemented from standard references.

### v1.1 — forecast trust and supply-chain basics
- **Calibrated intervals (ADR-0011):** per-horizon split-conformal intervals from rolling-origin residuals; report empirical coverage of 80%/95% intervals in CLI, desktop, MCP, Python, and reports.
- **Intermittent demand (ADR-0012):** ADI/CV² classification (smooth, erratic, intermittent, lumpy); Croston, SBA, TSB; method recommendation per class.
- **Data quality gate:** minimum history, missing periods, negatives, regressor gaps, and too-short series flagged before fitting, with per-series reasons. Extends the data profile; no new architecture.
- **Inventory templates:** EOQ, reorder point/safety stock with simulated service level, (s,Q) policy optimization, newsvendor, ABC/XYZ classification from a data file.
- **Pricing templates** (from Wittman & Belobaba 2017; van de Geer, den Boer et al. 2018 — ideas only, papers are not redistributed):
  - customized segment pricing: willingness-to-pay distribution per segment, price per segment as a decision, demand = arrivals × P(WTP ≥ price); single-segment analytic oracle;
  - two-fare seat protection (Littlewood's rule, the EMSR-b base case): protection level as a decision, analytic oracle;
  - competitive pricing over time: rival follows the lowest price, demand redrawn per period, undercut margin tuned by the optimizer and judged across many simulated markets.
  No engine change; sequential learning policies (bandits, online demand re-estimation) are out of scope.
- **TSFMs:** TimesFM/Granite TTM per ADR-0010, subject to the license gate in ADR-0014.
- Carried over: decision table, 2D simulation, PDF report polish.
- **Exit:** a shipped intermittent-demand template beats SES on MASE in an oracle test; interval coverage on held-out data is within ±5 points of nominal on the oracle suite.

### v2 — many series and hierarchies
- **Panel forecasting (ADR-0013):** long-format `id, time, value` input; per-series best-model selection; parallel rolling backtests with `backtest_length`/`stride`; WAPE, sMAPE, and per-horizon error tables; summary of which methods win where.
  - **Status (2026-10-28, branch `v2`):** core done. `8ball forecast DATA --id COL` reads long-format data, forecasts each series in parallel with its own best method, and reports a pooled WAPE (also a new ranking measure everywhere). 1,000 × 60 monthly series, all methods, holdout 12: 137 s, 166 MB on a 10-core laptop. MCP/Python access is also implemented via `forecast_data(file=..., id=...)` / `forecast(file, id=...)`. Expanding-window `backtest_length`/`stride` refits, per-horizon errors, training-only holdout preparation and finite-ranking guards are implemented on `v2`; rolling windows reject events/regressors/TSFMs explicitly. The benchmark above predates those correctness fixes and is not evidence for multi-window runtime. Still to do: desktop panel/backtest access, sMAPE, hierarchy/reconciliation and a new performance pass. The earlier undefined-validation ranking fix is separately backported to `master` (`b634b38`); all other new work remains on `v2`.
- **Metrics/TSDB connector (implemented on `v2`):** Prometheus-compatible `/api/v1/query_range`, usable with VictoriaMetrics, Prometheus and compatible Thanos/Mimir deployments. CLI/MCP/Python export canonical label IDs and fractional Unix-second timestamps to long CSV; bounds, TLS/auth, gzip/partial-result and proxy-safety tests use scripted HTTP, not live-server certification. Regular numeric time grids forecast end-to-end; absent periods are rejected until resampled. No database is embedded or started.
- **Hierarchical reconciliation (ADR-0013):** bottom-up, top-down (forecast proportions), middle-out, MinT (shrinkage, WLS structural/variance); membership table input; coherent paths usable as simulation assumptions.
- **Covariate-aware TSFMs (ADR-0014):** known-future covariates (price, promotions, events) for models that support them, admitted only through the per-model license gate.
- **Learned ensembles (ADR-0015):** non-negative weights fit on out-of-fold backtest predictions; kept only when they beat the best single method on holdout.
- **Guided agent workflow:** MCP prompts and a Claude Code skill pack for prepare → profile → forecast → evaluate → reconcile → simulate, built only on existing MCP tools.
- Carried over: LAN P2P collaboration (y-webrtc), R package, Excel add-in, SPSS-style inferential stats, encryption.
- **Exit:** 1,000 monthly series forecast, backtested, and reconciled with classical methods in under 5 minutes on an 8-core laptop (target to confirm); reconciliation matches a reference implementation on an oracle fixture.

### Explicitly out of scope
Spark/distributed clusters, MLflow/Unity Catalog integration, and GPU-trained global deep-learning models (neuralforecast, Transformer/PatchTST training). They conflict with local-first, lightweight operation.
