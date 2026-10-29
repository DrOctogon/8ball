# Changelog

All notable changes are documented here. This project uses Semantic Versioning; prerelease versions are testing candidates.

## [Unreleased]

### Added

- Panel forecasting: `8ball forecast DATA --id COLUMN` splits long-format data into one series per id, forecasts them in parallel with per-series method selection, and reports pooled WAPE and best-method counts. `--out` writes `id,time,forecast,lower,upper`.
- Panel access through MCP `forecast_data(file=..., id=...)` and Python `forecast(file, id=...)`, with compact per-series forecasts/intervals or errors and a shared summary. Existing single-series responses are unchanged.
- WAPE (weighted absolute percentage error) as a metric and ranking measure in the CLI, desktop, MCP, Python and model files.

### Fixed

- A method that could not be validated (for example, a holdout too large for it) could rank first under MAD, MAPE, MASE or CRPS, because its undefined errors were recorded as zero.

## [1.0.0-rc.1] - 2026-10-28

First public testing release candidate.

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

### Known limitations

- This is a testing release candidate, not a certified stable release.
- Exact Oracle Crystal Ball, Predictor, and OptQuest parity is unverified where original workbooks, formulas, tolerances, or costs were unavailable.
- TimesFM and Granite TTM are deferred to v1.1; see ADR-0010.
- DuckDB and arbitrary SQL transforms are post-v1.
- Desktop installers are unsigned unless the GitHub release explicitly says otherwise.
- A 3B-or-larger local instruct model is recommended for assistant model generation; smaller tested models did not reliably repair YAML.
