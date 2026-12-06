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
| `eb_run(model, trials, seed, sampling, decisions, scenario, ...)` | `run` | `outputs` and `assumptions` data frames (summary, P0–P100, certainty, VaR/CVaR), `receipt`, `warnings`, `raw`, `json` |
| `eb_report(model, file, trials, seed, scenario)` | `report` | path of the HTML report |
| `eb_scenarios(model, trials, seed, sampling, decisions, pdf, xlsx)` | `scenarios` | `comparison` data frame (output, stat, scenario, value, delta from the base, std_error, beyond_error), `scenarios` (name, description, overrides), `seed`, `raw`, `json` |
| `eb_diff(old, new)` | `diff` | data frame of changes (kind, path, section, name, summary, detail), `counts` attribute |
| `eb_optimize(model, algorithm, max_candidates, trials, seed, ...)` | `optimize` | `candidates` data frame, `best` row or `pareto` rows, `raw`, `json` |
| `eb_forecast(data, horizon, id, ...)` | `forecast` | data frame `series, label, method, forecast, lower, upper` |
| `eb_validate(model, strict)` | `validate` | `ok`, `diagnostics` data frame |
| `eb_template(id, dir, templates)` | — | path of the copied model |

`model` is a `.8ball.yaml` path or YAML text (written to a temporary file). `data` is a data
file path, a data frame or a numeric vector. Other CLI options pass through `...` by name:
`eb_forecast(f, value = "sales", methods = "arima,holt_winters_additive", validation = "holdout:12")`.

## Check

```sh
cargo build -p eightball-cli
cd integrations/r
R CMD build eightball
EIGHTBALL_BIN=$PWD/../../target/debug/8ball R CMD check --no-manual eightball_*.tar.gz
```

The tests run `templates/futura-apartments.8ball.yaml` end to end; they skip when the binary is
not found.
