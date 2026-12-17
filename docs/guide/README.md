# 8ball user guide

The guide is organised by task. Each page moves the matching sections of the former single-page guide (`docs/v2.md`); [docs/v2.md](../v2.md) maps every old section to its new place.

| Task | Page |
|---|---|
| Build and run from source | [Getting started](getting-started.md) |
| Learn step by step: a winery frost-protection decision, desktop and CLI | [Tutorial: winery](tutorial-winery.md) |
| Step-by-step: grow and keep a wine club — club design, retention spend, tiers, sign-up budget, loyalty points, Pareto front, P5 risk and value of information (desktop and CLI) | [Tutorial: wine club](tutorial-wine-club.md) |
| Step-by-step: forecast demand from a price plan — held-back validation, a price driver, regression with ARIMA errors, interval coverage, use in a model (desktop and CLI) | [Tutorial: forecasting](tutorial-forecasting.md) |
| Step-by-step: a functional drink launch, go or no-go (desktop and CLI) | [Functional beverage tutorial](tutorial-beverage.md) |
| Step-by-step: should you buy a house to rent out? IRR, scenarios and a deal memo (desktop and CLI) | [Real estate tutorials](tutorial-real-estate.md): [residential](tutorial-real-estate-residential.md) |
| Step-by-step: buy a multi-tenant commercial building — levered IRR, DSCR, scenarios and a deal memo (desktop and CLI) | [Commercial real estate tutorial](tutorial-real-estate-commercial.md) |
| Decision trees, value of information, risk attitude, staged decisions, portfolios, sensitivity and scenarios | [Decision analysis](decision-analysis.md) |
| Distributions, price paths, spreadsheet functions, encrypted files, templates | [Build a model](build-a-model.md) |
| Public data sources, monitoring metrics | [Data](data.md) |
| Panels, backtests, interval coverage, hierarchies, GARCH | [Forecast](forecast.md) |
| Decision tables, 2D simulation, tail risk, frontiers, islands, decision trees, scenarios | [Decide](decide.md) |
| Hypothesis tests, regression, ABC/XYZ, price elasticity and promotion lift | [Analyse](analyse.md) |
| Run comparison, PDF and Excel reports, model diff, LAN sharing | [Share and report](share-and-report.md) |
| Excel model import, Excel add-in | [Excel](excel.md) |
| MCP, Python and R | [Agents and API](agents-and-api.md) |

Every model-file section has a [reference page](../reference/model/README.md). Changes per release are in [What's new](../whats-new.md). Which surface offers each capability is in [the parity table](../parity.md).

## Releases

These features shipped in the draft v2 release, [`2.0.0-rc.1`](https://github.com/DrOctogon/8ball/releases/tag/v2.0.0-rc.1), and are in the draft v7 releases ([`7.0.0-rc.3`](https://github.com/DrOctogon/8ball/releases/tag/v7.0.0-rc.3): wine club retention, growth and loyalty points templates and tutorial; earlier [`7.0.0-rc.2`](https://github.com/DrOctogon/8ball/releases/tag/v7.0.0-rc.2): winery, functional beverage, real estate and decision analysis templates and tutorials; earlier [`7.0.0-rc.1`](https://github.com/DrOctogon/8ball/releases/tag/v7.0.0-rc.1): nail-industry templates), the draft v6 release [`6.0.0-rc.1`](https://github.com/DrOctogon/8ball/releases/tag/v6.0.0-rc.1) (text values in formulas and outputs, shared range inputs, and desktop views for fit, bootstrap, scenario discovery, value of information, resampling and elicitation), the draft v5 release [`5.0.0-rc.1`](https://github.com/DrOctogon/8ball/releases/tag/v5.0.0-rc.1) (which adds named scenarios, model diff, spreadsheet functions, large-model performance, R parity and this guide), the draft v4 releases ([`4.0.0-rc.2`](https://github.com/DrOctogon/8ball/releases/tag/v4.0.0-rc.2), earlier [`4.0.0-rc.1`](https://github.com/DrOctogon/8ball/releases/tag/v4.0.0-rc.1); they add decision trees, CPG elasticity and lift estimates, native-app CI tests, run comparison and PDF/Excel reports, non-negative reconciliation and fast auto-ARIMA) and the draft v3 releases ([`3.0.0-rc.3`](https://github.com/DrOctogon/8ball/releases/tag/v3.0.0-rc.3), earlier [`3.0.0-rc.2`](https://github.com/DrOctogon/8ball/releases/tag/v3.0.0-rc.2), [`3.0.0-rc.1`](https://github.com/DrOctogon/8ball/releases/tag/v3.0.0-rc.1)), which add public data enrichment ([data sources](../data-sources.md)), the remaining desktop views, Excel model import, beauty & cosmetics templates, an easier desktop layout, data preparation, post-hoc tests and regression, and new distributions (unsigned testing prereleases). The earlier draft v1 (`1.0.0-rc.1`) does not include them.

For installation, see [INSTALL.md](../../INSTALL.md). For future work, see the [release plan](../../specs/release-plan.md).

## What is available

Which surface offers each capability — model file, CLI, MCP, Python, R and desktop — is listed in [the parity table](../parity.md), generated from the CI-checked registry `specs/parity.yaml`.

| Feature | CLI | MCP | Python | Desktop controls |
|---|---|---|---|---|
| Long-format panel forecasting | `forecast --id` | `forecast_data` with `id` | `forecast(..., id=...)` | Forecasting → Many series (panel) |
| Fast automatic ARIMA (opt-in; [forecast](forecast.md#faster-automatic-arima-opt-in)) | `forecast --arima-search fast`; `arima: { search: fast }` in the model | `arima_search` | `forecast(..., arima_search="fast")` | Model files |
| Expanding-window backtests | `--backtest-length`, `--stride` | Same argument names | Same keyword arguments | Forecasting → Many series (panel) |
| Calibrated intervals and coverage | automatic with backtests | `calibration` in results | same | Forecasting → Many series (panel) |
| Coverage of model forecasts (`from_forecast`), including sums and means over each backtest window | `validation: { kind: rolling_windows, size: N, stride: K }` (or `holdout`: sums and means only) in the model; `run --json` `forecasts`, HTML report "Forecasts" | `forecasts` in `run_simulation` results | `Result.forecasts` | HTML report; Results → Distribution “Forecasts” table |
| Johnson SU, kernel density and mixture distributions ([build a model](build-a-model.md#johnson-su-kernel-density-and-mixtures)) | `dist: { type: johnson_su \| kde \| mixture, … }`; `fit` lists Johnson SU and `kde` | same; `fit_distribution` | same; `fit()` | Distribution gallery (“Johnson SU”, “Data & mixtures”) |
| Intermittent demand (Croston/SBA/TSB) | automatic or `--methods croston,sba,tsb` | `methods` | `methods=` | Forecasting → Many series (panel) and Time series |
| Learned ensembles | automatic with ≥ 6 backtest folds | `learned_ensemble` | same | Forecasting → Many series (panel) (tooltip) |
| Data-quality findings | printed before the ranking | `quality` | same | Forecasting → Many series (panel) |
| Reconciliation (bottom-up, top-down, middle-out, OLS, WLS, MinT; trees or grouped aggregates; optional non-negative) | `reconcile REQUEST.json [--method M] [--non-negative]` | `reconcile_forecasts` | `reconcile(..., method=)` | Forecasting → Many series (panel) |
| Hierarchical forecast from data (every level, joint paths, reconciled intervals) | `forecast-hierarchy` | `forecast_hierarchy` | `forecast_hierarchy()` | Forecasting → Many series (panel) (“from the data”) |
| Hierarchy node as a model assumption | `forecasts.*.hierarchy` in the model | same | same | Model files |
| ABC/XYZ classification | `classify DATA --id COL` | `classify_items` | `classify()` | Classify tab (matrix, sortable items, CSV export) |
| Decision table, 2D simulation | `decision-table`, `sim2d` | `decision_table`, `two_dimensional_simulation` | `Model.decision_table()`, `Model.simulate_2d()` | Decisions → Decision table · 2D |
| Decision trees: rollback, policy, break-even probabilities, EVPI ([decide](decide.md#decision-trees)) | `tree MODEL` | `decision_tree` | `Model.decision_tree()` | Decisions → Tree |
| Prometheus-compatible imports | `fetch prometheus` | `fetch_data` | `fetch("prometheus", ...)` | Data → **Data sources** → prometheus (form, preview, Save CSV or add as data entry) |
| CVaR in optimization | `stat: cvar` in `optimize`; `decision-table --stat cvar` | `optimize`, `decision_table` | `Model.optimize()`, `Model.decision_table(stat="cvar")` | Optimize view (model text) |
| Efficient-frontier sweep (two objectives, or objective + requirement) | `frontier MODEL [--points N] [--html OUT]` | `efficient_frontier` | `Model.frontier(points=...)` | Optimize view: Frontier button |
| Parallel CMA-ES islands | `islands: N` in `optimize`; `optimize --islands N`, `frontier --islands N` | `optimize`, `efficient_frontier` with `islands` | `Model.optimize(islands=N)`, `Model.frontier(islands=N)` | Optimize view: Islands field |
| GARCH(1,1) volatility forecast | `forecast --methods garch` (volatility column) | `forecast_data` with `methods: ["garch"]` | `forecast(..., methods=["garch"])` | Forecasting → Time series: “Volatility (GARCH)” |
| Process assumptions (GBM, mean-reverting, jump-diffusion) | `process:` in the model | same | same | Model sheet (described); edited in YAML |
| Tail risk (VaR, CVaR, max drawdown) | `outputs.*.risk` in the model; shown by `run` | `risk` in `run_simulation` results | `OutputStats.var`, `.cvar`, `.max_drawdown`, `.risk` | Results view, HTML report |
| WAPE / sMAPE ranking | `--measure wape\|smape` | `measure` | `measure=` | Both forecast views |
| R package (`integrations/r/eightball`) | drives `8ball --json` for every analysis command: run, report (HTML, PDF, workbook), scenarios, diff, compare, replay, tornado, sensitivity, optimize, frontier, decision-table, sim2d, discover, bootstrap, voi, tree, forecast, forecast-hierarchy, reconcile, classify, fit, test, regress, estimate, fetch, data, import-excel, validate, schema | — | R: `eb_run()`, `eb_report()`, `eb_optimize()`, `eb_forecast()`, … one `eb_*` function per command (data frames out; see the [R README](../../integrations/r/eightball/README.md)) | — |
| Hypothesis tests on data columns | `test DATA --kind K --value COL [--group COL \| --value2 COL] [--alternative less\|greater]` | `statistical_test` | `test(file, kind, value, ...)` | Forecasting → Time series: “Test” panel |
| Linear and logistic regression | `regress DATA --y COL --x COL[,COL] [--logistic]` | `regression` | `regress(file, y, x, ...)` | Data → Regression |
| Price elasticity and promotion lift; estimate-backed assumptions | `estimate elasticity\|lift DATA --units COL ...`; `estimates:` + `from_estimate` in the model | `estimate_elasticity`, `estimate_lift` | `estimate_elasticity(...)`, `estimate_lift(...)` | Data → Estimate |
| Encrypted model and data files (`.age`) | `encrypt`, `decrypt`; every command opens `.age` | model `path` and data `file` accept `.age` (env/keychain passphrase) | `Model.load(path, passphrase=)`, `Model.save("x.age")`, `call(..., passphrase=)` | Open/Save `.age` with a passphrase dialog |
| Chronos-Bolt Small (opt-in foundation model, ~191 MB) | `models install chronos-bolt-small`; `forecast --methods chronos_bolt --chronos-model chronos-bolt-small`; `forecasts.*.chronos_model` in the model | `forecast_data` with `chronos_model` | `forecast(..., chronos_model=)` | Forecasting → Time series: model select next to “Include local Chronos” |
| Excel add-in (`integrations/excel`) | `serve` (loopback HTTP(S), session token) | same tools at `POST /v1/tools/<name>`; `run_simulation` takes `inputs` | — | Excel task pane (sideloaded) |
| LAN model sharing (read-only, pairing code) | `share MODEL [--port P] [--bind IP]`, `follow URL --code CODE [--out FILE]` | — | — | File → Share on LAN; File → Open shared model… |
| Chronos-2 Small with known-future covariates (opt-in, ~114 MB, horizon ≤ 672) | `models install chronos-2-small`; `forecast --methods chronos_bolt --chronos-model chronos-2-small --regressor COL` (regressor values in the rows after the last target value cover the horizon); `forecasts.*.chronos_model` with `regressors` | `forecast_data` with `chronos_model` and `regressors` | `forecast(..., chronos_model="chronos-2-small", regressors=[...])` | Forecasting → Time series: “Chronos-2 Small” in the model select, regressors as covariates |
| Guided agent workflows | — | prompts `forecast_pipeline`, `inventory_plan`, `decision_under_uncertainty`, `enrich_model` | — | — |
| Spreadsheet functions: conditional aggregates ([spreadsheet functions](build-a-model.md#spreadsheet-functions)) | in model formulas | same | same | Model files |
| Spreadsheet functions: conditional aggregates, MATCH and 2-D INDEX, IFNA ([spreadsheet functions](build-a-model.md#spreadsheet-functions)) | in model formulas | same | same | Model files |
| Spreadsheet functions: conditional aggregates, MATCH and 2-D INDEX, IFNA, dates ([spreadsheet functions](build-a-model.md#spreadsheet-functions)) | in model formulas | same | same | Model files |
| Excel model import ([excel](excel.md#importing-an-excel-model)) | `import-excel WORKBOOK [--output SHEET!A1] [--uncertain SHEET!A1=name:DIST] [--mark FILE]` | `import_excel` | `import_excel()` | File → **Import Excel…** |
| Public data sources ([data sources](../data-sources.md)) | `data sources [--json]`, `fetch`, `data refresh MODEL` | `list_data_sources`, `fetch_data`, `refresh_data` | `data_sources()`, `fetch()`, `Model.refresh_data()` | Data → **Data sources**; Forecasting → Time series: **Refresh data** |
| Named scenarios with common random numbers ([decide](decide.md#named-scenarios)) | `scenarios:` in the model; `run --scenario NAME`, `report --scenario NAME`, `scenarios MODEL [--pdf F] [--xlsx F]` | `run_scenarios`; `scenario` in `run_simulation` and `write_report`, `write_report` with `scenarios: true` | `Model.scenarios()`, `Model.run(scenario=)`, `Model.report(scenario=, scenarios=True)`; R `eb_scenarios()`, `eb_run(scenario=)` | Decisions → **Scenarios** (edit, compare, export PDF/workbook) |
| Semantic model diff ([share and report](share-and-report.md#model-diff)) | `diff OLD NEW [--json]` | `diff_models` | `diff(old, new)`; R `eb_diff()` | History → **Diff with…** |
| Data preparation steps ([preparing data](../data-sources.md#preparing-data)) | `data prepare FILE --steps STEPS.yaml`, `data preview MODEL ENTRY`; `data.*.prepare` in the model | `prepare_data` | `prepare()` | Data → **Prepare** |
| Resampling a dated series ([aligning frequencies](../data-sources.md#aligning-frequencies)) | `data resample FILE --to monthly --how sum`; `data.*.resample` in the model | `resample_data` | `resample()` | Model files |

These operations do not require a cloud LLM or a database server. Only an explicit metrics fetch makes a network request.

## Validation evidence and remaining work

The latest check (2026-11-02) recorded 248 Rust test executions (one optional model-reference test skipped), 13 Python tests and 12 Playwright DOM tests, plus formatting, clippy, Rust 1.89, strict templates, cargo-deny, actionlint and the offline gate (`scripts/offline-check.sh`). This is not a native installer or screen-reader audit.

Performance (`scripts/bench.py`, loaded 10-core M4 with 4 performance cores): 1,000 × 60 series with a 12-period backtest (stride 3) plus bottom-up reconciliation took 155 s; 1,000 × 120 with all methods in-sample took 45 s, still missing the 30 s scope target (automatic ARIMA dominates; the opt-in `--arima-search fast` took 32 s in a later loaded run, see [forecast](forecast.md#faster-automatic-arima-opt-in)). Release publication, signing, cross-platform installers and a live metrics-server smoke test remain separate gates. See [architecture](../../specs/tech-architecture/architecture.md), [security](../../SECURITY.md) and [release plan](../../specs/release-plan.md).
