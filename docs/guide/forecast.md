# Forecast

Forecast one series, a panel of series or a hierarchy, check the intervals, and reconcile totals.

## Forecast a panel

A long-format file has one row per series and period. Save this small illustrative dataset as `stores.csv`:

```csv file=stores.csv
store,month,sales
north,2024-01-01,10
south,2024-01-01,5
north,2024-02-01,12
south,2024-02-01,5
north,2024-03-01,14
south,2024-03-01,6
north,2024-04-01,16
south,2024-04-01,6
north,2024-05-01,18
south,2024-05-01,7
north,2024-06-01,20
south,2024-06-01,7
north,2024-07-01,22
south,2024-07-01,8
north,2024-08-01,24
south,2024-08-01,8
```

```sh run
8ball forecast stores.csv --id store --time month --value sales \
  --horizon 3 --validation holdout:3 --methods single_moving_average --out store-forecast.csv
```

`holdout` is an MCP/Python argument, not a CLI flag. In Python:

```python
from eightball import forecast

panel = forecast("stores.csv", id="store", time="month", value="sales",
                 horizon=3, holdout=3, methods=["single_moving_average"])
print(panel["summary"])
```

Methods are fitted and selected separately for each series. The summary contains the number of series, failed forecasts, best-method counts and pooled WAPE. WAPE is `100 × sum(abs(error)) / sum(abs(actual))` across the scored pairs, not the mean of series percentages. An all-zero denominator is undefined; use RMSE or MAD for those series.

### Faster automatic ARIMA (opt-in)

Automatic ARIMA dominates panel time. It searches orders stepwise by AICc on conditional-sum-of-squares (CSS) fits, then refits the **two** CSS-best candidates by exact maximum likelihood and keeps the lower AICc (`exact`, the default). `fast` refits only the CSS-best candidate (the second only if that fit fails), the idea behind R `auto.arima(approximation = TRUE)`:

```sh run
8ball forecast templates/data/store-sales.csv --id store --horizon 12 --arima-search fast
# => fast ARIMA search
```

MCP `forecast_data`/`forecast_hierarchy`: `"arima_search": "fast"`; Python `forecast(..., arima_search="fast")`; in a model, `arima: { search: fast }` (without `order`; `search` next to fixed orders, and `seasonal`/`constant` without `order`, are validation errors). Default results are unchanged.

`fast` can pick a different order. Panels using it report `summary.arima_search_check` (`sampled`, `differing`, `share`): up to 20 series, evenly spaced over those with an automatic ARIMA fit, are re-selected with the exact search (ARIMA alone, in-sample, which gives the same full-history fit), and the CLI prints “fast ARIMA search: k of n sampled series get a different order”. The sample adds about 20 series' worth of exact selection.

Measured on the `scripts/bench.py` 1,000 × 120 panel (all methods, in-sample; release build on a 10-core M4 shared with other jobs, load 11–14): exact 46.3 s and 52.3 s, fast 32.7 s and 32.0 s (including the check). Across all 998 series with an ARIMA fit, the fast search chose a different order for 330 (33%); its 20-series sample reported 8 of 20 (40%). The best method changed for a handful of series (ARIMA won 121 → 115); pooled WAPE stayed 4.12% and sMAPE moved from 4.14% to 4.15%.

### Input and output rules

- Series remain in first-seen identifier order. Date/numeric time labels are sorted within each series. Other explicit labels keep file order.
- Every explicit id/period pair must be unique. IDs must be present; numeric time labels must be finite.
- Calendar and numeric grids must be regular. Unsupported date cadences, detected gaps and mixed date labels are rejected; no resampling is performed.
- ISO sub-day timestamps are not supported by panel extraction. Use numeric Unix seconds for intraday metrics; fractional steps are supported within floating-point precision.
- Regular spacing cannot prove that data is complete: leading/trailing gaps or uniformly missing intermediate observations may not be detectable. Check the expected cadence yourself.
- The model can fill missing values at existing rows. A missing row and an empty value are not the same thing.
- Normalize decimal-comma input first: the current numeric parser treats commas as thousands separators, which can change such values.
- A fitting failure becomes a per-series error. The CLI exits with code 1 for partial forecast failures; MCP/Python return the failed count and error entries. Structural table errors fail the request.
- Panel regressors and events are not supported yet.
- CSV output is `id,time,forecast,lower,upper`, using the selected column names. Identifiers are quoted correctly; formula-like text is refused before the CLI writes its output. Use JSON to preserve such identifiers.

CLI panel JSON retains a nested native forecast object and labels. MCP/Python provide compact entries with `id`, `best`, `ranking` and per-period `forecast` rows. Their JSON shapes are not interchangeable.

## Refit at rolling origins

```sh run
8ball forecast stores.csv --id store --time month --value sales \
  --horizon 3 --backtest-length 4 --stride 2 --methods single_moving_average --json
```

```python
panel = forecast("stores.csv", id="store", time="month", value="sales",
                 horizon=3, backtest_length=4, stride=2,
                 methods=["single_moving_average"])
```

For `n` observations and tail length `L`, origins are `n-L, n-L+stride, ... < n`. Origin is a zero-based first target index; fitting uses only the raw prefix before it. The last windows truncate at the end of the available history. In the eight-observation example, origins are 4 and 6, with horizons 3 and 2.

Each origin independently fits missing-value preparation, screening, seasonality and model parameters. Only original finite observed targets are scored. A method must be valid at every origin to win. In overlapping windows, an observation may be scored more than once at different leads; pooled metrics count those forecast/target pairs.

Results include:

- fold origins, actual window lengths and observed sample counts;
- pooled metrics and scores per method;
- metrics and sample counts at each horizon step.

CLI JSON includes historical fold predictions. MCP/Python return fold metadata and error tables without those prediction arrays.

Restrictions:

- `backtest_length` must leave at least four training periods; each origin needs four finite observed training values.
- `stride` defaults to 1 and requires `backtest_length`.
- This mode is mutually exclusive with holdout.
- Events, regressors (except with `regression_arima`, see [below](#regression-with-arima-errors)), regression, Chronos-Bolt and the explicit `ensemble` method are rejected in this first implementation ([learned ensembles](#learned-ensembles-and-data-quality) are built from these folds).
- MASE needs positive training-only naive scales; zero-denominator percentage errors remain undefined.
- The older `--validation rolling:N` is fixed-parameter one-step validation. It is not this fold-local refitting mode. Simple/weighted-lead modes are also distinct from expanding-window refits.

## Reconcile a hierarchy bottom-up

Try the shipped exact-answer example:

```sh run
8ball --json reconcile templates/reconcile-shops.json
```

Three shops produce regional forecasts and total points `[16, 28]`. The request has:

- `hierarchy`: edges such as `{"parent": "total", "child": "north"}`;
- `series`: exactly one leaf record `{id, labels, forecast, paths?}` per hierarchy leaf;
- optional `interval`: a number strictly between 0 and 1, default 0.95.

Membership is a JSON edge list in this slice, not a separate CSV membership importer. Multiple roots are allowed. In an edge list a child has one parent; for grouped (cross-classified) structures, list leaf sets under `aggregates` in the request, or build them from key columns with `forecast-hierarchy` ([forecast a hierarchy from data](#forecast-a-hierarchy-from-data)).

### Use an existing Python panel

After the earlier `forecast()` call:

```python
from eightball import reconcile

if panel["summary"]["failed"]:
    raise ValueError("Fix failed leaf forecasts before calculating totals")

leaves = [
    {"id": s["id"],
     "labels": [row["period"] for row in s["forecast"]],
     "forecast": [row["forecast"] for row in s["forecast"]]}
    for s in panel["series"]
]
totals = reconcile(leaves, [
    {"parent": "total", "child": "north"},
    {"parent": "total", "child": "south"},
])
print(totals["series"])
```

The MCP tool is `reconcile_forecasts` with the same `series`, `hierarchy` and optional `interval` fields. Do not pass the complete `forecast_data` result as a leaf record. All future labels must match exactly, including formatting; missing/extra leaves, duplicate edges, cycles, mismatched axes, incompatible path dimensions and nonfinite values are errors. Failed leaves are never silently replaced with zero.

### Uncertainty requires joint paths

Point-only input returns point totals and `interval: null`, without lower/upper fields. Points are sums of leaf forecasts, not necessarily aggregate medians.

To calculate aggregate intervals, every leaf must supply the same number of `paths[scenario][period]`. Row k must be the same joint scenario across all leaves. The reconciler sums each scenario at every parent, then calculates empirical interval quantiles from the summed paths. It does not estimate dependence, couple independent marginal forecasts or sum lower/upper bounds.

For example, leaf paths `[0, 10]` and `[10, 0]` across two scenarios have a constant parent total of 10. Adding marginal interval endpoints would give the wrong answer. Do not independently sort each leaf's paths before reconciliation.

All leaves and parents are returned in identifier order. Expanded output is limited to 16 million numeric values, counting points, bounds and paths.

### Other reconciliation methods

Set `"method"` in the request (or `--method`, Python `method=`). These methods need a base forecast for **every** node, leaves and parents, and they return `base` next to each reconciled `forecast` so you can see the adjustment:

| Method | What it does | Extra input |
|---|---|---|
| `top_down` | keeps each root's forecast, splits it by forecast proportions | — |
| `middle_out` | keeps forecasts at depth `level`, splits below, sums above | `"level"` (0 = roots) |
| `ols` | smallest equal-weight adjustment of all nodes | — |
| `wls_struct` | adjustment weighted by how many leaves each node covers | — |
| `wls_var` | weighted by each node's mean squared in-sample residual | `"residuals"` per node |
| `mint_shrink` | MinT with a shrinkage covariance of residuals (as R `hts`) | `"residuals"` per node, time-aligned |

In `templates/data/store-sales.csv`, `north` is `shop_a` + `shop_b` and `south` is `shop_c` + `shop_d`. Forecast every node, then build the request from `fc.json`: the hierarchy, and one record per node with its `labels` and `forecast` (rounded here):

```sh run
8ball forecast templates/data/store-sales.csv --id store --horizon 6 --json > fc.json
```

```json file=request.json
{
  "method": "wls_struct",
  "hierarchy": [
    { "parent": "north", "child": "shop_a" },
    { "parent": "north", "child": "shop_b" },
    { "parent": "south", "child": "shop_c" },
    { "parent": "south", "child": "shop_d" }
  ],
  "series": [
    { "id": "north",  "labels": ["2026-01-01", "2026-02-01", "2026-03-01", "2026-04-01", "2026-05-01", "2026-06-01"], "forecast": [284.7, 266.2, 300.5, 321.1, 339.4, 360.8] },
    { "id": "south",  "labels": ["2026-01-01", "2026-02-01", "2026-03-01", "2026-04-01", "2026-05-01", "2026-06-01"], "forecast": [122.4, 115.2, 138.0, 140.5, 143.9, 158.0] },
    { "id": "shop_a", "labels": ["2026-01-01", "2026-02-01", "2026-03-01", "2026-04-01", "2026-05-01", "2026-06-01"], "forecast": [173.4, 164.0, 175.7, 196.9, 203.7, 218.4] },
    { "id": "shop_b", "labels": ["2026-01-01", "2026-02-01", "2026-03-01", "2026-04-01", "2026-05-01", "2026-06-01"], "forecast": [105.8, 97.1, 119.0, 118.3, 129.4, 135.7] },
    { "id": "shop_c", "labels": ["2026-01-01", "2026-02-01", "2026-03-01", "2026-04-01", "2026-05-01", "2026-06-01"], "forecast": [76.9, 72.0, 82.9, 85.6, 87.9, 94.0] },
    { "id": "shop_d", "labels": ["2026-01-01", "2026-02-01", "2026-03-01", "2026-04-01", "2026-05-01", "2026-06-01"], "forecast": [47.2, 45.6, 56.0, 55.4, 56.3, 63.3] }
  ]
}
```

```sh run
8ball --json reconcile request.json --method wls_struct
# => "base"
```

Every result is coherent: parents equal the sum of their children. Projection methods support up to 500 leaves / 2,000 nodes (MinT shrinkage 1,000). Joint paths, if supplied for every node, pass through the same map.

**Grouped structures** (a leaf under several totals, e.g. region and product) use `"aggregates": [{"id": "region=north", "leaves": [...]}, ...]` instead of `hierarchy`. Bottom-up and the projection methods work; top-down/middle-out need a tree.

**Non-negative reconciliation.** Demand and counts cannot go below zero, but a projection can push a small leaf negative. Set `"non_negative": true` (CLI `--non-negative`, Python `non_negative=True`, MCP `non_negative`; in a model's `hierarchy:` block, `non_negative: true`). Off by default; results without it are unchanged.

- `ols`, `wls_struct`, `wls_var`, `mint_shrink`: the leaves solve the same weighted least-squares problem with the constraint leaves ≥ 0, min (ŷ − S b)ᵀ W⁻¹ (ŷ − S b) subject to b ≥ 0, as posed by Wickramasuriya, Turlach & Hyndman (2020, *Optimal non-negative forecast reconciliation*, Statistics and Computing). 8ball solves it exactly with the Lawson–Hanson active-set NNLS iteration, started from the unconstrained solution; periods and scenario rows whose unconstrained solution is already ≥ 0 keep it unchanged. Checked against `scipy.optimize.nnls` on the whitened problem (`oracles/gen_reconcile_nonneg.py`) to 1e-8.
- `bottom_up`, `top_down`, `middle_out`: negative leaf values are set to zero.

Parents are then sums of leaves, so every node, every scenario row and every interval bound is ≥ 0 and coherent. Each constrained period or row costs a few extra leaves × leaves solves.

Accuracy impact on a fixture (`non_negative_reconciliation_accuracy_on_phase_out_fixture` in `crates/eightball-forecast/tests/hierarchy.rs`: two shops declining to zero, two steady low-volume shops, Brown's linear trend forecasts, 6 held-out periods, mean over all seven nodes):

| Method | RMSE before → after | MASE before → after |
|---|---|---|
| `ols` | 2.085 → 1.678 | 0.827 → 0.608 |
| `mint_shrink` | 2.138 → 1.521 | 0.853 → 0.550 |

With equal weights (`ols`) the constraint can never increase the total squared error against non-negative, coherent actuals (it is a projection onto a convex set that contains them); for the other weights that holds in their own weighted norm, not necessarily in RMSE.

## Check interval calibration

With `--backtest-length`, every series reports how often its intervals actually contained the held-out values:

```sh run
8ball forecast templates/data/store-sales.csv --id store --horizon 6 --backtest-length 24
```

```text
pooled backtest coverage of 80% intervals: model 56.8% · conformal 92.5%
pooled backtest coverage of 95% intervals: model 72.5% · conformal 96.3%
```

- *Model* coverage: each fold's own model interval (simulated from that fold's training data) against the values that followed.
- *Conformal* coverage: intervals built only from errors observed before each fold.
- When every lead has at least 10 backtest errors (and enough for the level: 19 for 95%), the reported interval is split-conformal; `calibration.interval_method` says which one you got and `calibration.note` says why if not.

Read coverage before trusting an interval. In the example above, model intervals are far too narrow, while conformal intervals over-cover at 80% because early folds had less history.

Forecasts inside a model work the same way. Give the forecast rolling-window validation, and the simulation result (`forecasts`) and the HTML report's **Forecasts** table show the chosen method, which interval backs the assumption (model or conformal), its 80%/95% backtest coverage and the coverage of sums and means over each window:

```yaml snippet
forecasts:
  demand:
    series: passengers
    horizon: 12
    validation: { kind: rolling_windows, size: 24, stride: 2 }
```

`size` is the backtest length and `stride` the gap between forecast origins (default 1). Coverage is measured period by period at 80% and 95%; separately, `aggregate_coverage` in the results checks the forecast's `interval` for the sum and the mean over each backtest window (the quantities `aggregate: sum` and `mean` assumptions sample), from the same joint paths the forecast uses: the method's paths simulated from each window's training data, or, with conformal intervals, the point forecast plus earlier windows' error vectors. `holdout` validation reports `aggregate_coverage` for its single window. Conformal assumption paths resample the signed backtest errors rather than drawing from the symmetric band. Per-period coverage scores only the 80% and 95% levels, whatever `interval` is. Rolling windows do not support events, `multiple_linear_regression` or `chronos_bolt` yet, and regressors only with `regression_arima`; `8ball validate` says so. The optimizer reruns the backtest for every candidate it evaluates, so keep `size / stride` small in optimized models. Hierarchy nodes show no coverage, because their intervals come from reconciled joint paths.

## Regression with ARIMA errors

Use `regression_arima` when a known driver (price, ad spend, temperature) explains the series but the leftovers are not independent: plain `multiple_linear_regression` assumes uncorrelated errors, so its intervals come out too narrow when the residuals drift (a Durbin–Watson statistic well below 2), while ARIMA alone ignores the driver. The method fits y = Xβ + u, where u is a seasonal ARIMA process, by exact maximum likelihood (statsmodels `SARIMAX` with `exog` and `simple_differencing`, checked in `oracles/gen_arima_xreg.py`). Without `--arima` the order is chosen automatically by the stepwise AICc search, with differencing decided on the regression residuals (as R `forecast::auto.arima(xreg=)`).

```csv file=driver-demand.csv
month,demand,price
2022-01-01,129.6,11.8
2022-02-01,117.9,13.7
2022-03-01,128.6,12.0
2022-04-01,136.3,10.7
2022-05-01,127.2,12.5
2022-06-01,138.2,10.4
2022-07-01,139.9,10.4
2022-08-01,122.3,12.8
2022-09-01,118.7,13.9
2022-10-01,126.8,12.6
2022-11-01,135.4,10.6
2022-12-01,123.9,12.1
2023-01-01,130.9,10.8
2023-02-01,135.7,10.1
2023-03-01,128.3,11.8
2023-04-01,127.5,12.1
2023-05-01,129.1,12.0
2023-06-01,128.7,11.8
2023-07-01,118.6,14.0
2023-08-01,122.9,13.4
2023-09-01,133.2,11.3
2023-10-01,131.1,11.2
2023-11-01,119.4,13.1
2023-12-01,117.3,13.4
2024-01-01,117.5,13.8
2024-02-01,138.5,10.0
2024-03-01,117.0,13.6
2024-04-01,114.9,13.9
2024-05-01,137.6,10.3
2024-06-01,119.5,13.1
2024-07-01,135.7,10.3
2024-08-01,116.1,13.9
2024-09-01,135.1,10.5
2024-10-01,133.5,10.4
2024-11-01,115.5,13.2
2024-12-01,122.3,12.2
```

```sh run
8ball forecast driver-demand.csv --value demand --regressor price --methods regression_arima --arima 1,0,0 --arima-constant --horizon 3
# => Regression with ARIMA(1,0,0) errors
```

The output gives the error model (coefficients, σ², log-likelihood, AICc) and one row per regressor with its coefficient, standard error, z statistic and normal p-value (`--json`: `forecast.regression_arima`). Compare it with the alternatives on a holdout: `--methods regression,arima,regression_arima --validation holdout:6` (the CLI calls `multiple_linear_regression` `regression`). In a model:

```yaml snippet
forecasts:
  demand_fc:
    series: demand
    horizon: 6
    methods: [regression_arima]
    regressors: [{ series: price }]
    arima: { order: [1, 0, 0], constant: true }   # omit for an automatic order
```

- Opt-in: never in the default method list, and it needs at least one `regressors` entry (`E012` otherwise). MCP `forecast_data` and Python `forecast` take `methods: ["regression_arima"]` with `regressors`; R `eb_forecast(..., methods = "regression_arima", regressor = "price")`.
- Future values of the regressors are forecast with each regressor's own best method, as for regression (lagged regressors use history for the first `lag` periods) and listed as `… forecast with …`. Forecast intervals do not include uncertainty in β, as in statsmodels. Missing future values are an error naming the regressor and period.
- It joins holdout and rolling-window backtests and learned ensembles; with rolling windows it is the only method that accepts regressors. Events are handled as for regression. Panels reject it until panels take per-series regressors.
- The desktop app has no coefficient table for it yet (planned with v9 e50).

### Worked example: price-driven demand

The `promo-price-demand` template plans six months of orders for a product whose monthly units follow its shelf price (synthetic data, 72 months from `scripts/gen_promo_price_demand.py`: true price effect −180 units per dollar, AR(1) shocks with φ = 0.75). The template's list price rises to 24.00, so demand must respond to a price the history has not seen; plain ARIMA cannot do that. Plain regression can, but its residuals have a Durbin–Watson statistic of 0.55 (positive autocorrelation: a month's shock is carried into the next ones), so it treats a six-month total as less uncertain than it is. Validate and run it, then repeat the backtest. The CLI compares all three methods on one 12-month holdout (regression is not available in rolling windows):

```sh run
8ball validate --strict templates/promo-price-demand.8ball.yaml
8ball run templates/promo-price-demand.8ball.yaml --seed 7
# => planned_units
8ball forecast templates/data/promo-price-demand.csv --value units --regressor price --methods regression,arima,regression_arima --horizon 6 --validation holdout:12
# => Standard regression
8ball forecast templates/data/promo-price-demand.csv --value units --regressor price --methods regression,arima,regression_arima --arima 1,0,0 --arima-constant --horizon 6 --validation holdout:12
# => Regression with ARIMA(1,0,0) errors
8ball forecast templates/data/promo-price-demand.csv --value units --regressor price --methods arima,regression_arima --horizon 6 --backtest-length 24 --stride 3
# => rolling windows: 8 origins
```

RMSE in units over six-month forecasts (lower is better):

| Validation | Regression | ARIMA | Regression with ARIMA errors |
|---|---|---|---|
| holdout 12, automatic orders | **294.1** | 321.2 | 322.8 |
| holdout 12, errors AR(1) (`--arima 1,0,0 --arima-constant`) | 294.1 | 473.7 | **293.3** |
| rolling windows 24/3 (8 origins), automatic orders | not allowed | 262.7¹ | **241.2** |
| rolling windows 24/3 (8 origins), AR(1) | not allowed | 406.6 | **220.7** |

¹ On macOS; 353.7 on Linux and 360.3 on Windows. The automatic ARIMA fits in these windows sit on or near the unit circle, where the platform's math library tips the result. Every other number in the table is the same on all three.

So `regression_arima` beats ARIMA wherever the driver matters, but it does **not** beat plain regression on the point forecast: with the automatic order it loses (the search chooses an over-fitted ARMA(5,0,1)(2,0,0)₁₂), and with the AR(1) order it ties (293.3 against 294.1 on one window, no real difference). The six-month error is dominated by how well the price itself is forecast, and a shock's half-life is about two months. What it changes is the uncertainty: the standard deviation of the six-month total is about 740 units against about 475 under plain regression (AR(1) errors alone give 706 from the fitted parameters), which decides how many units to order. Even so, the backtest shows its intervals are not wide enough: the 95% interval covered 80% of 45 held-out months. When you only need a point forecast, the simpler regression is as good; use `regression_arima` when the total or the interval matters.

8ball forecasts the price too (Holt-Winters: 23.04 for January to May, 19.60 for the June promotion), so the planned price enters the template by hand. Because the price is additive in the model, the effect of a different price plan is exact: demand moves by the price coefficient (−187.09, standard error 8.55) times the change in total price. The planned average price of 23.40 is 5.53 dollars of total price above the forecast, so demand drops 187.09 × 5.53 ≈ 1,035 units. The template samples the coefficient from its estimate and standard error, uncertainty that forecast intervals omit, and a test checks that the numbers it copies are the fitted ones.

## Intermittent demand

Series with many zero periods are classified (smooth, erratic, intermittent, lumpy) and, when intermittent or lumpy, also try Croston, SBA and TSB. Their simulated paths keep zero periods.

```sh run
8ball forecast templates/data/spare-parts.csv --horizon 3 --backtest-length 36 --measure mase
```

The `spare-parts` template feeds such a forecast into a stock decision.

## Learned ensembles and data quality

With at least six backtest folds, 8ball fits per-lead weights over the valid methods on earlier folds and keeps the ensemble only if it beats the best single method and equal weights on later folds. `learned_ensemble` reports the weights and why it was kept or dropped.

Every result lists `quality` findings found before fitting (missing or negative values, short history, too few seasonal cycles, regressor gaps). Panels skip series with blocking findings and say why.

## Forecast a hierarchy from data

Instead of supplying forecasts for every node, give the leaf data and the structure. 8ball sums leaf histories into every aggregate, forecasts each node, simulates joint paths and reconciles (MinT shrinkage by default):

```sh run
8ball forecast-hierarchy templates/data/shop-sales.csv --id store \
  --hierarchy templates/shop-hierarchy.csv --horizon 6
8ball forecast-hierarchy templates/data/region-product-sales.csv \
  --keys region,product --crossed --horizon 3      # grouped totals
```

- Structure: `--id` plus `--hierarchy` edges (JSON or `parent,child` CSV), or `--keys` (nested by default; `--crossed` for every key combination). Rows in the data for a tree's parent nodes are ignored, because aggregates are sums of leaves. Every leaf must cover the same periods.
- Joint paths: one-step in-sample residuals are resampled in blocks of up to `horizon` consecutive periods, at the **same historical dates for every node**. That keeps the correlation between series (and across leads) that the residuals show, so a total of positively correlated shops is appropriately wider than a sum of independent forecasts. The same time-aligned residuals give MinT its covariance.
- Intervals are quantiles of the reconciled joint paths. They come from in-sample residuals, not the backtest-calibrated conformal intervals of individual series.

In a model, a forecast can name a hierarchy node, and its reconciled paths back `from_forecast` assumptions:

```yaml snippet
forecasts:
  total_sales:
    series: shops            # data entry pointing at the long-format leaf file
    horizon: 6
    hierarchy: { id: store, edges: shop-hierarchy.csv, node: total, method: mint_shrink }
```

Add `non_negative: true` to the `hierarchy:` block (or `--non-negative`) to keep every reconciled forecast and path ≥ 0 (see [non-negative reconciliation](#other-reconciliation-methods)).

See the `shop-hierarchy-plan` template.

## Volatility forecasting (GARCH)

For a series of returns, ask for `garch`:

```sh run
8ball forecast templates/data/garch-returns.csv --methods garch --horizon 10
```

The result fits a constant mean with GARCH(1,1) volatility (normal shocks, maximum likelihood) and adds a `volatility` column: the forecast standard deviation for each period, moving from today's level toward the long-run level. A note gives ω, α, β, the next-period and long-run volatility, and the persistence α + β. Intervals and simulated paths follow the same recursion. GARCH is never chosen automatically, because its point forecast is only the mean. Estimates match the Python `arch` package to about 1e-4 (`oracles/gen_garch.py`).

In a model, use `forecasts: { vol: { series: r, horizon: 10, methods: [garch] } }` and back an assumption with `from_forecast: { forecast: vol, aggregate: sum }` to simulate, for example, a ten-day return with today's volatility. Not included: EGARCH/GJR, Student's t shocks, an ARMA mean.
