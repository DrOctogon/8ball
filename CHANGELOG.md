# Changelog

All notable changes are documented here. This project uses Semantic Versioning; prerelease versions are testing candidates.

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
