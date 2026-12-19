<div align="center">

<img src="apps/desktop/src-tauri/icons/128x128@2x.png" alt="8ball logo" width="128" height="128">

# 8ball

**Monte Carlo simulation, forecasting and optimization under uncertainty. Free, open source, and on your own machine.**

For analysts and finance and ops teams who build risk models in spreadsheet add-ins like @RISK or Crystal Ball, and want models they can version, script and share.

Desktop app · CLI · Python · R · Excel · MCP server for AI agents

[![CI](https://github.com/DrOctogon/8ball/actions/workflows/ci.yml/badge.svg)](https://github.com/DrOctogon/8ball/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/DrOctogon/8ball?include_prereleases&label=release&color=8a2be2)](https://github.com/DrOctogon/8ball/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust 1.89+](https://img.shields.io/badge/rust-1.89%2B-orange?logo=rust)](https://www.rust-lang.org)
[![Tauri 2](https://img.shields.io/badge/desktop-Tauri%202-24c8db?logo=tauri)](https://tauri.app)
[![MCP](https://img.shields.io/badge/MCP-server-black)](#-ai-agents-mcp)
[![No telemetry](https://img.shields.io/badge/telemetry-none-success)](SECURITY.md)

[**Install**](#-install) · [**Quick start**](#-quick-start) · [**Why 8ball**](#-why-8ball-vs-spreadsheet-add-ins) · [**CLI**](#-command-line) · [**Forecasting**](#-forecasting) · [**AI**](#-ai-assistant) · [**Integrations**](#-integrations) · [**Docs**](#-documentation)

</div>

---

- **See the range of outcomes, not just one number.** Every run reports the mean, percentiles, the chance of hitting a target you set and which assumption drives the result. Under the hood: Latin hypercube sampling, 26 distribution types, correlated assumptions, and tornado and Sobol sensitivity.
- **Bring your spreadsheet model with you.** `8ball import-excel` converts a workbook's formulas into an 8ball model and lists every cell it could not convert exactly. You can also run models from an Excel task pane.
- **Review a model the way you review code.** Models are readable `.8ball.yaml` files, so a change shows up as a line in a diff. A run with the same seed gives the same numbers, and `8ball replay` re-runs a saved receipt and checks that the results are identical.
- **Forecast, simulate and decide in one tool.** Forecasts feed the simulation as uncertain inputs, and the same model drives optimization, decision tables and value-of-information analysis.
- **Keep your data on your machine.** 8ball runs offline, sends no telemetry and is MIT-licensed. Network calls happen only when you ask for them.

> [!WARNING]
> **Draft v7 release candidate.** [`7.0.0-rc.3`](https://github.com/DrOctogon/8ball/releases/tag/v7.0.0-rc.3) is a testing prerelease with **unsigned** installers. Features and file formats may still change.

## 📦 Install

Download the CLI, the desktop installers or the Python wheels from the [**7.0.0-rc.3 prerelease**](https://github.com/DrOctogon/8ball/releases/tag/v7.0.0-rc.3), or build from source. Unsigned builds may trigger an OS warning.

See [INSTALL.md](INSTALL.md) for CLI and desktop builds, Python, MCP and optional model setup. Public data sources (statistics agencies, central banks, FX, holidays, weather, energy) are listed in [docs/data-sources.md](docs/data-sources.md).

## 🚀 Quick start

Save this as `launch.8ball.yaml`. It models a product launch where the price and fixed cost are known but unit sales are uncertain:

```yaml
schema: 8ball/v0
name: Product launch
settings: { trials: 10000, seed: 1, sampling: latin_hypercube }
inputs:
  price: 25
  fixed_cost: 15000
assumptions:
  units_sold:
    dist: { type: triangular, min: 800, mode: 1200, max: 2000 }
formulas:
  profit: units_sold * price - fixed_cost
outputs:
  profit: { label: Profit, format: currency, certainty: { min: 0 } }
```

Then validate, run, and create a report:

```sh
8ball validate launch.8ball.yaml
8ball run launch.8ball.yaml --seed 1
8ball report launch.8ball.yaml -o launch-report.html
```

`8ball run` prints this (real output from `8ball 7.0.0-rc.3`; your timing will differ):

```text
10000 trials · LatinHypercube · seed 1 · 3 ms · stop: TrialsReached

profit — Profit
  mean             18,333.18
  median           17,681.22
  std dev           6,235.99
  P5                8,878.21
  P95              29,513.80
  min               5,094.17
  max              34,885.07
  certainty P(0 ≤ x ≤ +inf) = 100.00%
  sensitivity (contribution to variance):
    units_sold            100.0%  ██████████████████████████████
```

Re-run it with `--seed 1` and you get the same numbers. `8ball report` writes a self-contained HTML file you can open offline or send to someone.

<!-- TODO: screenshot docs/assets/desktop.png -->

Example models and datasets are in [`templates/`](templates/), covering beauty and cosmetics, the nail industry, wineries and wine clubs, functional beverages, residential and commercial real estate, and decision analysis.

<details>
<summary><b>All template collections and step-by-step tutorials</b></summary>

- [Beauty & cosmetics decision models](docs/guide/build-a-model.md#beauty--cosmetics-templates)
- [Nail-industry templates](docs/guide/build-a-model.md#nail-industry-templates)
- [Winery templates](docs/guide/build-a-model.md#winery-templates). Step by step: [winery tutorial](docs/guide/tutorial-winery.md), [wine club tutorial](docs/guide/tutorial-wine-club.md)
- [Functional beverage templates](docs/guide/build-a-model.md#functional-beverage-templates). Step by step: [beverage tutorial](docs/guide/tutorial-beverage.md)
- [Real estate templates](docs/guide/build-a-model.md#real-estate-templates), residential and [commercial](docs/guide/build-a-model.md#commercial-real-estate-templates). Step by step: [real estate tutorials](docs/guide/tutorial-real-estate.md)
- [Decision analysis templates](docs/guide/build-a-model.md#decision-analysis-templates). Overview: [decision analysis](docs/guide/decision-analysis.md)

</details>

## 🆚 Why 8ball vs. spreadsheet add-ins

If you have built models in a spreadsheet Monte Carlo add-in, most of the concepts carry over. The [parity matrix](specs/product/parity-matrix.md) maps Crystal Ball, OptQuest and Predictor features to 8ball row by row, with each row's source and whether 8ball matches, extends or defers it:

| In Crystal Ball you… | In 8ball you… |
|---|---|
| Define an assumption on a cell | Add it under `assumptions:` with one of 26 distribution types, optionally truncated. Lognormal uses the arithmetic mean and standard deviation, as Crystal Ball does by default |
| Define a forecast cell and read its certainty | Add it under `outputs:` with a `certainty:` range |
| Correlate assumptions | Use rank correlation (Iman-Conover) or Gaussian, t or Clayton copulas, with repair of matrices that are not positive semi-definite |
| Read a sensitivity or tornado chart | Run `8ball tornado` for a one-at-a-time sweep or `8ball sensitivity` for Sobol indices |
| Run OptQuest | Run `8ball optimize` (CMA-ES, NSGA-II for multi-objective Pareto fronts, or Bayesian optimization), with chance constraints such as P(cost > X) < 5% |
| Forecast with Predictor | Run `8ball forecast`: exponential smoothing, Holt-Winters, ARIMA/SARIMA and regression, with backtests and prediction intervals |
| Use decision tables, 2-D simulation and bootstrap | Run `8ball decision-table`, `8ball sim2d` and `8ball bootstrap` |

What you get with 8ball:

- **It's free and open source.** 8ball is [MIT-licensed](LICENSE), with no seats or license keys, and it processes models, data and results on your machine by default.
- **There's no telemetry.** 8ball goes on the network only when you start it: a Chronos weight download, an LLM endpoint you configure, a data connector you call or a LAN share. See the [trust boundary](SECURITY.md).
- **Models are plain text.** A `.8ball.yaml` file has a published JSON Schema. `8ball diff` explains what changed between two versions in plain sentences, and `8ball history` and the desktop app keep snapshots and branches.
- **It's scriptable.** The same engine runs from the desktop app, the CLI, Python, R and MCP. The [surface parity table](docs/parity.md) lists each capability's entry point on every surface, including the remaining gaps, and CI checks that every entry point it lists exists.
- **AI agents can drive it.** `8ball mcp` lets Claude and other MCP clients author, validate, run and report on models. Local LLMs are the default for the built-in assistant.

There are limits. The parity matrix is a coverage comparison, not a certification, and rows not drawn from Crystal Ball's guides are marked for verification. Exact results are not claimed for tutorials whose original workbooks were unavailable. Read [Compatibility and limitations](#limitations) before you migrate a production model.

## ✨ What's inside

| | |
|---|---|
| 🎲 **Monte Carlo** | Latin hypercube sampling, correlated assumptions, tornado and Sobol sensitivity, 2-D uncertainty, PRIM scenario discovery, value of information, bootstrap |
| 📈 **Forecasting** | Classical methods, ARIMA/SARIMA, regression and events, backtests, panel and hierarchical forecasts with MinT reconciliation, plus optional local **Chronos** foundation models |
| 🎯 **Optimization** | Constrained and multi-objective optimization, plus decision tables over a grid of choices |
| 📄 **Plain-text models** | Readable, diffable `.8ball.yaml` files with a published JSON Schema |
| 🤖 **AI-native** | Local LLMs by default (Ollama, LM Studio, llama.cpp) and an MCP server for Claude and other agents |
| 🔒 **Private by default** | Runs fully offline, sends no telemetry, keeps keys in the OS keychain, and can encrypt files with age |

## 🧰 Command line

> **For developers and data scientists:** every analysis in the desktop app is also a command. Add `--json` to get machine-readable output for scripts and CI.

<details>
<summary><b>All commands</b></summary>

```text
8ball validate MODEL                    validate schema, formulas, and lint rules
8ball run MODEL --seed 1                simulate; add --json for machine output
8ball tornado MODEL                     one-at-a-time sensitivity
8ball sensitivity MODEL                 Sobol sensitivity indices
8ball forecast DATA --horizon 12        backtested Predictor-style forecasting
8ball forecast DATA --id store          many series in long format (one best method per series)
8ball reconcile REQUEST.json            coherent hierarchy totals (bottom-up, top-down, MinT, …)
8ball forecast-hierarchy DATA --keys a,b  forecast every level, joint paths, MinT reconciliation
8ball classify DATA --id sku            ABC/XYZ and demand classes per item
8ball decision-table MODEL --vars q --output OUT  output statistic over a grid of decisions
8ball sim2d MODEL --uncertain a,b       uncertainty vs variability (two-dimensional simulation)
8ball optimize MODEL                    constrained and multi-objective optimization
8ball fit DATA                          distribution fitting
8ball discover MODEL --output OUT      scenario discovery (PRIM)
8ball voi MODEL --output OUT           EVPI / EVPPI value of information
8ball bootstrap MODEL --output OUT     bootstrap uncertainty estimates
8ball report MODEL -o report.html       self-contained local HTML report (--pdf r.pdf, --xlsx r.xlsx)
8ball compare RUN RUN [...]             saved runs side by side, differences beyond Monte Carlo error flagged
8ball models status|install|remove      manage local Chronos weights (bolt tiny, bolt small, 2 small)
8ball credentials set|delete|status     manage cloud/data keys and the file passphrase in the OS keychain
8ball encrypt|decrypt FILE              passphrase-protect model and data files (.age)
8ball ask|explain|review|elicit          local-first AI assistance
8ball mcp                               MCP server over stdio
8ball schema                            JSON Schema for the model format
```

Run `8ball help` or `8ball <command> --help` for all options.

</details>

## 📈 Forecasting

Classical methods, ARIMA/SARIMA, regression, events, validation, and intervals require no network. Chronos-Bolt is opt-in:

```sh
8ball models install chronos-bolt
8ball forecast observations.csv --methods chronos_bolt --horizon 12
```

The default Chronos model is Chronos-Bolt Tiny (~35 MB). Two larger local models are opt-in, and `8ball models status` lists each model's license, size and SHA-256.

<details>
<summary><b>Chronos-Bolt Small, Chronos-2 Small and model download details</b></summary>

Chronos-Bolt Small (~191 MB, Apache-2.0, pinned third-party ONNX export checked against `chronos-forecasting`) is opt-in: `8ball models install chronos-bolt-small`, then add `--chronos-model chronos-bolt-small`.

Chronos-2 Small (~114 MB, Apache-2.0, our own ONNX export of `autogluon/chronos-2-small`, hosted as a GitHub release asset and checked against `chronos-forecasting`) takes regressors as known-future covariates. Leave the target empty in the rows to forecast and fill in the regressors there for the whole horizon (at most 672 periods):

```sh
8ball models install chronos-2-small
8ball forecast demand.csv --value demand --methods chronos_bolt --chronos-model chronos-2-small --regressor price --horizon 6
```

The downloader pins the upstream revision, verifies SHA-256, and stores the ONNX file in the user cache. TimesFM and Granite TTM are deferred beyond v2 (license gate, ADR-0014); see [ADR-0010](specs/adr/0010-chronos-first-tsfm-scope.md).

</details>

Panels, expanding-window backtests and hierarchy reconciliation are covered under [Python](#-python) below and in the [forecast guide](docs/guide/forecast.md).

## 🧠 AI assistant

Start Ollama in a separate terminal (`ollama serve`), then:

```sh
ollama pull qwen2.5:3b
8ball ask "Build a launch profit model with uncertain demand" --llm ollama:qwen2.5:3b -o launch.8ball.yaml
8ball explain launch.8ball.yaml --llm ollama:qwen2.5:3b
```

The assistant validates generated models and asks the model to repair errors before writing a file. A 3B-or-larger instruct model is recommended; 0.5B and 1.5B models did not reliably repair YAML in release testing. Ollama, LM Studio, llama.cpp, OpenAI-compatible endpoints, OpenAI, and Anthropic are supported. Cloud providers are never selected implicitly.

## 🤖 AI agents (MCP)

> **For AI-agent builders:** one command gives Claude or any other MCP client 8ball's analyses as tools, running on your machine.

`8ball mcp` exposes model authoring, validation, simulation, sensitivity, optimization, forecasting, fitting, connectors, PRIM, value of information, bootstrap, Excel model import and reports over stdio.

Claude Desktop / Claude Code:

```json
{
  "mcpServers": {
    "8ball": { "command": "8ball", "args": ["mcp"] }
  }
}
```

Or run `claude mcp add 8ball -- 8ball mcp`.

## 🔌 Integrations

### 🐍 Python

```python
from eightball import Model

model = Model.load("launch.8ball.yaml")
result = model.run(seed=1)
print(result["profit"].summary)
```

<details>
<summary><b>Panels, backtests and hierarchy reconciliation</b></summary>

The Python package also exposes forecasting, optimization, connectors, PRIM, VOI, and bootstrap. Optional pandas conversion is available with the `pandas` extra.

Long-format panel files can be forecast through Python or MCP. The [forecast guide](docs/guide/forecast.md) provides a runnable CSV, a panel-to-hierarchy workflow, API contracts and validation limits:

```python
from eightball import forecast

panel = forecast("stores.csv", id="store", time="month", value="sales",
                 horizon=3, holdout=3, measure="wape")
print(panel["summary"])  # pooled WAPE, method win counts, failed-series count
for series in panel["series"]:
    print(series["id"], series.get("error") or series["forecast"])
```

The equivalent MCP call is `forecast_data` with the same arguments (`file` instead of the first Python argument). Panel results omit full histories and simulated paths; each series has its own date labels and forecast or error. Panel regressors and events are not supported yet.

#### Expanding-window backtests

```sh
8ball forecast stores.csv --id store --time month --value sales \
  --horizon 3 --backtest-length 12 --stride 2 --measure wape --json
```

Python: `forecast("stores.csv", id="store", horizon=3, backtest_length=12, stride=2)`; MCP uses the same fields on `forecast_data`. Each origin refits on the raw history available at that point. Only finite observed targets are scored; the last windows truncate at the end of the data. Results include pooled/per-horizon errors and sample counts. CLI JSON retains fold predictions; MCP/Python return compact fold metadata.

This mode is mutually exclusive with holdout, and currently rejects regressors, events, Chronos and the explicit `ensemble` method (learned ensembles are built from these folds). The older `--validation rolling:N` remains fixed-parameter one-step validation; it is not the new refitting mode. Panel calendar/numeric grids must be regular; resample gaps first. Undefined percentage metrics (such as WAPE for all-zero actuals) cannot select a winner—use RMSE or MAD instead.

#### Hierarchy reconciliation

```sh
8ball --json reconcile templates/reconcile-shops.json
```

The example sums three shops into regions and a total: `[16, 28]`. The JSON request contains `hierarchy: [{parent, child}]` and exactly one leaf record per shop: `{id, labels, forecast, paths?}`. Parents are calculated, not separately supplied. All leaves must have identical future labels; missing members, duplicate edges, cycles and overlapping parents are rejected.

Python and MCP use the same core:

```python
from eightball import reconcile

result = reconcile(
    series=[
        {"id": "a", "labels": ["2027-01"], "forecast": [10]},
        {"id": "b", "labels": ["2027-01"], "forecast": [5]},
    ],
    hierarchy=[{"parent": "total", "child": "a"},
               {"parent": "total", "child": "b"}],
)
print(result["series"])
```

The MCP tool is `reconcile_forecasts`. Input is leaf records, not the complete response object from `forecast_data`—extract its period labels and point forecasts first.

Optional `paths[scenario][period]` must represent **aligned joint scenarios** across every leaf. Parents sum each scenario row, and intervals are empirical quantiles of those totals—not sums of marginal bounds. Dependence is not estimated, and independently sorted marginal quantiles must not be treated as joint scenarios. With points only, no aggregate intervals are invented. Point totals are sums of leaf points, not necessarily aggregate medians. Output is capped at 16 million numeric values (including paths and bounds) to prevent deep hierarchies from amplifying a small input into unbounded memory use.

With a base forecast for every node (leaves and parents), set `method` to `top_down`, `middle_out` (with `level`), `ols`, `wls_struct`, `wls_var` or `mint_shrink` (the last two need in-sample `residuals`); see the [forecast guide](docs/guide/forecast.md#other-reconciliation-methods). Grouped totals (a leaf under several aggregates) use `aggregates` instead of edges. `8ball forecast-hierarchy` (MCP `forecast_hierarchy`, Python `forecast_hierarchy()`) builds every level from leaf data, simulates joint paths that share historical dates across series, and reconciles them; a model forecast can use one node through `hierarchy:`. The desktop **Forecasting → Many series (panel)** view does both.

</details>

### 📊 R

The `eightball` R package in [integrations/r/eightball](integrations/r/eightball) drives the `8ball` CLI's JSON output and returns lists and data frames. It finds the binary through `options(eightball.bin)`, `EIGHTBALL_BIN` or the `PATH`:

```r
library(eightball)
r <- eb_run("templates/futura-apartments.8ball.yaml", trials = 10000, seed = 1)
r$outputs[, c("name", "mean", "p5", "p95", "certainty")]
eb_forecast("templates/data/store-sales.csv", horizon = 6, id = "store")
```

`eb_report`, `eb_optimize`, `eb_validate` and `eb_template` cover reports, optimization, validation and the example models.

### 📗 Excel

`8ball import-excel WORKBOOK` converts a spreadsheet model (.xlsx, .xlsm, .xls, .ods) into a `.8ball.yaml` model and writes a report of every cell that did not convert exactly. The desktop app does the same from **File → Import Excel…**. See [importing an Excel model](docs/guide/excel.md#importing-an-excel-model).

A task-pane add-in in [integrations/excel](integrations/excel) runs a model on workbook cells and writes the statistics back. It is tested headlessly; loading it in Excel is still a [manual check](docs/excel-addin-manual-check.md). `8ball serve` provides the engine on `https://localhost:4888` (loopback only, per-session token) and serves the task pane; see its README for the certificate, sideloading on Mac and Windows, and security notes.

### 🌐 LAN sharing

`8ball share MODEL` shares a saved model read-only with colleagues on the same network (URL plus a 6-digit pairing code; plain HTTP); `8ball follow URL --code CODE` or the desktop's **File → Open shared model…** follows it. See [LAN model sharing](docs/guide/share-and-report.md#lan-model-sharing) for hand-over and security limits.

### 📡 Monitoring metrics (Prometheus / VictoriaMetrics)

<details>
<summary><b>Fetch and forecast metrics</b></summary>

8ball can read Prometheus-compatible range queries, including VictoriaMetrics endpoints. It does not embed or start a database:

```sh
8ball fetch prometheus --endpoint http://localhost:8428 --query 'up' \
  --start 1704067200 --end 1704070800 --step 60 --out metrics.csv
8ball forecast metrics.csv --id id --time timestamp --value value --horizon 12
```

The CSV contains `id,timestamp,value`. IDs preserve every metric label as canonical JSON; timestamps retain Unix seconds and their sampling step, including fractions. These are **query evaluations**, not raw stored samples. Nonfinite metric values become missing cells. Absent periods stay absent, and panel forecasting rejects irregular grids rather than compressing time—resample those inputs first.

Endpoint prefixes (for example VictoriaMetrics `/select/0/prometheus`) are supported. Optional `--bearer-token-env METRICS_TOKEN` reads a credential from the environment/keychain; never put tokens in the URL. Authenticated requests require HTTPS, except literal loopback IPs (such as `127.0.0.1`), which connect directly without inherited proxies. The client rejects redirects and partial-result warnings, and bounds compressed/decoded response size (8 MiB), series (1,000), samples (100,000), and duration (30 s). Requests occur only when explicitly invoked.

</details>

## 🔐 Credentials and privacy

`8ball credentials set openai` stores supported cloud and market-data keys in the native OS credential store. Environment variables override keychain entries for CI and headless systems. Secret values are never shown by `credentials status`.

`8ball encrypt FILE` protects a model or data file at rest with a passphrase (age format, `FILE.age`); every surface opens `.age` files in memory. Outputs, reports and run receipts are still written in plaintext. See [encrypted files](docs/guide/build-a-model.md#encrypted-model-and-data-files).

Models, datasets and simulation results are processed locally by default. AI content goes to the configured endpoint: loopback stays on the device, but LAN/cloud or custom URLs may leave it. Connectors make only explicit requests. See [SECURITY.md](SECURITY.md) for reporting status and the trust boundary.

<a id="limitations"></a>

## ⚠️ Compatibility and limitations

The detailed, evidence-labelled comparison is in [`specs/product/parity-matrix.md`](specs/product/parity-matrix.md). Important release-candidate limits:

- Exact parity is not claimed for proprietary tutorials whose original workbooks or formulas were unavailable.
- 8ball does not run inside spreadsheet formulas the way an add-in does. Models are YAML files; `import-excel` converts a workbook once, and the Excel task pane only passes cell values to a model and writes statistics back.
- DuckDB and arbitrary SQL transforms are post-v1; v1 readers are pure Rust.
- Chronos models are the only time-series foundation models: Chronos-Bolt in v1, plus opt-in Chronos-Bolt Small and Chronos-2 Small since v2. Their weights require a one-time explicit download.
- Release-candidate desktop installers are unsigned unless a release explicitly says otherwise.

## 🛠️ Build and test

Requires Rust 1.89+, Node 22, and platform dependencies required by Tauri 2.

```sh
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check advisories licenses bans sources
cd apps/desktop && npm ci && npm run build && npx playwright test
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for development details.

## 📚 Documentation

- [`INSTALL.md`](INSTALL.md) — release downloads and source installation
- [`docs/guide/`](docs/guide/README.md) — the user guide by task: build, data, forecast, decide, analyse, share, Excel, agents
- [`docs/reference/model/`](docs/reference/model/README.md) — one reference page per model-file section
- [`docs/whats-new.md`](docs/whats-new.md) — user-visible changes per release
- [`docs/parity.md`](docs/parity.md) — every capability and its entry point in the model file, CLI, MCP, Python, R and desktop
- [`CHANGELOG.md`](CHANGELOG.md) — release history
- [`specs/product/SCOPE_v1.md`](specs/product/SCOPE_v1.md) — v1 scope and success criteria
- [`specs/product/parity-matrix.md`](specs/product/parity-matrix.md) — supported and unverified parity
- [`specs/tech-architecture/model-format.md`](specs/tech-architecture/model-format.md) — model format
- [`specs/tech-architecture/architecture.md`](specs/tech-architecture/architecture.md) — system design
- [`specs/adr/`](specs/adr/) — architecture decisions
- [`specs/release-plan.md`](specs/release-plan.md) — delivery milestones

Vendor reference PDFs, if present under `docs/reference/`, are not covered by the project license.

<details>
<summary>Earlier prereleases</summary>

v7 [`7.0.0-rc.2`](https://github.com/DrOctogon/8ball/releases/tag/v7.0.0-rc.2), [`7.0.0-rc.1`](https://github.com/DrOctogon/8ball/releases/tag/v7.0.0-rc.1) · v6 [`6.0.0-rc.1`](https://github.com/DrOctogon/8ball/releases/tag/v6.0.0-rc.1) · v5 [`5.0.0-rc.1`](https://github.com/DrOctogon/8ball/releases/tag/v5.0.0-rc.1) · v4 [`4.0.0-rc.2`](https://github.com/DrOctogon/8ball/releases/tag/v4.0.0-rc.2), [`4.0.0-rc.1`](https://github.com/DrOctogon/8ball/releases/tag/v4.0.0-rc.1) · v3 [`3.0.0-rc.3`](https://github.com/DrOctogon/8ball/releases/tag/v3.0.0-rc.3), [`3.0.0-rc.2`](https://github.com/DrOctogon/8ball/releases/tag/v3.0.0-rc.2), [`3.0.0-rc.1`](https://github.com/DrOctogon/8ball/releases/tag/v3.0.0-rc.1) · v2 [`2.0.0-rc.1`](https://github.com/DrOctogon/8ball/releases/tag/v2.0.0-rc.1) · v1 [`1.0.0-rc.1`](https://github.com/DrOctogon/8ball/releases/tag/v1.0.0-rc.1)

</details>

## 📝 License

[MIT](LICENSE). Contributions are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md).

<div align="center"><sub>Made for people who would rather know the odds.</sub></div>
