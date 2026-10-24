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
- TSFMs via ONNX (Chronos-Bolt, TimesFM, Granite TTM), ensembling with classic methods.
- Connectors: FRED, World Bank, SEC EDGAR, Alpha Vantage/Polygon/Tiingo (BYO key).
- **Exit:** an agent builds, runs, and reports a model end-to-end via MCP only.

## M6 — Hardening & v1.0 release
- Four Crystal Ball tutorial templates + Process Quality; docs site; signed installers; offline test pass; performance pass; accessibility pass.
- **Exit:** v1.0.0 tagged.

## Post-v1
v1.x: decision table, 2D simulation, PDF report polish. v2: LAN P2P collaboration (y-webrtc), R package, Excel add-in, SPSS-style inferential stats, encryption.
