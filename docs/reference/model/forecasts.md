# `forecasts`

Time-series forecasts of a data entry. `from_forecast` assumptions sample their paths.

## Fields

A map from a name to an entry of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `series` | string | required | Name of a `data` entry. |
| `horizon` | integer ≥ 0 | required |  |
| `methods` | `MethodSelection` | default `"auto"` |  |
| `validation` | `Validation` (nullable) | optional |  |
| `metric` | `rmse` \| `mad` \| `mape` \| `mase` \| `crps` \| `wape` \| `smape` | default `"rmse"` |  |
| `interval` | number | optional | Prediction interval coverage, e.g. 0.9. |
| `arima` | `ArimaOrder` (nullable) | optional | Fixed ARIMA orders, or how automatic order selection searches (default: automatic, exact search). |
| `regressors` | list of `RegressorSpec` | optional | Independent variables for multiple linear regression or regression with ARIMA errors (Predictor's X's). Each is forecast with its own best method; the regression competes with the other methods. |
| `regression` | `RegressionSettings` (nullable) | optional |  |
| `events` | list of `EventSpec` | optional | Known events (promotions, strikes, holidays): excluded from fitting, and their average effect added back where they recur in the forecast. |
| `events_from` | `EventsFrom` (nullable) | optional | Data entries (with a `time` column) whose dated rows are event occurrences, e.g. fetched holidays: one event per entry, named after it, in the period that contains each date (daily data: that date). Rows with a value of 0 and dates outside the history and horizon are ignored; several dates in one period are one occurrence. |
| `hierarchy` | `HierarchySpec` (nullable) | optional | Forecast one node of a hierarchy built from long-format leaf data: every level is forecast, joint paths are simulated and reconciled, and this node's paths are used. |
| `chronos_model` | `chronos-bolt-tiny` \| `chronos-bolt-small` \| `chronos-2-small` (nullable) | optional | Foundation model run for `chronos_bolt` (default `chronos-bolt-tiny`). `chronos-2-small` takes `regressors` as known-future covariates: the data rows after the last value of `series` must give their values for the whole horizon (at most 672). |

### `MethodSelection`

- : 
- : 

### `Validation`

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `kind` | `holdout` \| `simple_lead` \| `weighted_lead` \| `rolling_origin` \| `rolling_windows` | required |  |
| `size` | integer ≥ 0 | required | Periods held out (`rolling_windows`: the backtest length). |
| `stride` | integer ≥ 0 | optional | `rolling_windows` only: periods between forecast origins (default 1). |
| `vintages` | boolean | optional | `holdout` and `rolling_windows` on a FRED-backed series: fit each window on the values as published on its cut-off date (ALFRED vintages, fetched by `8ball data refresh`) instead of today's revised values. |

### `ArimaOrder`

ARIMA(p,d,q)(P,D,Q) orders (the seasonal period comes from the data), or without `order` the automatic search mode.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `order` | list of integer ≥ 0 | optional | `[p, d, q]`; omit to choose orders automatically. |
| `seasonal` | list of integer ≥ 0 | default `[0, 0, 0]` | `[P, D, Q]` (default none). |
| `constant` | boolean | default `false` | Mean (no differencing) or drift (one difference) term. |
| `search` | `exact` \| `fast` | optional | Automatic selection only (without `order`). |

### `RegressorSpec`

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `series` | string | required | Name of a `data` entry: used row for row when its labels are the dependent series' (or either has no time column), else joined by date (latest value on or before each period). |
| `lag` | integer ≥ 0 | optional | Periods by which this variable leads the dependent one. |

### `RegressionSettings`

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `selection` | `standard` \| `forward` \| `iterative` | default `"standard"` |  |
| `constant` | boolean | default `true` | Include an intercept (default true). |

### `EventSpec`

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `name` | string | required |  |
| `start` | `PeriodRef` | required | First (or only) occurrence. |
| `duration` | integer ≥ 0 | optional | Periods one occurrence lasts (default 1). |
| `every` | integer ≥ 0 | optional | Repeat every this many periods (into the forecast too). |
| `dates` | list of `PeriodRef` | optional | Further occurrences at irregular times (may be in the forecast horizon). |

### `EventsFrom`

One data entry name or a list.

- : 
- : 

### `HierarchySpec`

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `node` | string | required | Node whose reconciled paths back the assumption (e.g. `total`, `north`, `region=north`). |
| `id` | string | optional | Leaf id column; used with `edges`. |
| `edges` | `HierarchyEdges` (nullable) | optional | Parent/child edges: inline `[{parent, child}]` or a JSON/CSV file relative to the model. |
| `keys` | list of string | optional | Key columns that identify a leaf (instead of `id` + `edges`). |
| `crossed` | boolean | optional | With `keys`: aggregate every key combination (grouped) instead of nesting them. |
| `method` | `bottom_up` \| `top_down` \| `middle_out` \| `ols` \| `wls_struct` \| `wls_var` \| `mint_shrink` | default `"mint_shrink"` |  |
| `level` | integer ≥ 0 | optional | Middle-out anchor depth. |
| `non_negative` | boolean | optional | Constrain reconciled forecasts and paths to be ≥ 0 (demand, counts). |

## Validation codes

| Code | Meaning |
|---|---|
| `E012` | Unknown series or regressor, `horizon` 0, an `interval` outside (0, 1), an empty method list, ARIMA `search` with a fixed `order`, `multiple_linear_regression` or `regression_arima` without regressors, invalid validation, events or hierarchy settings, `chronos_model` without `chronos_bolt`. |
| `W006` | The series names no `value` column. |
| `W010` | Series and regressor have different units or seasonal adjustment. |
| `W011` | A regressor is coarser than the series and has no `resample`. |
| `W012` | A regressor with the same row count but different dates is used row for row. |

## Example

```yaml
schema: 8ball/v0
name: Forecasts example
data:
  passengers: { source: data/airline-passengers.csv, time: month, value: passengers }
forecasts:
  demand:
    series: passengers
    horizon: 12
    validation: { kind: holdout, size: 12 }
assumptions:
  next_year: { from_forecast: { forecast: demand, aggregate: sum } }
outputs:
  next_year: {}
```

See also: [forecast](../../guide/forecast.md), [forecast-backed assumption](../../../specs/tech-architecture/model-format.md#forecast-backed-assumption).
