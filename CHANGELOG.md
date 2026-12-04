# Changelog

All notable changes are documented here. This project uses Semantic Versioning; prerelease versions are testing candidates. A version heading records prepared source, not proof of publication. 

## [Unreleased]

### Added

- Data source admission gate (e20s01): `docs/data-sources.md` states the gate (primary publisher, terms allow programmatic use, free or the publisher's own free key, time-series shaped, stable API) and lists every admitted source with publisher, terms, key, rate limit, attribution, licence and update cadence; `eightball_connectors::catalog()` holds the same rows (tests keep the two and the request types in step).
- Reproducible fetched-data snapshots (e20s01): a data entry can carry `fetch:` (a connector request such as `{source: fred, series: CPIAUCSL}`) with optional `max_age_days`, `units`, `adjustment` (`sa`/`nsa`/`unknown`), `currency` and `frequency`; its `source` file is the snapshot. `8ball data refresh MODEL [NAME...]` (`--json`), MCP `refresh_data`, Python `Model.refresh_data(names=None)` and a desktop **Refresh data** button (Time series view) fetch and rewrite the CSV plus a `<source>.meta.json` sidecar (request without keys, URL without credentials, `fetched_at` UTC, SHA-256 of the CSV, units, adjustment, currency, frequency, attribution, licence, cadence). Runs and validation never fetch: a missing snapshot is error `E015` naming the refresh command, a snapshot older than `max_age_days` (else twice the source cadence) warns `W008`, and a CSV that no longer matches its metadata warns `W009`. Models without `fetch:` give bit-identical results.
- Polite, key-safe fetching (e20s08): every request carries the identifying `User-Agent` (`EIGHTBALL_CONTACT`), requests to one source keep its catalog minimum interval (process-wide), and `429`/`503` answers are retried up to 3 tries honouring `Retry-After` (else 1 s, 2 s backoff). API keys come only from the keychain or environment and are removed from error messages; snapshot metadata never holds them.
- Attribution of fetched data (e20s08): the attribution of every fetch-backed data entry (from its snapshot metadata) is printed in the `8ball run` footer (`data sources:`), in the HTML report (**Data sources**) and as an `attribution` array in run JSON (CLI `--json`, MCP `run_simulation`, Python `Result.attribution`); present only for models with fetch-backed entries.
- Statistics agencies as data sources (e20s02): `8ball fetch sdmx --agency ecb|eurostat|imf|bis --flow F --key K [--start --end]` reads one SDMX series (one SDMX-CSV parser; periods such as `2024-M01`, `2024-Q1`, `2024-W01`, `2024` become period-start dates `YYYY-MM-DD`; a key matching several series is refused with the series listed). OECD is not supported while its API blocks non-browser clients. `8ball fetch bls --series ID [--start-year --end-year]` reads US BLS series (optional `BLS_API_KEY`, sent only in the POST body; long ranges are fetched in 10-year chunks, 20 with a key; annual averages dropped). `8ball fetch treasury --dataset PATH --field F [--filter …]` reads US Treasury Fiscal Data, following pagination, and refuses responses with several rows per date until a filter picks one. Also through MCP `fetch_data` and Python `fetch()` (`source: sdmx|bls|treasury`).

## [2.0.0-rc.1] - 2026-12-03

Draft v2, published as an unsigned testing prerelease. Known limits: the Excel add-in has not been tried in real Excel, and LAN sharing has not been tried across two machines.

### Added

- LAN model sharing (e13): `8ball share MODEL [--port P] [--bind IP]` serves one saved model read-only to the local network and prints a URL and a random 6-digit pairing code; `8ball follow URL --code CODE [--out FILE]` keeps a read-only local copy, replaced atomically on every saved change (long-poll, within about a second). The desktop has **Share on LAN** (code, URL, Stop sharing) and **Open shared model…** (opens read-only, follows saves, banner "Following <host> — read-only"; **Make a copy** to edit). One editor at a time: hand over by saving a copy and sharing it. Off by default; listens only on a private/link-local address (loopback with an explicit `--bind`), drops peers outside those ranges, has no write endpoint, locks after 10 wrong codes, and refuses encrypted `.age` models. Plain HTTP: the pairing code is the only guard. No mDNS discovery (type the URL).
- Excel add-in (`integrations/excel`): `8ball serve [--port P]` serves the MCP tool set as JSON (`POST /v1/tools/<name>`) on loopback only, with a random per-session bearer token, an origin allow-list (`--allow-origin`, never `*`), 8 MiB bodies, and HTTPS from Microsoft's `office-addin-dev-certs` certificate or `--tls-cert/--tls-key`. It also serves the task pane, which maps cells, ranges or workbook names to model `inputs` and `decisions`, runs `run_simulation` and writes output, mean, std, P5, P50, P95 and certainty to the sheet. MCP `run_simulation` accepts `inputs` overrides. Sideloading steps for Excel for Mac and Windows; tested headlessly with a mock Office object model (CI job `excel`), not yet in Excel itself.
- File encryption: `8ball encrypt FILE [--out OUT] [--force]` and `8ball decrypt` write passphrase-protected [age](https://age-encryption.org) files (scrypt recipient, `*.age`). Every surface opens `.age` models and data files (CSV/TSV, JSON, Excel/ODS, Parquet) in memory, never via plaintext temporary files; encrypted SQLite is refused. The passphrase comes from `EIGHTBALL_PASSPHRASE`, the OS keychain (`8ball credentials set passphrase`) or, in the CLI only, a terminal prompt; Python also takes `Model.load(path, passphrase=)`, and the desktop asks in a dialog. `8ball fmt`, `optimize --apply`, Python `Model.save` and desktop Save write `.age` models back encrypted. A wrong passphrase is a clear error with no output. Encrypted models keep no history (it would store plaintext).
- Chronos-2 Small with known-future covariates (ADR-0014, e09s02): a third Apache-2.0 foundation model behind `chronos_bolt`, downloaded (~114 MB) only by `8ball models install chronos-2-small` or first use. Choose it with `forecast --methods chronos_bolt --chronos-model chronos-2-small`, MCP/Python `chronos_model`, model files (`forecasts.*.chronos_model`) or the desktop Time series view. Its `--regressor` columns (MCP/Python `regressors`, model-file `regressors`) are past and known-future covariates: the data rows after the last target value must give each regressor's values for the whole horizon, otherwise the forecast is refused with a message naming the regressor; the history ends at the last target value. Horizon at most 672 periods (one pass; longer is refused; model files fail validation). Our own ONNX export of `autogluon/chronos-2-small@ddec0131` with a dynamic output patch count (`oracles/export_chronos2_small.py`, reproducible byte for byte), hosted as the GitHub release asset `model-chronos-2-small-ddec0131/chronos-2-small-ddec0131.onnx` (113,209,056 bytes, SHA-256 `63b520de…0347`); matches `Chronos2Pipeline.predict_quantiles` within 9.1e-5 × the series SD at horizons 1 to 672, with and without covariates (`oracles/gen_chronos2_small.py`).
- Chronos-Bolt Small (ADR-0014): a second Apache-2.0 foundation model behind `chronos_bolt`, downloaded (~191 MB) only by `8ball models install chronos-bolt-small` or first use. Choose it with `forecast --chronos-model chronos-bolt-small`, MCP/Python `chronos_model`, model files (`forecasts.*.chronos_model`) or the desktop Time series view; Chronos-Bolt Tiny stays the default with unchanged results. Pinned third-party ONNX export `bakshinghampalace/chronos-bolt-small-onnx@b0239c09` (upstream `amazon/chronos-bolt-small@772f3d25`, SHA-256 checked); matches `chronos-forecasting` 2.3.2 within 5e-6 × the series SD (`oracles/gen_chronos_bolt_small.py`). `8ball models status` now lists every registered model with license, size and SHA-256 (`--json`: `{"models": [...]}`), and `models install|remove` take an optional model name (default `chronos-bolt-tiny`; `chronos-bolt` is an alias).
- R package `eightball` (`integrations/r/eightball`): `eb_run`, `eb_report`, `eb_optimize`, `eb_forecast`, `eb_validate` and `eb_template` drive the `8ball` CLI's JSON output and return lists and data frames. The binary is found through `options(eightball.bin)`, `EIGHTBALL_BIN` or the `PATH`. Passes `R CMD check`; its testthat suite runs `futura-apartments` end to end (CI job `r`).
- Hypothesis tests on data columns: `8ball test DATA --kind t|paired_t|one_sample_t|mann_whitney|wilcoxon|anova|kruskal|chi_square|pearson|spearman|kendall`, MCP `statistical_test`, Python `test()` and a Test panel in the desktop Time series view. Reports the statistic, df, p-value, effect size (Cohen's d, rank-biserial r, eta squared, Cramér's V or the correlation), n per sample, rows dropped as missing, Shapiro-Wilk/Levene/expected-count checks (information only; Welch is the default t-test) and a plain-language reading. Matches SciPy to 1e-8 (`oracles/gen_stats.py`).
- Tail risk: an output that declares `risk: { confidence, tail }` reports Value at Risk and Conditional VaR (expected shortfall) in its own units, through the CLI, HTML report, MCP, Python (`OutputStats.var`, `.cvar`) and the desktop Results view. Checked against `empyrical`. Outputs without `risk` are unchanged. Per-period outputs also report max drawdown (largest fall from a peak, absolute; mean/P50/P95/P99 across trials; Python `OutputStats.max_drawdown`).
- Process assumptions: `process: { type: gbm | mean_reverting | jump_diffusion, … }` gives a path over the timeline (exact discretization, per-period parameters, expressions allowed). Shown in the report and desktop sheet; checked against analytic moments. Existing models are unchanged (bit-identical outputs).
- Correlating per-period assumptions and processes: pairs of per-period names are correlated within every period (previously an error). Pairs that mix per-period and one-draw assumptions are refused with an explanation.
- GARCH(1,1) volatility forecasting: forecast method `garch` (never automatic) with a per-period `volatility` forecast and GARCH-consistent intervals and paths, through the CLI (column and CSV), MCP, Python, the desktop Time series view and model forecasts (`methods: [garch]` backing `from_forecast` assumptions). Matches the `arch` package.
- Finance templates: `european-option` (matches Black–Scholes), `portfolio-var` (close to delta-normal VaR/CVaR) and `cvar-allocation` (matches the analytic mean-CVaR optimum).
- CVaR in optimization: `stat: cvar` as an objective, a requirement (constraint) or in the decision table, using the output's `risk` settings. Two objectives (for example mean and CVaR) give a mean-CVaR efficient frontier. Checked against analytic optima.
- Efficient-frontier sweeps: `8ball frontier MODEL [--points N] [--html OUT]`, MCP `efficient_frontier`, Python `Model.frontier()` and a desktop Frontier button optimize the first objective under evenly spaced bounds on the second (or on the first requirement's statistic) and return feasible, non-dominated points with decisions and both statistics; deterministic for a seed. The `cvar-allocation` frontier contains the analytic mean-CVaR optimum.
- Parallel CMA-ES islands: `optimize.islands: N` in the model, `8ball optimize --islands N` (also `frontier`), MCP `islands` and Python `Model.optimize(islands=N)` run N CMA-ES populations in lockstep, simulating each round's candidates in parallel, with ring migration of each island's best point every 10 generations. `max_candidates` is the total across islands. The result depends only on the seed, not on the thread count; about 1.8× faster than one population at equal budget on a loaded 10-core machine. Absent or 1 keeps results bit-identical; 0 is an error; NSGA-II and Bayesian optimization ignore it with a warning.
- Hierarchical forecasting from data: `8ball forecast-hierarchy`, MCP `forecast_hierarchy`, Python `forecast_hierarchy()` and the desktop Panel tab build every aggregate from leaf histories (edges, nested or crossed keys), forecast every node, simulate joint paths by a block bootstrap of residuals at shared dates, and reconcile (MinT shrinkage by default) with intervals from the reconciled paths.
- Grouped (cross-classified) reconciliation via `aggregates`.
- Model forecasts can name a hierarchy node (`forecasts.*.hierarchy`) so its reconciled paths back assumptions; template `shop-hierarchy-plan`.
- Faster exact ARIMA likelihood (single-pass Kalman covariance step): about 1.7× on single-threaded panels; 1,000 × 120 all-methods now 45 s (was 92 s).
- Coverage of model forecasts: `forecasts.*.validation: { kind: rolling_windows, size, stride }` backtests a model forecast, uses conformal intervals for its assumption paths when there are enough errors, and reports the method and 80%/95% interval coverage in the results (`forecasts`, also MCP and Python `Result.forecasts`) and in a new HTML report "Forecasts" table.
- Calibrated intervals (ADR-0011): with `--backtest-length`, split-conformal per-lead intervals when there are enough errors, plus out-of-sample 80%/95% coverage of model and conformal intervals per series and pooled per panel.
- Intermittent demand (ADR-0012): Syntetos–Boylan classes and Croston, SBA and TSB methods with zero-keeping simulated paths, tried automatically for intermittent/lumpy series. ABC/XYZ classification via `8ball classify`, MCP `classify_items`, Python `classify()`.
- Learned ensembles (ADR-0015): per-lead weights fit on earlier backtest folds, kept only when they beat the best single method and equal weights on later folds.
- Pre-fit data-quality findings for every forecast; panels skip unforecastable series with reasons. sMAPE as an error/ranking measure and pooled panel metric.
- Reconciliation methods `top_down`, `middle_out`, `ols`, `wls_struct`, `wls_var`, `mint_shrink` (`--method`, MCP/Python `method`), checked against a numpy reference fixture.
- Decision table (`8ball decision-table`) and two-dimensional simulation (`8ball sim2d`), also through MCP and Python.
- Clayton copula (exchangeable).
- Templates: `reorder-point`, `sq-policy`, `spare-parts`, `segment-pricing`, `seat-protection`, `competitive-pricing`; data `spare-parts.csv`, `store-sales.csv`.
- Desktop Panel tab: panel backtests, coverage, quality findings and point reconciliation.
- MCP prompts `forecast_pipeline`, `inventory_plan`, `decision_under_uncertainty`; agent skill `integrations/skills/8ball/SKILL.md`.
- Report print stylesheet for browser "Save as PDF"; `scripts/offline-check.sh` (CI job `offline`) and `scripts/bench.py`.
- Bottom-up tree/forest reconciliation via `8ball reconcile`, MCP `reconcile_forecasts` and Python `reconcile()`. Validates complete leaf membership and aligned axes; sums points and supplied joint scenario paths; computes aggregate intervals from summed paths only. Includes an exact-answer shop/region example and deep-hierarchy tests.
- Panel forecasting: `8ball forecast DATA --id COLUMN` splits long-format data into one series per id, forecasts them in parallel with per-series method selection, and reports pooled WAPE and best-method counts. `--out` writes `id,time,forecast,lower,upper`.
- Panel access through MCP `forecast_data(file=..., id=...)` and Python `forecast(file, id=...)`, with compact per-series forecasts/intervals or errors and a shared summary. Existing single-series responses are unchanged.
- Expanding-window backtests: `--backtest-length N --stride K` (or matching MCP/Python arguments), fold-local refits, pooled/per-horizon errors, explicit truncated final windows and observed-only targets. Current support is classical/ARIMA without events or regressors.
- Read-only Prometheus/VictoriaMetrics-compatible range-query connector through CLI, MCP and Python; canonical metric label IDs, long CSV, fractional Unix timestamps, bounded decoded responses, and environment/keychain bearer credentials.
- WAPE (weighted absolute percentage error) as a metric and ranking measure in the CLI, desktop, MCP, Python and model files.

### Fixed

- Optimization statistics now count infinite trials as the run's statistics do (only NaN trials are excluded), so an optimized CVaR or mean is the reported one and candidates that sometimes produce infinite outcomes lose. Runs warn when an output has infinite trials.
- Undefined validation scores and failed ARIMA fits can no longer become successful best-method selections.
- Holdout fitting, missing-value handling, seasonality and regression/event preparation now use raw training prefixes, not held-out targets. This can change previously reported rankings (including synthetic Toledo Gas).
- Seasonal lead validation no longer panics with insufficient prefix lengths; panel WAPE pools actual absolute-error totals, including unequal lead counts.
- Panel extraction rejects duplicate/missing periods and irregular date/numeric grids; sorts numeric timestamps and preserves their step in future labels.
- Large integer identifiers remain exact through JSON, SQLite, Parquet and spreadsheet integer imports; CLI panel CSV escapes identifiers and refuses formula-like text before overwriting output.
- Mixed-frequency panel results no longer depend on which series is first.
- Metrics downloads reject warnings/partial results, oversized gzip-decoded bodies and remote plaintext bearer authentication; authenticated loopback HTTP explicitly bypasses inherited proxies.

## [1.0.0-rc.1] - 2026-10-28

First public testing release candidate, published as a GitHub prerelease.

### Added

- Reproducible Monte Carlo, Latin hypercube, and Sobol simulation with correlated assumptions, timeline models, sensitivity analysis, and self-contained reports.
- Human-readable `8ball/v0` YAML model format with source diagnostics, formatter, strict linting, and JSON Schema.
- Desktop authoring, charts, history, forecasting, optimization, and local-first assistant workflows.
- Classical forecasting, ARIMA/SARIMA, regression, events, intervals, holdout scoring, MASE/CRPS, forecast-backed assumptions, and batch forecasting.
- Local Chronos-Bolt Tiny ONNX inference with pinned/checksummed on-demand weights, quantile intervals, simulation paths, numerical oracle, and optional classical ensembling.
- Grid enumeration, CMA-ES, NSGA-II, and Bayesian optimization with constraints, chance requirements, common random numbers, adaptive trials, Pareto fronts, and solution logs.
- CLI, MCP server, and Python APIs for modeling, simulation, forecasting, optimization, connectors, distribution fitting, PRIM scenario discovery, value of information, and bootstrap analysis.
- FRED, World Bank, SEC EDGAR, Alpha Vantage, Polygon, and Tiingo connectors.
- Ollama, LM Studio, llama.cpp, OpenAI-compatible, OpenAI, and Anthropic assistant providers with engine-validated model repair.
- Native OS keychain storage for cloud and connector credentials, with environment-variable override for CI/headless use.
- Accessibility smoke gate with no serious automated violations in the main authoring view.

### Fixed before tagging

- Security updates: calamine 0.38 (RUSTSEC-2026-0436), rusqlite 0.41 with SQLite from libsqlite3-sys 0.39 (RUSTSEC-2026-0459), url, cookie, parquet and zstd.
- A custom local LLM endpoint no longer fails when the OS has no keychain service (headless Linux).
- Builds on every release platform: ONNX Runtime links without copying provider DLLs (Windows), Linux builds install D-Bus and OpenSSL headers, and the Windows MSI uses the numeric version 0.99.1.

### Known limitations

- This is a testing release candidate, not a certified stable release.
- Exact Oracle Crystal Ball, Predictor, and OptQuest parity is unverified where original workbooks, formulas, tolerances, or costs were unavailable.
- TimesFM and Granite TTM are deferred to v1.1; see ADR-0010.
- DuckDB and arbitrary SQL transforms are post-v1.
- Desktop installers are unsigned unless the GitHub release explicitly says otherwise.
- Linux Python wheels need glibc 2.28 or newer (manylinux_2_28).
- A 3B-or-larger local instruct model is recommended for assistant model generation; smaller tested models did not reliably repair YAML.
