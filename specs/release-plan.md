# Release plan — v1 candidate and unreleased v2

Milestones are vertical slices with runnable checks. `v1.0.0-rc.1` is tagged and published as a GitHub prerelease (2026-12-02, https://github.com/DrOctogon/8ball); v2 development continues on `v2`. This document separates implemented source from release gates and future proposals; use the [user guide](../docs/guide/README.md) for current API workflows.

## M0 — Foundations ✅ (2026-10-22)
- Cargo workspace + `apps/desktop` Tauri 2 shell; CI (fmt, clippy, test, cargo-deny, JS lint) on macOS/Windows/Linux.
- `eightball-model`: types, YAML round-trip, JSON Schema export, validation, hashing.
- Spikes (time-boxed, output = notes in `specs/archive/spikes/`): IronCalc vs own parser (ADR-0004); time-indexed `periods:` axis design; YAML crate choice.
- `oracles/` harness generating SciPy fixtures.
- **Exit:** `8ball validate model.8ball.yaml` works; schema published.

## M1 — Simulation engine + CLI ✅ (2026-10-22; Packaging Pump template pending source values)
- Formula parser → IR → vectorized evaluator; DAG, cycle detection.
- Philox RNG; MC/LHS/Sobol; 22 Crystal Ball distributions + truncation + Metalog; fitting (MLE, AD/KS/χ², AIC/BIC).
- Correlation: Iman-Conover, Gaussian/t/Clayton copulas, PSD repair. (Clayton added 2026-11-02 on `v2`; exchangeable only.)
- Streaming accumulators, certainty, percentiles, process capability, precision control.
- Sensitivity: rank correlation, contribution to variance, Sobol (Saltelli).
- Receipts and CSV/JSON run export; `8ball run` / `8ball replay`. Parquet result writing is not implemented.
- **Exit:** Futura Apartments & Vision Research run via CLI; determinism + oracle tests green; perf targets measured.

## M2 — Desktop UI (simulation) ✅ (2026-10-22)
- HTML model sheet ↔ CodeMirror split view, both editing model text through React state. Glide/Yjs are not installed; collaboration remains future work.
- Distribution gallery (live preview, search, fit-from-data); define assumption/output/decision from grid.
- Run controls with streaming charts: forecast histogram with certainty grabbers, stats, percentiles, sensitivity, tornado/spider, overlay/trend/scatter; linked brushing.
- Version history, branches, result diffs; model linter v1; command palette; dark/light.
- HTML report export.
- **Exit:** analyst can build Futura Apartments from scratch in the grid in < 10 min.

## M3 — Forecasting + data
- Rust readers for CSV/TSV/text, Excel/ODS, JSON, Parquet and read-only SQLite; data profile and row preview. DuckDB/Arrow IPC deferred (ADR-0009).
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
- `eightball-mcp` server and `eightball` Python package (PyO3/maturin, JSON-backed results and optional pandas conversion); MCP/Python interface-parity test. No Arrow result transport.
- LLM layer (Ollama default; cloud opt-in, keychain); assistant panel: NL model builder, explain results, AI review/lint, expert elicitation (Metalog).
- Scenario discovery (PRIM), value of information, bootstrap tool.
- Local TSFM via ONNX: pinned/checksummed Chronos-Bolt Tiny, downloaded on demand and holdout-ensembled with classical methods. TimesFM/Granite deferred to v1.1 by ADR-0010.
- Connectors: FRED, World Bank, SEC EDGAR, Alpha Vantage/Polygon/Tiingo (BYO key).
- **Exit:** an agent builds, runs, and reports a model end-to-end via MCP only.
- **Status (2026-10-28):** complete. MCP/Python/assistant/connectors/PRIM/VOI/bootstrap, OS-keychain credentials, and local Chronos-Bolt with numerical oracle are implemented. Real Ollama qwen2.5:3b build-repair/explain/review smoke passed.

## M6 — Hardening and testing-candidate release
- Qualified tutorial evidence, documentation, installer verification, offline/performance gates and accessibility checks. Exact workbook parity remains blocked where source material is missing.
- Signing/notarization depends on credentials; any unsigned testing artifact must be labeled explicitly.
- **Local evidence (2026-10-29):** v2 checks recorded 208 Rust executions (including subprocess checks; one optional model test ignored) and 11 Python tests, plus fmt/clippy/MSRV/template/dependency gates. An earlier v2 checkpoint passed 11 browser DOM tests; a historical macOS bundle was built and launched. These are not current cross-platform installer or full accessibility certifications.
- **Automated gates added (2026-11-02, `v2`):** `scripts/offline-check.sh` runs ten local operations with networking disabled and proves a fetch fails (CI job `offline`); `scripts/bench.py` is the repeatable performance pass (results in [state](state.yaml)).
- **Local test delivery (2026-10-29):** an ad-hoc-signed Apple Silicon DMG of the pre-publication `master` branch (now `main`) for user testing; not notarized, not published, and without any `v2` fixes.
- **Done (2026-12-02):** public repository and hosted CI on Linux, macOS and Windows; CI fixed for Rust 1.100 lints, Linux system libraries, RustSec advisories, a Windows ONNX Runtime build panic and the keychain-less Linux assistant; release workflow builds 18 unsigned artifacts; the macOS arm64 CLI and wheel were smoke-tested (Futura Apartments ≈ 90%).
- **Exit:** `v1.0.0-rc.1` tagged and published as a prerelease with unsigned installers. Signing and stable `v1.0.0` remain separate decisions.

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
- **TSFMs:** TimesFM/Granite TTM per ADR-0010, subject to the license gate in ADR-0014. **Deferred** (see below).
- Carried over: decision table, 2D simulation, PDF report polish.
- **Exit:** a shipped intermittent-demand template beats SES on MASE in an oracle test; interval coverage on held-out data is within ±5 points of nominal on the oracle suite.
- **Status (2026-11-02, branch `v2`): implemented except TSFMs.**
  - Calibrated intervals: split-conformal per lead from rolling-window errors (≥ 10 errors per lead and enough for the nominal level, else model intervals with the reason). Out-of-sample 80%/95% coverage of model and online-conformal intervals is reported per series and pooled per panel in CLI, desktop, MCP and Python. Model forecasts can use `validation: { kind: rolling_windows }`, and the HTML report shows their method and coverage (added 2026-12-02). On the white-noise oracle, conformal coverage is 79.9% / 94.4% (model intervals 83.5% / 98.7%).
  - Intermittent demand: classes, Croston/SBA/TSB with zero-keeping paths, automatic candidates for intermittent/lumpy series. Hand-computed recursions are the oracle (no R/statsforecast fixture; initialization conventions differ between packages). On the shipped `data/spare-parts.csv`, the best intermittent method beats SES on rolling MASE: 0.679 vs 0.691.
  - Data quality gate: per-series findings before fitting; panels skip series with blocking findings and say why.
  - Inventory: `reorder-point` (EOQ; safety stock ≈ z·σ oracle), `sq-policy`, `spare-parts`; newsvendor remains `inventory-order`; ABC/XYZ via `8ball classify`, MCP `classify_items`, Python `classify()`.
  - Pricing: `segment-pricing` (p* = (b + c)/2 oracle, found exactly), `seat-protection` (Littlewood, 63.8 seats), `competitive-pricing` (optimizer settles on matching the rival).
  - Decision table and 2D simulation (CLI `decision-table`, `sim2d`; MCP; Python). PDF: a print stylesheet for browser "Save as PDF" instead of a PDF writer.

### v2 — many series and hierarchies
- **Panel forecasting (ADR-0013):** long-format `id, time, value` input; per-series best-model selection; parallel rolling backtests with `backtest_length`/`stride`; WAPE, sMAPE, and per-horizon error tables; summary of which methods win where.
  - **Status (2026-11-02):** done, including desktop Panel view, sMAPE (also pooled), per-series quality findings and pooled interval coverage. Fresh performance (10 cores): 1,000 × 60 with a 12-period backtest (stride 3, 4 origins) plus bottom-up reconciliation took 266 s; 1,000 × 120 in-sample with all methods took 92 s (45 s after the 2026-11-02 Kalman optimisation), still missing the 30 s scope target because of exact ARIMA refits.
  - **Earlier status (2026-10-29):** core done. `8ball forecast DATA --id COL` reads long-format data, forecasts each series in parallel with its own best method, and reports a pooled WAPE (also a new ranking measure everywhere). 1,000 × 60 monthly series, all methods, holdout 12: 137 s, 166 MB on a 10-core laptop. MCP/Python access is also implemented via `forecast_data(file=..., id=...)` / `forecast(file, id=...)`. Expanding-window `backtest_length`/`stride` refits, per-horizon errors, training-only holdout preparation and finite-ranking guards are implemented on `v2`; rolling windows reject events/regressors/TSFMs explicitly. The benchmark above predates those correctness fixes and is not evidence for multi-window runtime. Still to do: desktop panel/backtest access, sMAPE, remaining reconciliation methods and a new performance pass. The earlier undefined-validation ranking fix is separately backported to `master` (now `main`); all other new work remains on `v2`.
- **Metrics/TSDB connector (implemented on `v2`):** Prometheus-compatible `/api/v1/query_range`, usable with VictoriaMetrics, Prometheus and compatible Thanos/Mimir deployments. CLI/MCP/Python export canonical label IDs and fractional Unix-second timestamps to long CSV; bounds, TLS/auth, gzip/partial-result and proxy-safety tests use scripted HTTP, not live-server certification. Regular numeric time grids forecast end-to-end; absent periods are rejected until resampled. No database is embedded or started.
- **Hierarchical reconciliation (ADR-0013):** bottom-up, top-down (forecast proportions), middle-out, MinT (shrinkage, WLS structural/variance); membership table input; coherent paths usable as simulation assumptions.
  - **Status (2026-11-02):** all listed methods implemented for strict trees/forests (`method`, `level`, per-node `residuals`); joint scenario rows pass through the same linear map. A numpy reference fixture (`oracles/gen_reconcile.py`, shrinkage as `hts::shrink.estim`) matches every method at every node to 1e-9. Projection methods are capped at 500 leaves / 2,000 nodes (MinT shrink 1,000 nodes). **Added 2026-11-02:** grouped structures via leaf-set `aggregates`; `forecast-hierarchy` builds every level from leaf data, simulates joint paths (block bootstrap of residuals at shared dates, as in Panagiotelis et al. 2023), and reconciles with MinT shrinkage by default; model forecasts can use one node (`hierarchy:`), so coherent paths back simulation assumptions. Non-negative reconciliation is not implemented.
  - **(Historical, superseded by the status above.) Bottom-up first slice implemented on `v2`:** strict tree/forest validation, JSON parent/child membership and complete leaf forecasts with common future labels; point sums and row-wise sums of caller-supplied joint paths, with empirical aggregate intervals. CLI `reconcile`, MCP `reconcile_forecasts`, Python `reconcile()`; exact-answer fixtures include anticorrelated paths (marginal quantiles must not be summed), invalid inputs and a 1,000-level hierarchy. No inferred dependence, automatic panel/path construction, model-assumption wiring, MinT or desktop controls yet.
- **Covariate-aware TSFMs (ADR-0014):** known-future covariates (price, promotions, events) for models that support them, admitted only through the per-model license gate. **Deferred** (see below).
- **Learned ensembles (ADR-0015):** non-negative weights fit on out-of-fold backtest predictions; kept only when they beat the best single method on holdout. **Implemented:** per-lead simplex least squares on earlier folds, judged on later folds against the best single method and equal weights; weights and the keep/drop reason are reported.
- **Guided agent workflow:** MCP prompts and a Claude Code skill pack for prepare → profile → forecast → evaluate → reconcile → simulate, built only on existing MCP tools. **Implemented:** prompts `forecast_pipeline`, `inventory_plan`, `decision_under_uncertainty`; `integrations/skills/8ball/SKILL.md`.
- Carried over: LAN P2P collaboration (y-webrtc), R package, Excel add-in, SPSS-style inferential stats, encryption. **Moved beyond v2** (see below).
- **Exit:** 1,000 monthly series forecast, backtested, and reconciled with classical methods in under 5 minutes on an 8-core laptop (target to confirm); reconciliation matches a reference implementation on an oracle fixture. **Status:** the reconciliation oracle passes; after the Kalman optimisation, 1,000 × 60 backtest + reconciliation takes 155 s on a loaded 10-core laptop (≈ 3.2 min scaled to 8 cores), meeting the target.

### Deferred beyond v2 (adjusted 2026-11-02)
- **More TSFMs** (TimesFM, Granite TTM, Chronos-2 covariates, and Kronos for OHLCV market data as a candidate): each needs the ADR-0014 license gate, a compact ONNX export and a numerical oracle before it can be listed. Chronos-Bolt Small (e09s01) and Chronos-2 Small with covariates (e09s02) passed; the others have not.
- **LAN collaboration, R package, Excel add-in, SPSS-style inferential statistics, file encryption:** each is a separate product surface; none blocks forecasting or simulation users.
- **Efficient-frontier sweeps and parallel CMA-ES islands:** post-v1 unless asked.

### Explicitly out of scope
Spark/distributed clusters, MLflow/Unity Catalog integration, and GPU-trained global deep-learning models (neuralforecast, Transformer/PatchTST training). They conflict with local-first, lightweight operation.

## Finance pack (proposed v2.x, after the v1.0.0-rc.1 tag)
Scope: [SCOPE_LATEST.yaml](product/SCOPE_LATEST.yaml). Epic capsules: `specs/epics/`. Order by WSJF, respecting dependencies:

| Order | Epic | WSJF | Depends on | Status |
|---|---|---|---|---|
| 1 | e01 risk measures (VaR, CVaR, max drawdown) | 2.0 | — | implemented (2026-12-01), merged into `v2` |
| 2 | e03 CVaR optimization (`stat: cvar`) | 3.7 | e01 | implemented (2026-12-01), merged into `v2` |
| 3 | e02 stochastic-process assumptions + correlated shocks | 1.0 | — | implemented (2026-12-01), merged into `v2` |
| 4 | e05 finance templates (option, portfolio VaR, CVaR allocation) | 1.2 | e01, e02, e03 | implemented (2026-12-01), merged into `v2` |
| 5 | e04 GARCH(1,1) volatility forecasting | 0.7 | — | implemented (2026-12-01), merged into `v2` |

## Beyond v2 (scoped 2026-12-02)
Scope: [SCOPE_LATEST.yaml](product/SCOPE_LATEST.yaml). Stable v1.0.0 and signing are not planned (D22).

| Order | Epic | WSJF | Depends on | Status |
|---|---|---|---|---|
| 1 | e06 inferential statistics | 3.0 | — | implemented (2026-12-03), merged into `v2` |
| 2 | e07 efficient-frontier sweeps | 2.5 | — | implemented (2026-12-03), merged into `v2` |
| 3 | e08 parallel CMA-ES islands | 1.6 | e07 | implemented (2026-12-03), merged into `v2`: `optimize.islands`, CLI/MCP/Python overrides, ≈ 1.8× at equal budget |
| 4 | e09 Chronos-Bolt Small, Chronos-2-small | 1.5 | — | e09s01 implemented (2026-12-02) merged into `v2`: Chronos-Bolt Small, oracle vs chronos-forecasting; e09s02 implemented (2026-12-02): Chronos-2 Small with regressors as known-future covariates, our own export with a dynamic output patch count hosted as a GitHub release asset, oracle ≤ 9.1e-5 x SD at h 1 to 672 vs chronos-forecasting (e09s02-findings.md) |
| 5 | e10 R package | 1.4 | — | implemented (2026-12-02), merged into `v2`: `integrations/r/eightball`, R CMD check clean, CI job `r` |
| 6 | e11 file encryption | 1.2 | — | implemented (2026-12-03), merged into `v2`: `8ball encrypt`/`decrypt`, `.age` models and data across CLI, MCP, Python and desktop (crate `eightball-crypt`, age 0.13) |
| 7 | e12 Excel add-in | 1.0 | — | implemented (2026-12-03), merged into `v2`; not yet tried in real Excel: `8ball serve` loopback HTTPS endpoint with session token; task-pane add-in `integrations/excel` (headless tests, CI job `excel`; manual Excel check pending) |
| 8 | e13 LAN model sharing | 0.8 | e12 | implemented (2026-12-03), merged into `v2`; not yet tried across two machines: `8ball share`/`follow` (read-only, pairing code, plain HTTP on private addresses, lockout after 10 wrong codes, `.age` refused; no mDNS); desktop Share on LAN / Open shared model…; tested on one machine (loopback), not between two machines |

## v3 (draft scope, 2026-12-03; awaiting approval)
Scope: [SCOPE_v3.yaml](product/SCOPE_v3.yaml). Previous scope: [SCOPE_beyond-v2.yaml](product/SCOPE_beyond-v2.yaml), released as draft v2 `2.0.0-rc.1`.

| Order | Epic | WSJF | Status |
|---|---|---|---|
| 1 | e20 public data enrichment (gate + unit-aware snapshots with staleness warnings; SDMX: Eurostat/OECD/IMF/ECB/BIS; BLS; US Treasury; FX; holidays → events; NASA POWER, Open-Meteo, EIA, GB grid; generic CSV/JSON URL source; vintage data via ALFRED; resample + as-of join; keys/attribution/rate limits) | 3.4 | implemented (2026-12-04), merged into `v2` |
| 2 | e14 desktop completeness (classify, decision table, 2D simulation, metrics import, islands) | 3.2 | implemented (2026-12-04), merged into `v2` — **rc.1 after e20 + e14** |
| 3 | e15 Excel model import (spike first; conversion report of unsupported cells) | 2.4 | implemented (2026-12-05), merged into `v2`; released in draft `3.0.0-rc.2` (82.2% of the spike sample's formula cells import with `--iterate`) |
| 4 | e16 data preparation (compute, recode, filter, sort, aggregate, reshape; reuses e20 resample/join) | 2.0 | implemented (2026-12-05), merged into `v2`; released in draft `3.0.0-rc.3` |
| 5 | e17 statistics follow-ups (Tukey HSD, Dunn, one-sided tests, linear/logistic regression) | 1.8 | implemented (2026-12-05), merged into `v2`; released in draft `3.0.0-rc.3` |
| 6 | e18 forecast and distribution quality (aggregate coverage; Johnson SU, KDE, mixtures) | 1.5 | implemented (2026-12-05), merged into `v2`; released in draft `3.0.0-rc.3` |
| 7 | e21 v2 follow-ups (e06 oracle gaps; desktop frontier progress/cancel) | 1.3 | implemented (2026-12-05), merged into `v2`; released in draft `3.0.0-rc.3` |

## v4 (approved 2026-12-05; released as drafts 4.0.0-rc.1 and 4.0.0-rc.2)
Scope: [SCOPE_v4.yaml](product/SCOPE_v4.yaml). Previous scope: [SCOPE_v3.yaml](product/SCOPE_v3.yaml), released as draft v3 `3.0.0-rc.3`.

| Order | Epic | WSJF | Status |
|---|---|---|---|
| 1 | e22 proof in the real apps (native desktop e2e in CI, keyed-source contract lane, Excel add-in harness, dark theme and screen readers, warnings with errors) | 3.4 | implemented (2026-12-05), merged into `v2`; released in draft `4.0.0-rc.1` |
| 2 | e23 decision trees (rollback, optimal policy, policy sensitivity, EVPI; tree editor) | 3.0 | implemented (2026-12-05), merged into `v2`; released in draft `4.0.0-rc.1` |
| 3 | e24 CPG analytics pack (price elasticity and promotion lift estimated from sales history into assumptions) | 2.6 | implemented (2026-12-05), merged into `v2`; released in draft `4.0.0-rc.1` |
| 4 | e25 reports for managers (scenario comparison, PDF, results workbook) | 2.2 | implemented (2026-12-06), merged into `v2`; released in draft `4.0.0-rc.2` |
| 5 | e26 forecasting follow-ups (non-negative reconciliation, opt-in fast auto-ARIMA, O(n log n) Kendall) | 1.6 | implemented (2026-12-06), merged into `v2`; released in draft `4.0.0-rc.2` |
| 6 | e27 Excel import follow-ups (text approximate lookups, opt-in #REF!-as-missing, second workbook sample) | 1.4 | implemented (2026-12-06), merged into `v2`; released in draft `4.0.0-rc.2` |

## v5 (approved 2026-12-06; released as draft 5.0.0-rc.1)

All five epics finished before the first planned rc point, so one draft (`5.0.0-rc.1`) covers the whole scope instead of three.
Scope: [SCOPE_v5.yaml](product/SCOPE_v5.yaml). Previous scope: [SCOPE_v4.yaml](product/SCOPE_v4.yaml).

| Order | Epic | WSJF | Status |
|---|---|---|---|
| 1 | e28 spreadsheet function coverage (SUMIFS family, MATCH/2-D INDEX, dates, MIN/MAXIFS) | 3.4 | implemented (2026-12-06), merged into `v2`; released in draft `5.0.0-rc.1` |
| 2 | e29 large models (importer and engine performance on million-formula workbooks) | 2.8 | implemented (2026-12-06), merged into `v2`; released in draft `5.0.0-rc.1` |
| 3 | e30 scenarios and model diff | 2.4 | implemented (2026-12-06), merged into `v2`; released in draft `5.0.0-rc.1` |
| 4 | e31 surface parity sweep (R for v3-v4 features, CI-checked parity matrix) | 2.0 | implemented (2026-12-06), merged into `v2`; released in draft `5.0.0-rc.1` |
| 5 | e32 documentation by task with tested examples | 1.8 | implemented (2026-12-06), merged into `v2`; released in draft `5.0.0-rc.1` |

## v6 (approved 2026-12-06; released as draft 6.0.0-rc.1)

All three epics are in one draft (`6.0.0-rc.1`) instead of two, because e34 finished alongside e33 and e35.
Scope: [SCOPE_v6.yaml](product/SCOPE_v6.yaml). Previous scope: [SCOPE_v5.yaml](product/SCOPE_v5.yaml).

| Order | Epic | WSJF | Status |
|---|---|---|---|
| 1 | e33 ranges as ranges (model format, engine, importer memory) | 3.0 | implemented in part (2026-12-07; memory target not met, e33s03 planned), merged into `v2`; released in draft `6.0.0-rc.1` |
| 2 | e35 remaining desktop views (fit, discover, bootstrap, VOI, resample, elicit) | 2.0 | implemented (2026-12-07), merged into `v2`; released in draft `6.0.0-rc.1` |
| 3 | e34 text values (categorical text in the engine, text functions, text import) | 2.6 | implemented (2026-12-07; Ofgem 60% target not met), merged into `v2`; released in draft `6.0.0-rc.1` |

## v7 (draft scope, 2026-12-08; e39 approved by user request)
Scope: [SCOPE_LATEST.yaml](product/SCOPE_LATEST.yaml). Previous scope: [SCOPE_v6.yaml](product/SCOPE_v6.yaml).

| Order | Epic | WSJF | Status |
|---|---|---|---|
| 1 | e39 nail-industry templates (cosmetics) | 3.2 | implemented (2026-12-08), merged into `v2`; released in draft `7.0.0-rc.1` |
| 1a | e40 winery and functional beverage templates and tutorials | — | implemented (2026-12-08), merged into `v2`; released in draft `7.0.0-rc.2` |
| 1b | e41 real estate templates and tutorials (residential and commercial) | — | implemented (2026-12-09), merged into `v2`; released in draft `7.0.0-rc.2` |
| 1c | e42 decision analysis tutorials and templates (`da-*`) | — | implemented (2026-12-09), merged into `v2`; released in draft `7.0.0-rc.2` |
| 1d | e43 wine club retention and growth templates and tutorial | — | implemented (2026-12-10), merged into `v2`; released in draft `7.0.0-rc.3` |
| 2 | e36 mixed-type cells | 2.6 | proposed |
| 3 | e37 array formulas and WORKDAY.INTL | 2.4 | proposed |
| 4 | e38 lean importer (memory and time targets) | 2.0 | proposed — **rc.2 after e36 + e37 + e38** |
