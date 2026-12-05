---
name: 8ball
description: Use 8ball's local MCP tools for Monte Carlo decision models, forecasting (single series, panels, backtests, intermittent demand), hierarchy reconciliation, inventory and pricing optimization. Use when the user wants a forecast with checked intervals, coherent hierarchy totals, a risk/decision model, stock levels, or prices chosen under uncertainty.
---

# 8ball

8ball runs locally. Connect its MCP server once:

```bash
claude mcp add 8ball -- 8ball mcp      # or any MCP client: command `8ball mcp` over stdio
```

The server also offers guided prompts (`forecast_pipeline`, `inventory_plan`, `decision_under_uncertainty`, `enrich_model`). This skill restates them so any agent can follow them.

## Rules

- Report only numbers the tools return. Say which values are assumptions you chose.
- Validate (`validate_model`) before running; repair from the diagnostics.
- Trust forecast intervals only with evidence: use `backtest_length` and read `calibration.coverage` (out-of-sample 80%/95% coverage). Conformal coverage within about ±5 points of nominal is good.
- Never add interval endpoints across series. Hierarchy intervals come from joint `paths` only.

## Forecast pipeline (many series)

1. `classify_items` (file, id): ABC/XYZ and demand classes; lumpy/intermittent items also try Croston/SBA/TSB.
2. `forecast_data` with `file`, `id`, `horizon`, `backtest_length` (≈ 2 × horizon) and `measure` (`mase`, `wape` or `smape`). Read per-series `quality` and `error`.
3. Evaluate `summary.wins`, pooled `wape`/`smape`, `summary.coverage`, each series' `calibration.interval_method` and `learned_ensemble` verdict.
4. Hierarchies: `forecast_hierarchy` (leaf file + `id`/`hierarchy` edges, or `keys` with `crossed` for grouped totals) forecasts every level, simulates joint paths at shared dates and reconciles with MinT. Use `reconcile_forecasts` only for forecasts you already have.
5. Feed results into a model (a forecast `hierarchy: {node, ...}` block, `from_forecast`, or explicit distributions) and `run_simulation`, `sensitivity`.

## Inventory

`get_template` `reorder-point` (EOQ + safety stock), `sq-policy` (multi-period (s,Q)), `spare-parts` (intermittent forecast-backed). Set inputs from data, `optimize` with a stockout requirement, then `decision_table` for the cost/risk trade-off and `two_dimensional_simulation` when demand parameters are themselves uncertain.

## Pricing

`segment-pricing` (price per willingness-to-pay segment), `seat-protection` (Littlewood two-fare protection), `competitive-pricing` (rival follows the lowest price). `optimize`, then `decision_table` to show how profit moves with price.

## Financial risk

Add `risk: { confidence: 0.95 }` to an output for VaR, CVaR and (per-period outputs) max drawdown in `run_simulation`. Price and rate paths are `process` assumptions (`gbm`, `mean_reverting`, `jump_diffusion`; parameters per period) and can be correlated. `stat: cvar` works in `optimize` objectives/requirements and `decision_table`. Templates: `european-option` (checked against Black–Scholes), `portfolio-var` (correlated assets, 10-day VaR), `cvar-allocation` (return subject to a CVaR floor).

## Public data

`list_data_sources` lists the admitted sources (key need, licence, attribution, example request). Check the licence: the Open-Meteo free tier and Nager.Date are non-commercial; use `nasa_power` and `holidays` with `provider: govuk` for commercial work. Try a request with `fetch_data`, add it to the model as a data entry with `fetch:` and a snapshot `source`, save, then `refresh_data`. Use it as a forecast `series`, `regressors` or `events_from`, clean or reshape it with the entry's `prepare:` steps (try them with `prepare_data`), align frequencies with `resample`, and fix `W010`/`W011`/`W012` from `validate_model`. Report the `attribution` that `run_simulation` returns. Templates: `fx-exposed-cash-flow`, `weather-driven-demand`, `holiday-aware-sales`, `cpi-indexed-contract`, `beauty-ingredient-cost-risk` (two fetched series, correlated, with a hedging decision).

## Spreadsheet models

`import_excel` turns a workbook into a model: pass `outputs` (cells like `Model!C9`) and `uncertain` (`{cell, name, dist}` per uncertain input; the name keys its sampling stream). Read the report's `cells` (every cell not converted exactly, with its reason) before trusting the model, then `validate_model` and `run_simulation` on the returned YAML.

## Decision models

`model_schema`, `list_templates`, `get_template` → write the model → `validate_model` → `run_simulation` → `sensitivity` / `scenario_discovery` → `optimize` / `value_of_information` → `write_report`. For staged choices with chance events (test first, then launch), write a `decision_tree` section and call `decision_tree` (policy, break-even probabilities, EVPI); templates `product-launch-decision-tree`, `product-launch-decision-tree-simulated`.
