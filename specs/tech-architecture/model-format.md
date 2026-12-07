# Model format (`.8ball.yaml`, schema `8ball/v0`)

Models are human-readable YAML or JSON. Rust types in `eightball-model` generate the authoritative [JSON Schema](../../schema/8ball-v0.schema.json), also printed by `8ball schema`. Examples below are complete models; forecasting examples still require the referenced data file.

Panel grouping, expanding-window options and reconciliation requests belong to the standalone CLI/MCP/Python APIs, not new fields in this model schema. See the [forecast guide](../../docs/guide/forecast.md).

## Example (Futura Apartments-style)

```yaml
schema: 8ball/v0
name: Futura Apartments
description: Purchase decision for a 30-unit apartment complex.
units: { currency: USD }

settings:
  trials: 10000
  sampling: latin_hypercube   # monte_carlo | latin_hypercube | sobol
  seed: 999
  precision:                  # optional precision control
    confidence: 0.95
    targets:
      - { output: profit, stat: mean, relative_half_width: 0.01 }

inputs:                       # deterministic constants
  rent_per_unit: 500
  units: 30
  operating_cost: 15000

assumptions:                  # uncertain inputs
  units_rented:
    dist: { type: uniform_discrete, min: 20, max: units }
  rent_per_unit_actual:
    dist: { type: triangular, min: rent_per_unit - 50, mode: rent_per_unit, max: rent_per_unit + 50 }
  operating_cost_actual:
    dist: { type: normal, mean: operating_cost, sd: 1500 }
    truncate: { min: 0 }

correlations:
  method: iman_conover        # implemented: iman_conover | gaussian_copula | t_copula
  pairs:
    - [units_rented, rent_per_unit_actual, -0.6]

formulas:                     # Excel-compatible expressions over named nodes
  revenue: units_rented * rent_per_unit_actual
  profit: revenue - operating_cost_actual

outputs:
  profit:
    label: Net Profit
    format: currency
    certainty: { min: 0 }     # default certainty range shown in UI
    spec: { lsl: null, usl: null, target: null }   # process capability (optional)
    risk: { confidence: 0.95, tail: lower }        # tail risk: VaR and CVaR (optional)

decisions: {}                 # optimization decision variables (see below)
optimize: null

grid:                         # optional spreadsheet view mapping
  sheet: Model
  cells:
    B4: rent_per_unit
    B5: units_rented
    B8: profit

meta:
  created_by: human           # human | agent:<name>
  tags: [real-estate, template]
```

`clayton_copula` is an exchangeable copula: every pair among its assumptions must have the same coefficient, strictly between 0 and 1 (read as Spearman's ρ, like the other methods). It has lower-tail dependence (joint bad outcomes); use `gaussian_copula` or `t_copula` for other patterns.

### Tail risk (`outputs.*.risk`)

An output that declares `risk:` also reports Value at Risk and Conditional VaR (expected shortfall). Outputs without it are unchanged.

- `confidence` (default 0.95) must lie strictly between 0 and 1.
- `tail: lower` (default) treats low values as bad (profit, NPV); `tail: upper` treats high values as bad (cost, loss).
- Both numbers are in the output's own units, not a positive "loss". With `tail: lower` and 95%, VaR is the 5th percentile ("in 95% of cases the value is at least VaR") and CVaR is the mean of the worst 5% of trials. `tail: upper` mirrors this at the 95th percentile.
- VaR uses the same interpolated percentile as the rest of the statistics. CVaR averages the worst `floor((1 − confidence)(n − 1)) + 1` trials, the rule the `empyrical` library uses.

- Per-period outputs (see Timeline) also report **max drawdown**: for each trial, the largest fall from a running peak to a later period, as an absolute amount in the output's units (0 if the path never falls). The result gives its mean, P50, P95 and P99 across trials. Trials whose path contains an undefined value are excluded.

Result field: `risk: { confidence, tail, var, cvar, max_drawdown?: { mean, p50, p95, p99 } }`.

**In optimization.** `stat: cvar` works wherever a statistic is named: `optimize.objectives`, `optimize.requirements` and the decision table. It uses the confidence and tail of that output's `risk`, so the optimized number is the reported one; an output without `risk` gives `E011`. You choose the direction: with `tail: lower`, `maximize` it or require `op: ge`; with `tail: upper`, `minimize` it or require `op: le`. Two objectives such as `maximize mean` and `maximize cvar` return a Pareto front (a mean-CVaR efficient frontier). VaR itself is `stat: percentile`.

## Optimization example

```yaml
schema: 8ball/v0
name: Price and marketing
inputs:
  unit_cost: 20
assumptions:
  base_demand:
    dist: { type: triangular, min: 800, mode: 1200, max: 2000 }
decisions:
  price: { type: continuous, min: 25, max: 50, step: 5 }
  marketing: { type: integer, min: 0, max: 10 }
formulas:
  units_sold: base_demand + 50 * marketing - 10 * (price - 25)
  profit: (price - unit_cost) * units_sold - 1000 * marketing
outputs:
  profit: { format: currency, certainty: { min: 0 } }
optimize:
  objectives:
    - { maximize: { output: profit, stat: mean } }
    - { minimize: { output: profit, stat: std } }
  constraints:
    - "marketing * 1000 <= 8000"
  requirements:
    - { output: profit, stat: percentile, p: 0.05, op: ge, value: 0 }
    # - { output: profit, stat: cvar, op: ge, value: -2000 }   # needs `risk:` on the output
  algorithm: auto            # auto | cma_es | nsga2 | bayes
  trials_per_candidate: null # null/omitted = adaptive; otherwise an integer
  # max_candidates: 300      # total simulated candidates (shared by all islands)
  # islands: 4               # parallel CMA-ES populations (single objective); omitted = 1
```

Several objectives produce a Pareto result; a single objective produces a best solution. The demand equation above is illustrative, not an estimated price-response relationship.

## Forecast-backed assumption

```yaml
schema: 8ball/v0
name: Forecast-backed annual sales
data:
  sales_history: { source: data/sales.parquet, time: month, value: units }
forecasts:
  sales_fc:
    series: sales_history
    horizon: 12
    methods: auto            # or [holt_winters_multiplicative, sarima, chronos_bolt]
    validation: { kind: holdout, size: 12 }
    metric: rmse
assumptions:
  next_year_sales:
    from_forecast: { forecast: sales_fc, aggregate: sum }   # stochastic paths → MC samples
outputs:
  next_year_sales: {}
```

Model validation checks references and configuration; running this example also needs `data/sales.parquet` with `month`/`units` columns. `chronos_bolt` is opt-in and requires installed weights. Metrics are `rmse`, `mad`, `mape`, `mase`, `crps` and, on `v2`, `wape` and `smape`. Methods also include `croston`, `sba` and `tsb` for intermittent demand (see the `spare-parts` template). Model validation kinds are `holdout`, `simple_lead`, `weighted_lead`, legacy `rolling_origin`, and `rolling_windows` (expanding-window refits over the last `size` periods, optional `stride`; also measures interval coverage, see `docs/guide/forecast.md#check-interval-calibration`; `holdout` and `rolling_windows` also report the coverage of the sum and mean over each backtest window). On a FRED-backed series, `holdout` and `rolling_windows` take `vintages: true` to fit each window on the values published at its cut-off. A forecast's `events` (known periods) can also come from dated data entries with `events_from: <data entry>` (e.g. fetched holidays); both are described in `docs/data-sources.md`. Forecasts read only data entries, never decisions or other model nodes, so `optimize`, `frontier` (per point) and `decision-table` fit them once per seed and reuse the fits for every candidate.

A data entry's `prepare:` is an ordered list of steps applied to its table after the file (or fetch snapshot) is read and before `resample`: `compute {name, expr}`, `recode {column, name?, map | bins + labels, default?}`, `filter {expr}` or `filter {column, equals | in | not_in}`, `sort {by, descending?}`, `aggregate {by, columns: {out: {column, how}}}`, `pivot_wider {id, names_from, values_from}`, `pivot_longer {id, columns?, names_to, values_to}`, `rename {old: new}`, `select [cols]`, `drop_missing {columns?}`, `fill_missing {column, value | method}`. Expressions are formulas evaluated row by row over the columns. Each step's form is checked by validation (`E012` at `data.<name>.prepare[i]`); columns are checked when the data is read, and errors name the step and column. Not with `vintages: true`. Semantics and pandas equivalents: `docs/data-sources.md#preparing-data`.

A data entry can be downsampled when its series is read with `resample: { to: daily|weekly|monthly|quarterly|yearly, how: sum|mean|last|first|max|min, week_end: mon|…|sun }` (`week_end` only with `to: weekly`, default `sun`). Weeks are labelled by their last day, months, quarters and years by their first day (`YYYY-MM-DD`); periods without values are missing, never zero; upsampling is refused. It applies to forecast series and regressors (not to hierarchies, `events_from` or `vintages`, which are rejected or unaffected). A regressor (`regressors: [{ series, lag }]`) whose dated rows differ from the series' is aligned by an as-of join: each period takes the latest regressor value dated on or before it; regressors with the same labels, labels starting with the series', the same row count (warning `W012` when the dates differ), or without a time column, are used row for row as before. Validation warns `W010` when a forecast's series and regressor have different known units or seasonal adjustment (data entry fields, else snapshot metadata) and `W011` when a regressor is coarser than the series without `resample:`. Details and pandas equivalents: `docs/data-sources.md#aligning-frequencies`.

```yaml
schema: 8ball/v0
name: Monthly sales with CPI
data:
  sales: { source: data/daily-sales.csv, time: date, value: units, resample: { to: monthly, how: sum } }
  cpi:   { source: data/cpi.csv, time: date, value: cpi, fetch: { source: fred, series: CPIAUCSL } }
forecasts:
  sales_fc: { series: sales, horizon: 12, regressors: [{ series: cpi }] }   # cpi joined by date
assumptions:
  next_year_sales: { from_forecast: { forecast: sales_fc, aggregate: sum } }
outputs:
  next_year_sales: {}
```

## Distributions from data and mixtures

Besides the Crystal Ball gallery (`normal`, `triangular`, …, `metalog`, `custom`), `dist` takes:

```yaml
assumptions:
  r: { dist: { type: johnson_su, gamma: -0.8, delta: 1.4, xi: 2.2, lambda: 1.4 } }       # SciPy johnsonsu(a, b, loc, scale)
  d: { dist: { type: kde, data: delays, bandwidth: silverman } }                     # or values: [..]; bandwidth scott (default) | silverman | kernel sd
  m: { dist: { type: mixture, components: [ { weight: 3, dist: { type: normal, mean: 10, sd: 2 } }, { weight: 1, dist: { type: uniform, min: 20, max: 30 } } ] } }
```

A kernel density reads exactly one of `data` (a data entry's `value` column after `resample`, `E012` if unknown) or `values` (at least 2); a numeric bandwidth is the kernel's standard deviation in data units (> 0); more than 5,000 values warn `W013`. Mixture weights are normalized (each ≥ 0, total > 0); components are any non-mixture distribution and may use expressions. Problems are `E005`. Details: `docs/guide/build-a-model.md#johnson-su-kernel-density-and-mixtures`.

## Estimate-backed assumptions (`estimates:` and `from_estimate`)

```yaml
data:
  sales:    { source: data/beauty-mascara-weekly-sales.csv, time: week }
  holidays: { source: data/us-retail-holidays.csv, time: date }
estimates:
  mascara:  { kind: elasticity, data: sales, units: units, price: price, promotion: promotion, seasonality: month, holidays: holidays }
  promo:    { kind: lift, data: sales, units: units, promotion: promotion, seasonality: month, dip_periods: 2 }
assumptions:
  price_elasticity: { from_estimate: { estimate: mascara, parameter: elasticity } }          # Normal(estimate, SE)
  promo_lift:       { from_estimate: { estimate: promo, parameter: average_lift, dist: t } }  # t(estimate, SE, df)
```

An estimate runs on its data entry's table (after `prepare`; `resample` does not apply) every time the model runs, offline and deterministically, so `8ball data refresh` of a fetch-backed entry re-estimates on the new snapshot. Rows are periods in time order; rows with a missing value in a used column are dropped. `kind: elasticity` is OLS of ln(`units`) on ln(`price`) (`elasticity`, term `log_price`) and, when given, the `promotion` flag (non-zero = promoted, term `promotion`), the `depth` column (`depth`), `seasonality: month | week` dummies (`month[T.02]`, ISO `week[T.02]`, …) and `holidays` (a data entry of dates, as `events_from`: term `holiday` = 1 in periods that contain one); units and prices must be positive. `kind: lift` fits a baseline (OLS of `units` on a linear `trend` (default on), seasonality and holidays) to the periods that are neither promoted nor within `dip_periods` after a promotion; each run of promoted periods is a promotion with lift = units / baseline − 1, and the `dip_periods` after it give its post-promotion dip; `average_lift` and `average_dip` are means over promotions with t intervals. `from_estimate` draws `parameter` (`elasticity` or any coefficient term for elasticity; `average_lift`, `average_dip` for lift) from Normal(estimate, standard error) (`dist: normal`, default) or Student t with the residual (elasticity) or promotions − 1 (lift) degrees of freedom (`dist: t`); `truncate`, correlations and `per_period` apply as for `dist`. Validation: an unknown estimate, data or holidays entry, a missing `price` (elasticity) or `promotion` (lift), a field of the other kind, or a lift parameter other than the two is `E012`; `dist` together with `from_estimate` is `E006`. Details: `docs/guide/analyse.md#price-elasticity-and-promotion-lift`.

## Timeline (multi-period models)

```yaml
schema: 8ball/v0
name: Five-period cash flow
timeline: { periods: 5, start: 2027 }      # alternatively supply five explicit labels
assumptions:
  growth: { dist: { type: normal, mean: 0.3, sd: 0.08 }, per_period: true }   # fresh draw each period
  churn:  { dist: { type: beta_pert, min: 0.05, mode: 0.08, max: 0.15 } }       # one draw per trial
formulas:
  arr: PREV(arr, 10) * (1 + growth - churn)   # PREV(name, initial): previous period's value
  margin: IF(PERIOD() >= 8, 0.35, -0.1 + 0.06 * PERIOD()) # PERIOD(): 1-based
  fcf: arr * margin
  ev: NPV(0.10, fcf)                          # inside aggregates a per-period name is the whole row
outputs:
  fcf: {}
  ev: { format: currency }
```

Rules:
- A formula is **per-period** if it uses a per-period name element-wise, or uses `PREV` / `PERIOD`. It is evaluated once per period.
- Inside aggregates (SUM, AVERAGE, MIN, MAX, PRODUCT, COUNT, MEDIAN, SUMPRODUCT, NPV, IRR, INDEX), a per-period name means **the whole row**, as with a spreadsheet range. Such formulas are evaluated after the period loop. To take an element-wise maximum inside a per-period formula, write `IF(x > 0, x, 0)` rather than `MAX(x, 0)`.
- A per-period formula cannot aggregate whole per-period rows (`share: r / SUM(r)` is error E025). Move the aggregate into its own formula; per-period formulas can't read it, because it depends on future periods.
- Per-period outputs report statistics for every period (fan chart). The headline statistics and the sensitivity analysis use the final period, and per-period assumptions enter sensitivity as their mean over periods.
- `correlations` may pair two per-period names (`per_period` assumptions or processes): their shocks are correlated within every period, independently across periods (no serial correlation), using the model's correlation `method`. For a process the correlated shock is the diffusion shock z, not the jumps. Pairing a per-period name with a one-draw assumption is an error.
- Not yet supported: Sobol attribution for per-period assumptions.

### Process assumptions (`process:`)

An assumption can be a stochastic process instead of a distribution. It needs a timeline and takes one value per period, so it behaves like any per-period name in formulas. Set exactly one of `dist`, `from_forecast`, `from_estimate` or `process`; `truncate` does not apply.

```yaml
timeline: { periods: 12 }
assumptions:
  price: { process: { type: gbm, start: 100, drift: 0.01, volatility: 0.05 } }
  rate:  { process: { type: mean_reverting, start: 0.03, mean: 0.04, speed: 0.2, volatility: 0.002 } }
  stock: { process: { type: jump_diffusion, start: 50, drift: 0.005, volatility: 0.05, jump_rate: 0.1, jump_mean: -0.2, jump_sd: 0.1 } }
```

| `type` | Step from x to x′ with a standard normal shock z |
|---|---|
| `gbm` | x′ = x · exp(drift − volatility²/2 + volatility·z) |
| `mean_reverting` | x′ = mean + (x − mean)·e^(−speed) + volatility·√((1 − e^(−2·speed))/(2·speed))·z (exact Ornstein–Uhlenbeck) |
| `jump_diffusion` | x′ = x · exp(drift − volatility²/2 − jump_rate·k + volatility·z + J): J is the sum of N ~ Poisson(jump_rate) jumps, each Normal(jump_mean, jump_sd), and k = e^(jump_mean + jump_sd²/2) − 1 (Merton) |

- **Parameters are per period**: one period is one step. With monthly periods and annual figures, use drift ≈ annual/12 and volatility ≈ annual/√12. Parameters may be expressions, like distribution parameters.
- `drift` is the expected growth rate: E[x_t] = start·e^(drift·t) for `gbm` and `jump_diffusion`.
- Period 1 is one step after `start` (the `PREV(x, start)` convention).
- The diffusion shock uses the model's sampling method each period; jump counts and sizes use independent Monte Carlo streams.
- Checks: `start` > 0 for the multiplicative types, `volatility`, `jump_rate`, `jump_sd` ≥ 0 and `speed` > 0 (`E005`); no timeline is `E014`.

## Decision tree (`decision_tree`)

A model may hold one decision tree. `8ball tree MODEL` (MCP `decision_tree`, Python `Model.decision_tree()`, desktop Decisions → Tree) rolls it back.

```yaml
decision_tree:
  root: plan                    # first node
  criterion: expected_value     # or { certainty_equivalent: { risk_tolerance: 1000 } } or { cvar: { alpha: 0.1 } }
  nodes:
    plan:
      decision:
        options: { test market first: test, launch now: market, license: licensed }   # label: child
    market:
      chance:
        branches:
          - { p: 0.3, child: strong }
          - { p: prior_moderate, child: moderate }   # numbers or expressions
          - { p: 1 - 0.3 - prior_moderate, child: weak }
    strong: { end: { payoff: profit_strong } }        # an expression over model nodes
    moderate: { end: { payoff: 300 } }
    weak: { end: { payoff: -800 } }
    licensed: { end: { payoff: 150 } }
    test: …
```

- **Nodes.** `decision` (options: label → child node), `chance` (branches: probability `p` and `child`), `end` (`payoff`). A node may be the child of several nodes (shared end nodes); the graph must be acyclic and every node reachable from `root`. Payoffs are maximized (write costs as negative payoffs).
- **Criterion.** `expected_value` (default); `certainty_equivalent` with exponential utility u(x) = −exp(−x/R) and `risk_tolerance` R > 0, so a node's value is −R ln E[exp(−X/R)]; `cvar` with `alpha` in (0, 1], the mean of the worst `alpha` probability mass of the node's payoff distribution (the boundary outcome counted in part; `alpha: 1` is the mean). Each decision node takes the option with the best value (the first of equal ones); a chance node's value is the criterion over the mixture of its branches' payoff distributions under their best choices. For CVaR this rolled-back policy is not always the policy with the best overall CVaR, because CVaR is not time-consistent.
- **Expressions.** `p` and `payoff` are numbers or formulas over the model's names, compiled like formulas (`E020`–`E025` at `decision_tree.nodes.<name>.end.payoff` or `….chance.branches.<i>.p`). They are simulated with the model (the run's `trials`, `seed`, sampling and decisions; a per-period value enters as its final period). An expression with the same value in every trial is a constant; a tree without varying expressions is solved exactly. Otherwise a **probability enters as its simulated mean** and a **payoff enters trial by trial**: the criterion is taken over the simulated distribution (with `expected_value` only the payoff means matter). The result's `std_error` is the Monte Carlo standard error of the root value under the optimal policy, from the per-trial contributions (delta method for the certainty equivalent, the Rockafellar–Uryasev form for CVaR); it covers payoff sampling, and each simulated expression is listed with its mean and standard error. A payoff that is not a number in some trial is an error.
- **Checks.** Unknown root or child, an empty decision or chance node, a cycle, an unreachable node, a non-finite payoff, `risk_tolerance` ≤ 0 or `alpha` outside (0, 1] are `E017`. A probability outside [0, 1], or a chance node whose probabilities do not sum to 1 within 1e-9, is `E018` (checked on numbers when validating and on simulated means when rolling back). Formula names used only by the tree count as used (no `W101`/`W102`), and a model with a tree needs no outputs (no `W001`).
- **Result.** `value` and `expected_value` of the root, `policy` (best option of every decision node, on and off the optimal path), every node's `value`, `expected_value`, `probability` of being reached under the optimal policy (summed over paths), `optimal_path`, `best`, and the values of its options or branches.
- **Sensitivity.** For each branch probability (the first branch only of a two-branch node), the probability is swept over [0, 1] with its siblings rescaled in proportion (equal shares when they are all 0). `break_even` lists where the policy — the best options at the decision nodes it reaches — changes, located to about 1e-12 by bisection from a 0.01 grid, with the root value there and each changed choice; `stable_from`/`stable_to` bound the range around the current probability with the same policy.
- **EVPI.** For each chance node: the criterion value when its outcome is known before the first decision (each outcome's tree rolled back with that branch certain, mixed with the outcome probabilities) minus the optimal value. `overall` reveals every chance node at once, taking them as independent of each other; it is skipped beyond 1,024 outcome combinations. When several nodes model the same uncertainty (the market before and after a test), their independent combination overstates the value of knowing that one uncertainty: read the per-node values, or model the shared uncertainty as one chance node first.

## Formula language

- Excel-like syntax and supported function names include SUM, IF, MAX, MIN, NPV, IRR, PMT, ROUND, LN, EXP, ABS, AND/OR, INDEX, CHOOSE, VLOOKUP, HLOOKUP, NORMSDIST, NORM.S.DIST, STDEV, STDEV.S, STDEV.P, SUMIF, SUMIFS, COUNTIF, COUNTIFS, AVERAGEIFS, MINIFS, MAXIFS, MATCH, IFNA, NA, YEAR, MONTH, DAY, DATE, EDATE, EOMONTH, DAYS, WEEKDAY and NETWORKDAYS (the full list and semantics: `docs/guide/build-a-model.md#spreadsheet-functions`). Timeline rows use `PREV`, `PERIOD` and whole-row aggregation as above; arbitrary `cashflow[t]` indexing is not documented as supported syntax.
- `NORMSDIST(z)` and `NORM.S.DIST(z, TRUE)` are the standard normal CDF, `NORM.S.DIST(z, FALSE)` its density. `STDEV` and `STDEV.S` are the sample standard deviation (n − 1; one value gives NaN, Excel's #DIV/0!) and `STDEV.P` the population one, over all their arguments and lists like SUM.
- **Ranges in aggregates.** The list functions (SUM, PRODUCT, AVERAGE, MIN, MAX, COUNT, MEDIAN, SUMPRODUCT, STDEV, STDEV.S, STDEV.P, IRR, NPV's values, NETWORKDAYS' holidays) take a list or a table input (cells row-major; a table naming nodes is read per trial) as a range: the same result, bit for bit, as the cells listed one by one. The Excel importer writes an aggregate's range as a one-row table of node references, one input per distinct range, shared by its readers (e33).
- **Conditional aggregates.** `SUMIF(range, criterion, [sum_range])`, `SUMIFS(sum_range, range1, criterion1, …)`, `COUNTIF`, `COUNTIFS`, `AVERAGEIFS`, `MINIFS`, `MAXIFS` take ranges that name a list, a table (cells row-major) or a per-period value, all with the same number of cells (`E024` when known). A criterion is a number or expression (equals), `"<op><number>"` or `"<op>" & expression` (the value rounded to 15 significant digits, as Excel's number-to-text); other text is `E024`. Numbers are equal within a relative 2⁻⁴⁸ (LibreOffice's comparison); NaN in a range matches only `<>`; nothing selected gives 0 (AVERAGEIFS: NaN).
- **Text (e34).** A formula's value is a number or text in every trial, inferred at compile time. Text comes from literals, `&`/`CONCATENATE`, `LEFT`/`RIGHT`/`MID`/`UPPER`/`LOWER`/`TRIM`, `TEXT(number, format)` with a constant format (`0`, `0.0…`, `#,##0`, `#,##0.0…`, `0%`, `0.0…%`, `General`, `@`; else `E023`), text inputs and `IF`/`IFS`/`CHOOSE`/`IFERROR`/`IFNA` whose branches are all text. `LEN`, `VALUE` and `=`/`<>` (case-insensitive) give numbers. Mixing kinds is `E028`; text cannot be per period, a distribution parameter or a decision. Per trial a text value is an id into the value's own category table (an error, Excel's #VALUE!, is its own id); a text output's result has `summary: null` and `text.categories` (`value`, `count`, `share` of the valid trials, by count then value), and its `outputs_sha256` hashes the per-trial strings (length-prefixed UTF-8, an error as length 2⁶⁴−1).
- **MATCH and INDEX.** `MATCH(key, range, [type])` on a list or one-line table (type 0 first equal, 1 last ≤ on an ascending range, -1 last ≥ on a descending one; constant ranges checked for order, `E024`); `INDEX(table, row, column)` and `INDEX(list or one-line table, k)`; not found or outside → NaN. `IFNA(value, fallback)` catches NaN.
- **Dates** are Excel 1900-system serial numbers (serial 60 = 1900-02-29, serial 0 = 1900-01-00, up to 9999-12-31; fractions dropped; outside → NaN). `DATE` carries months and days over and maps years 0–1899 to 1900–3799; `EDATE` clips to the month's end; `DAYS(end, start)` is `end − start`; `WEEKDAY` types 1, 2, 3, 11–17; `NETWORKDAYS(start, end, [holidays list])` counts Monday–Friday inclusive less distinct holidays.
- **Lookup tables.** An input written as a list of rows is a table: every row the same length, all numbers finite (else `E016`). It can be the table argument of `VLOOKUP(key, table, column, [approximate])` and `HLOOKUP(key, table, row, [approximate])` (and the range of INDEX, MATCH and the conditional aggregates), which follow Excel on numeric keys. The key is looked up in the first column (VLOOKUP) or first row (HLOOKUP) and the value comes from `column`/`row` (1-based, truncated to an integer). With approximate match (`TRUE`, non-zero or omitted) the result is the row of the last key ≤ the lookup value, so of equal keys the last one wins; with exact match (`FALSE` or `0`) it is the first key equal to it. A lookup value below the first key, an exact miss or an index outside the table gives NaN (Excel's #N/A, #REF!). Approximate match needs the key column/row sorted ascending, so unless the 4th argument is a literal `FALSE`/`0`, an unsorted table is error `E024`: Excel's binary search returns an arbitrary row on unsorted keys, which 8ball does not imitate. A constant `column`/`row` outside the table is also `E024`. Keys and indexes may vary per trial.

  ```yaml
  inputs:
    spread_by_coverage:      # interest coverage → default spread
      - [-100000, 0.12]
      - [0.5, 0.06]
      - [2, 0.03]
      - [5, 0.01]
  formulas:
    spread: VLOOKUP(coverage, spread_by_coverage, 2)
  ```

  A table cell can also be the name of a formula, input, assumption or decision (a number-valued node): the table is then read per trial, as a spreadsheet table holding formulas is (the Excel importer writes such tables). An unknown name is `E021`, a list, table or text name `E024`; a cell cannot name a per-period value (`E025`). The order of its keys is not checked: with approximate match an unsorted key column gives an arbitrary row, as in Excel. A table whose cells are all numbers is the constant table above.

  ```yaml
  inputs:
    spread_by_coverage:      # the spreads move with the risk-free rate
      - [-100000, distressed_spread]
      - [2, bb_spread]
      - [5, a_spread]
  ```
- **Circular references.** Formulas that read each other (directly or through other formulas, or a formula that reads itself) are error `E022` unless the model turns on iterative calculation, with Excel's names and defaults:

  ```yaml
  settings:
    iteration: { max_iterations: 100, max_change: 0.001 }   # `iteration: {}` takes these defaults
    # iteration: { initial: { interest: 41.2, coverage: 3.1 } }   # optional start values
  formulas:
    interest: debt * cost_of_debt
    coverage: IF(interest > 0, ebit / interest, 100)
    cost_of_debt: riskfree + VLOOKUP(coverage, spread_by_coverage, 2)
  ```

  Each cycle is solved per trial like Excel's iteration: its members start at their `initial` value (a map of formula names to numbers, default 0; the Excel importer fills it from the workbook's last calculated values, as Excel iterates from them) and are evaluated in name order, each reading the newest values (Gauss–Seidel); the trial stops at the first sweep in which no member changes by more than `max_change`, or after `max_iterations` sweeps. A trial's result does not depend on the other trials. Trials that do not converge keep the last sweep's values and are counted in a run warning naming the cycle. `8ball validate` lists each iterated cycle as a note (`info`, `I101`). A cycle through an assumption's distribution parameter, or one evaluated per period on a timeline, is `E022` even with iteration on. Checks: `max_iterations` ≥ 1, `max_change` finite and ≥ 0, and each `initial` key a formula with a finite value (`E009`); `initial` values of formulas not on a cycle are not used. Where a cycle has several fixed points (a rating lookup inside the loop), the one reached from the start values is returned, which can differ from a workbook that iterated from other values; starting from a cycle's last values also avoids a NaN that a start at 0 can cause (for example the logarithm of 0).
- Write formulas in YAML block style (`name: expr` on its own line). Inside a flow mapping `{ a: IF(x, 1, 0) }` the commas split the value, so quote it: `{ a: "IF(x, 1, 0)" }`.
- Names, not cell addresses, are canonical; the grid maps cells ↔ names.
- Statically typed (number, bool, text, vector, table); errors surfaced by the linter.

## Scenarios (`scenarios`)

Named variants of the model, kept in the same file as overrides of the base model:

```yaml
scenarios:
  downturn:                                  # any non-empty name except `base`
    description: Occupancy falls and costs rise
    inputs:                                  # existing inputs → new values (any input value)
      rent_per_unit: 480
    assumptions:                             # existing assumptions → override
      units_rented:
        dist: { type: uniform_discrete, min: 25, max: 35 }   # replaces how it is drawn
      operating_costs:
        params: { mean: 16000 }              # these parameters; the others keep their values
```

- **Applying a scenario** is a plain edit: the base model with the overrides written in and no `scenarios` section (`eightball_model::scenario::apply`). `dist` replaces the assumption's `dist`, `from_forecast`, `from_estimate` or `process`; `params` sets parameters (numbers or expressions) of its distribution, else of its process, and with `dist` of the new distribution; `truncate`, `per_period`, labels and correlations are kept. Formulas, decisions, settings and correlations cannot be overridden.
- **Common random numbers.** Overrides never add, remove or reorder assumptions, and every assumption draws from a stream keyed by its name (per-period draws by `name@period`, process jumps by `name@period/jumps`; its Sobol dimension is its position), so with the same seed, trials and sampling a scenario uses the base run's random numbers. A scenario's results are bit-identical to the model edited by hand; the base model's to the model without `scenarios`.
- **Runs.** `8ball run MODEL --scenario NAME` (and `report --scenario`) runs one scenario; its receipt adds `"scenario": "NAME"` and `model_sha256` is the scenario model's, which `8ball replay` re-applies. `8ball scenarios MODEL` runs the base and every scenario with one seed (drawn once when neither the model nor `--seed` sets it) and compares them as `8ball compare` does, the base first.
- **Checks.** `E026`: an empty scenario name or `base` (case-insensitive; it labels the base run), an override of a name that is not an input (`inputs`) or assumption (`assumptions`), and an unknown scenario name in `--scenario` or a tool call. `E027`: an override with neither `dist` nor `params`, a parameter the distribution or process does not have, or `params` on an assumption without parameters (mixtures, kernel densities, metalogs, custom distributions, `from_forecast`, `from_estimate`; replace it with `dist`). A scenario whose model has an error the base model has not (e.g. `params: { sd: -1 }`) reports it with its own code at `scenarios.<name>.<path>`. Changing an input to a value of another kind (a number to a table) is caught when the scenario's formulas compile at run time.

## Run receipt

`8ball run MODEL --out DIRECTORY` writes `receipt.json`, `results.json` and `trials.csv`. JSON run responses also include `receipt`; no default `runs/<id>` directory is implied. The following fields come from a 16-trial seeded Futura run; IDs, hashes, times and platform details vary by run:

```json
{
  "run_id": "b598406a64c7087b",
  "model_sha256": "ab3bfa86685801ec3b3fab9e2d8c6391463e1edefc265a69c4cff801a28e0e6c",
  "engine": "8ball",
  "engine_version": "1.0.0-rc.1",
  "platform": "aarch64-macos",
  "rng": "philox4x32-10",
  "seed": 1,
  "sampling": "monte_carlo",
  "lhs_block": 1000,
  "block_size": 4096,
  "sensitivity_trials": 16,
  "trials_requested": 16,
  "trials_run": 16,
  "stop_reason": "trials_reached",
  "decisions": {},
  "started_at_unix_ms": 1793331223531,
  "duration_ms": 13,
  "outputs_sha256": {
    "profit": "1b61c7ce5331729e4ad0b6ed57d2b7e0ca66c698e7338c999a0ae79c1744bcc8"
  }
}
```

## Open questions

- Multi-file models (shared libraries of assumptions)? Proposed: `imports:` later.
- A forecast with `hierarchy: {node, id + edges | keys (+ crossed), method, level}` reads long-format leaf data, forecasts every level and returns the reconciled joint paths of `node` to `from_forecast` (see the `shop-hierarchy-plan` template).
