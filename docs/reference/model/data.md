# `data`

Tabular data: files (paths relative to the model file) or fetch-backed snapshots, with optional preparation steps and resampling. Forecasts, estimates and kernel densities read them by name.

## Fields

A map from a name to an entry of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `source` | string | required | Path relative to the model file (CSV, TSV, XLSX, ODS, JSON, Parquet, Arrow, SQLite, DuckDB). |
| `table` | string | optional | Optional table/sheet name for multi-table sources. |
| `time` | string | optional | Time column for time series. |
| `value` | string | optional | Value column for time series. |
| `fetch` | object | optional | Connector request this entry is fetched with, e.g. `{source: fred, series: CPIAUCSL}`. `source` is then the snapshot: `8ball data refresh` rewrites it (and its `<source>.meta.json`); runs only read it. |
| `max_age_days` | integer ≥ 0 | optional | Warn when the snapshot is older than this (default: twice the source's update cadence). |
| `units` | string | optional | Units of the values (overrides the connector's), e.g. `percent`. |
| `adjustment` | `unknown` \| `sa` \| `nsa` (nullable) | optional | Seasonal adjustment (overrides the connector's). |
| `currency` | string | optional | Currency of the values (overrides the connector's), e.g. `USD`. |
| `frequency` | string | optional | Observation frequency (overrides the connector's), e.g. `monthly`. |
| `resample` | `Resample` (nullable) | optional | Downsample the series to calendar periods when it is read (forecast series and regressors). |
| `prepare` | list of `PrepareStep` | optional | Preparation steps, applied in order after the file (or fetch snapshot) is read and before `resample`. The file itself is never changed. |

### `Resample`

Calendar downsampling of a dated series, e.g. `{to: monthly, how: mean}`. Weeks are labelled by their last day, months, quarters and years by their first day; periods without values are missing. Upsampling is refused.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `to` | `daily` \| `weekly` \| `monthly` \| `quarterly` \| `yearly` | required |  |
| `how` | `sum` \| `mean` \| `last` \| `first` \| `max` \| `min` | required |  |
| `week_end` | `mon` \| `tue` \| `wed` \| `thu` \| `fri` \| `sat` \| `sun` (nullable) | optional | Last day of a week (weekly only; default `sun`). |

### `PrepareStep`

One data preparation step, e.g. `{filter: {expr: units > 0}}` or `{select: [month, sales]}`. Expressions are 8ball formulas evaluated row by row over the columns (by name).

- `compute`: `compute` — New (or replaced) column `name` from a formula, e.g. `(price - cost) / price`. Results that are not finite numbers are missing.
- `recode`: `recode`
- `filter`: `filter`
- `sort`: `sort` — Stable sort by one or more columns; missing values last, numbers before text.
- `aggregate`: `aggregate` — One row per distinct combination of `by` (first-seen order; missing is a group of its own), with `columns: {out: {column, how}}`. Missing values are skipped.
- `pivot_wider`: `pivot_wider` — Long to wide: one column per distinct value of `names_from` holding `values_from`, one row per distinct `id`. Other columns are dropped.
- `pivot_longer`: `pivot_longer` — Wide to long: each of `columns` (default: every column not in `id`) becomes rows of `names_to` (the column name) and `values_to`, column by column.
- `rename`: `rename` — `{old: new}`.
- `select`: `select` — Keep these columns, in this order.
- `drop_missing`: `drop_missing` — Drop rows with a missing value in any of `columns` (default: any column).
- `fill_missing`: `fill_missing`

## Validation codes

| Code | Meaning |
|---|---|
| `E012` | An empty `source`, `week_end` without `to: weekly`, a malformed `prepare` step. |
| `E015` | A fetch-backed snapshot or its vintages do not exist yet (`8ball data refresh`), or `fetch` has no `source`. |
| `W006` | A series used by a forecast names no `value` column. |
| `W008` | A fetched snapshot is older than `max_age_days`. |
| `W009` | Snapshot metadata missing, unreadable or not matching the file. |

## Example

```yaml
schema: 8ball/v0
name: Data example
data:
  passengers:
    source: data/airline-passengers.csv
    time: month
    value: passengers
    resample: { to: quarterly, how: sum }
forecasts:
  demand: { series: passengers, horizon: 4 }
assumptions:
  next_quarter: { from_forecast: { forecast: demand, period: 1 } }
outputs:
  next_quarter: {}
```

See also: [data sources](../../data-sources.md), [preparing data](../../data-sources.md#preparing-data), [aligning frequencies](../../data-sources.md#aligning-frequencies).
