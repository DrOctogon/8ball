# ADR-0013 — Panel (many-series) forecasting and hierarchical reconciliation

- **Status:** proposed (v2)
- **Date:** 2026-10-28

## Context

v1 batch-forecasts the columns of one wide table. Retail and supply-chain users have thousands of series in long format, often in a hierarchy (SKU → store → region → total). Forecasts made level by level do not add up.

## Decision (proposed)

- Accept long-format input `id, time, value[, covariates]` from all existing pure-Rust readers (ADR-0009). Fit and backtest each series in parallel with rayon. Spark and other cluster runtimes are out of scope.
- Backtests are configured by `backtest_length` and `stride`. Store results per series, method, window, and horizon, and pick the best method per series by a chosen metric (adds WAPE and sMAPE).
- Reconciliation methods: bottom-up, top-down (forecast proportions), middle-out, and MinT (shrinkage covariance, WLS structural, WLS variance). Implement them with nalgebra, and use a sparse structural matrix where the covariance is diagonal.
- A membership table gives parent→child relationships. Reconcile simulated paths, not just means, so that reconciled forecasts can back assumptions.
- Monitoring metrics come in through a Prometheus-compatible `query_range` connector (Prometheus, VictoriaMetrics, Thanos, Mimir): each label set becomes a panel series. We do not embed a time-series database. Local files and Parquet stay the storage format, and VictoriaMetrics (a Go server for monitoring workloads) does not fit 8ball's model of one local process.
- Results are stored in Parquet. MCP/Python return summaries and paths, not full tables, by default.

## Open questions

- Memory budget for storing paths of many series.
- Whether the CLI should support streaming output for very large panels.

## Consequences

8ball competes with many-model forecasting pipelines while staying local. This is the largest v2 item; split it into panel forecasting first and reconciliation second.
