# ADR-0013 — Panel (many-series) forecasting and hierarchical reconciliation

- **Status:** accepted; implemented on `v2` (2026-11-02), including grouped structures, joint paths and model integration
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

## Implemented first slice

Panel forecasting and rolling backtests are implemented. Bottom-up reconciliation now has a core API plus CLI/MCP/Python entry points. A JSON edge list and exactly one forecast per leaf define a closed tree or forest; cycles, multiple parents, duplicate/missing/extra leaves, mismatched future labels, nonfinite values and incompatible path shapes are rejected.

Point forecasts are summed directly. Optional scenario row k must be the same joint scenario at every leaf; the reconciler preserves this caller-supplied dependence and sums paths at each hierarchy level. Intervals are empirical quantiles of aggregate paths, never sums of marginal bounds. No intervals are fabricated for point-only input. Automatic dependence estimation and panel/model-assumption integration remain separate work. The first slice needs no matrix dependency and caps expanded output at 16 million numeric values (points, bounds and paths); MinT and other methods are still proposed.

## Open questions

- Memory budget for storing paths of many series.
- Whether the CLI should support streaming output for very large panels.

## Consequences

8ball competes with many-model forecasting pipelines while staying local. This is the largest v2 item; split it into panel forecasting first and reconciliation second.

## Remaining methods (2026-11-02)

- `method`: `bottom_up` (default; leaves only), `top_down` (forecast proportions from the roots), `middle_out` (`level`), `ols`, `wls_struct`, `wls_var`, `mint_shrink`. All but bottom-up need a base forecast for every node; `wls_var` needs residuals per node, `mint_shrink` residuals aligned in time across nodes.
- Every method produces coherent leaves, then sums upward, so all levels add up exactly. Joint scenario rows pass through the same map (proportions fixed from point forecasts for top-down/middle-out).
- Linear algebra is a small dependency-free Cholesky solver, not nalgebra. The structural matrix is used sparsely for diagonal weights. Limits: 500 leaves / 2,000 nodes for projections, 1,000 nodes for MinT shrink.
- Reference: `oracles/gen_reconcile.py` computes every method with dense numpy formulas (shrinkage as R `hts::shrink.estim`); the Rust results match at 1e-9 at every node, for points and scenario rows.
- Results are JSON/CSV, not Parquet; MCP/Python return compact panel summaries by default.
- Grouped structures: `aggregates` (each the sum of a leaf set) instead of edges; bottom-up and projections only.

## Hierarchical forecasting from data (2026-11-02)

- Decision: aggregates are always built by summing leaf histories (tree edges, nested keys or crossed keys); data rows for a tree's internal nodes are ignored with a note. Every node is forecast with the same options; regressors, events and TSFMs are not supported here.
- Joint paths: a block bootstrap of one-step in-sample residuals (history − fitted) at shared dates for every node, over the longest common run of dates where all nodes have residuals; block length = min(horizon, dates). Each node's own model is simulated with those shocks (ARIMA from the filtered state without extra state jitter; learned ensembles as weighted member paths). This follows the joint residual bootstrap of Panagiotelis et al. (2023) and needs no dependence model.
- Reconciliation defaults to MinT shrinkage using the same time-aligned residuals; intervals are quantiles of the reconciled joint paths, so every level is coherent in every scenario.
- Model integration: `forecasts.<name>.hierarchy {node, id + edges | keys (+ crossed), method, level}` returns that node's reconciled paths to `from_forecast`.
- Limits: in-sample residuals can understate uncertainty where models overfit (calibrated conformal intervals stay per series); no non-negative reconciliation; every leaf needs the same periods.
