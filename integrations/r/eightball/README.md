# eightball (R)

Run [8ball](https://github.com/DrOctogon/8ball) models, optimizations and forecasts from R.
The package drives the local `8ball` command line program through its `--json` output and
returns lists and data frames. Nothing is reimplemented in R and nothing leaves your machine.

## Install

1. Install or build the `8ball` CLI (see [INSTALL.md](../../../INSTALL.md)).
2. Install the package from a checkout (imports only `jsonlite`):

```sh
R CMD INSTALL integrations/r/eightball
```

The binary is found through `options(eightball.bin = "/path/to/8ball")`, then the
`EIGHTBALL_BIN` environment variable, then the `PATH`. Without it, every call stops with an
error saying so.

## Use

```r
library(eightball)
options(eightball.templates = "~/8ball/templates")  # the CLI has no template command

model <- eb_template("futura-apartments")            # copies the model (and data/) to tempdir()
r <- eb_run(model, trials = 10000, seed = 1)
r$outputs[, c("name", "mean", "p5", "p95", "certainty")]   # certainty of profit ≈ 0.90

eb_validate(model)$ok
eb_report(model, "futura.html", seed = 1)
eb_optimize(eb_template("inventory-order"), seed = 1)$best
eb_forecast("~/8ball/templates/data/store-sales.csv", horizon = 6, id = "store")
eb_forecast(c(112, 118, 132, 129, 121, 135, 148, 148), horizon = 3)
```

| Function | CLI | Returns |
|---|---|---|
| `eb_run(model, trials, seed, sampling, decisions, scenario, ...)` | `run` | `outputs` and `assumptions` data frames (summary, P0–P100, certainty, VaR/CVaR), `text` (text outputs' category frequencies: `name`, `value`, `count`, `share`), `receipt`, `warnings`, `raw`, `json` |
| `eb_report(model, file, trials, seed, scenario)` | `report` | path of the report: PDF for `.pdf`, workbook for `.xlsx`, HTML otherwise |
| `eb_scenarios(model, trials, seed, sampling, decisions, pdf, xlsx)` | `scenarios` | `comparison` data frame (output, stat, scenario, value, delta from the base, std_error, beyond_error), `scenarios` (name, description, overrides), `seed`, `raw`, `json` |
| `eb_diff(old, new)` | `diff` | data frame of changes (kind, path, section, name, summary, detail), `counts` attribute |
| `eb_optimize(model, algorithm, max_candidates, trials, seed, ...)` | `optimize` | `candidates` data frame, `best` row or `pareto` rows, `raw`, `json` |
| `eb_forecast(data, horizon, id, ...)` | `forecast` | data frame `series, label, method, forecast, lower, upper` |
| `eb_validate(model, strict)` | `validate` | `ok`, `diagnostics` data frame |
| `eb_template(id, dir, templates)` | — | path of the copied model |
| `eb_schema()` | `schema` | the model JSON Schema as a list |
| `eb_tornado(model, percentiles)` | `tornado` | `bars` data frame (output, assumption, swing, output at each percentile), `raw` |
| `eb_sensitivity(model, samples, seed)` | `sensitivity` | `indices` data frame (first-order and total Sobol indices), `raw` |
| `eb_frontier(model, points, max_candidates, trials, islands, seed, ...)` | `frontier` | `points` data frame (decisions, both objectives, bound), `raw` |
| `eb_decision_table(model, vars, output, stat, points, trials, seed, ...)` | `decision-table` | `table` data frame (decision values, value), `best`, `best_value`, `raw` |
| `eb_sim2d(model, uncertain, outer, inner, seed)` | `sim2d` | `outputs` data frame (spread of each mean over outer draws), `raw` |
| `eb_discover(model, output, below, above, ...)` | `discover` | `trajectory` and `suggested` box data frames, `base_rate`, `raw` |
| `eb_bootstrap(model, output, method, samples, confidence, trials, seed)` | `bootstrap` | `stats` data frame (estimate, std_error, lower, upper), `raw` |
| `eb_voi(model, output, minimize, levels, trials, seed)` | `voi` | `evpi`, `evppi` and `alternatives` data frames, `raw` |
| `eb_tree(model, trials, seed)` | `tree` | `value`, `policy` and `nodes` data frames, `evpi`, `raw` |
| `eb_reconcile(request, method, level, non_negative)` | `reconcile` | `forecasts` data frame (id, label, forecast, lower, upper), `raw` |
| `eb_forecast_hierarchy(data, hierarchy, id, horizon, ...)` | `forecast-hierarchy` | `forecasts` and `nodes` data frames, `raw` |
| `eb_classify(data, id, ...)` | `classify` | data frame per item (ABC, XYZ, demand pattern) |
| `eb_fit(data, column, families, rank, top)` | `fit` | `fits` data frame (family, `dist` as JSON/YAML, AIC, ...), `raw` |
| `eb_test(data, kind, value, group, value2, ...)` | `test` | result list with `samples`, `pairwise`, `checks` data frames |
| `eb_regress(data, y, x, logistic, reference, sheet)` | `regress` | result list with `coefficients` and `checks` data frames |
| `eb_estimate_elasticity(data, units, price, promotion, depth, ...)` | `estimate elasticity` | result list (`elasticity`, `regression`) |
| `eb_estimate_lift(data, units, promotion, dip_periods, ...)` | `estimate lift` | result list with a `promotions` data frame |
| `eb_fetch(source, ..., out)` | `fetch` | path of the CSV, or the series |
| `eb_data_refresh(model, names)` | `data refresh` | data frame of refreshed entries |
| `eb_data_sources()` | `data sources` | data frame of admitted sources |
| `eb_data_resample(data, to, how, ...)` | `data resample` | data frame of the resampled series |
| `eb_data_prepare(data, steps, sheet)` | `data prepare` | data frame of the prepared table |
| `eb_data_preview(model, entry, rows)` | `data preview` | data frame of the entry's first rows |
| `eb_import_excel(workbook, out, outputs, ...)` | `import-excel` | `model` path, `summary`, `cells` data frame, `raw` |
| `eb_compare(runs, model)` | `compare` | `comparison` data frame (output, stat, run, value, delta, std_error, beyond_error), `runs`, `raw` |
| `eb_replay(receipt, model)` | `replay` | `identical`, `model_matches`, `same_platform`, `raw` |

`model` is a `.8ball.yaml` path or YAML text (written to a temporary file). `data` is a data
file path, a data frame or a numeric vector (written to a temporary CSV). Other CLI options pass through `...` by name:
`eb_forecast(f, value = "sales", methods = "arima,holt_winters_additive", validation = "holdout:12")`.
Regression with ARIMA errors: `eb_forecast(d, value = "sales", regressor = "price", methods = "regression_arima")`; the coefficient table is in `attr(f, "raw")$forecast$regression_arima`.

## Check

```sh
cargo build -p eightball-cli
cd integrations/r
R CMD build eightball
EIGHTBALL_BIN=$PWD/../../target/debug/8ball R CMD check --no-manual eightball_*.tar.gz
```

The tests run every wrapper end to end on the repository's templates; they skip when the binary is
not found. Which capability each surface (model file, CLI, MCP, Python, R, desktop) offers is listed in
[docs/parity.md](../../../docs/parity.md).
