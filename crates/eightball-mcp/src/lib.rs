//! # eightball-mcp
//!
//! A Model Context Protocol server over stdio (newline-delimited JSON-RPC 2.0). Agents use it to
//! write models, validate them, simulate, analyze sensitivity, forecast data, optimize decisions
//! and produce reports — everything the desktop app does, through tools.
//!
//! Models are passed as text (`model`: YAML or JSON) or as a file (`path`). Relative data paths
//! resolve against the file's folder (or `base_dir`).

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use eightball_model::{Model, Severity, io};
use serde_json::{Value, json};

pub const SERVER_NAME: &str = "8ball";
const PROTOCOLS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "8ball is a local Monte Carlo simulation, forecasting and optimization engine \
(Crystal Ball parity). Typical flow: model_schema or get_template for the format → write a model \
(YAML) → validate_model → run_simulation → sensitivity → optimize (if the model has decisions) → \
write_report. Models are YAML text in `model` or a file in `path`. Assumptions are uncertain \
inputs (distributions), formulas are Excel-like expressions over names, outputs are tracked \
results. Use forecast_data to forecast a time series in a CSV/Excel/Parquet/SQLite file, \
fit_distribution to choose a distribution for observed data, statistical_test for hypothesis \
tests on data columns, regression for linear or logistic regression on them, decision_tree \
for staged choices with chance events (a model's `decision_tree` section), and \
estimate_elasticity / estimate_lift for price elasticity and promotion lift from sales history.";

/// Serve until stdin closes.
pub fn serve(input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Err(e) => Some(error_response(
                Value::Null,
                -32700,
                &format!("parse error: {e}"),
            )),
            Ok(Value::Array(batch)) => {
                let replies: Vec<Value> = batch.iter().filter_map(handle).collect();
                (!replies.is_empty()).then_some(Value::Array(replies))
            }
            Ok(msg) => handle(&msg),
        };
        if let Some(r) = reply {
            writeln!(output, "{}", serde_json::to_string(&r).expect("json"))?;
            output.flush()?;
        }
    }
    Ok(())
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// Handle one message; `None` for notifications.
pub fn handle(msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let params = msg.get("params").cloned().unwrap_or(json!({}));
    let id = id?; // notifications (initialized, cancelled, …) need no reply
    let result = match method {
        "initialize" => {
            let asked = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(PROTOCOLS[1]);
            let version = PROTOCOLS
                .iter()
                .find(|p| **p == asked)
                .copied()
                .unwrap_or(PROTOCOLS[1]);
            Ok(json!({
                "protocolVersion": version,
                "capabilities": { "tools": { "listChanged": false }, "prompts": { "listChanged": false } },
                "serverInfo": { "name": SERVER_NAME, "title": "8ball simulation, forecasting and optimization", "version": env!("CARGO_PKG_VERSION") },
                "instructions": INSTRUCTIONS,
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            if !tools().iter().any(|t| t["name"] == name) {
                Err((-32602, format!("unknown tool '{name}'")))
            } else {
                Ok(match call(name, &args) {
                    Ok(v) => json!({
                        "content": [{ "type": "text", "text": serde_json::to_string_pretty(&v).expect("json") }],
                        "structuredContent": v,
                        "isError": false,
                    }),
                    // Tool failures are results the agent can read and act on.
                    Err(e) => {
                        json!({ "content": [{ "type": "text", "text": e }], "isError": true })
                    }
                })
            }
        }
        "resources/list" => Ok(json!({ "resources": [] })),
        "prompts/list" => Ok(json!({ "prompts": PROMPTS.iter().map(|p| json!({
            "name": p.name, "title": p.title, "description": p.description,
            "arguments": p.arguments.iter().map(|(n, d, r)| json!({ "name": n, "description": d, "required": r })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>() })),
        "prompts/get" => get_prompt(&params),
        other => Err((-32601, format!("method not found: {other}"))),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err((code, m)) => error_response(id, code, &m),
    })
}

// ---------------------------------------------------------------------------------------------
// Guided workflows (MCP prompts): step-by-step instructions that use only the tools below.

pub struct Prompt {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// (name, description, required)
    pub arguments: &'static [(&'static str, &'static str, bool)],
    /// `{argument}` placeholders are filled in by `prompts/get`.
    pub text: &'static str,
}

pub const PROMPTS: &[Prompt] = &[
    Prompt {
        name: "forecast_pipeline",
        title: "Prepare → profile → forecast → evaluate → reconcile → simulate",
        description: "Forecast many series from a long-format file with honest backtests, coherent hierarchy totals and a simulation that uses them.",
        arguments: &[
            ("file", "Long-format data file (id, time, value)", true),
            ("id", "Series identifier column", true),
            ("horizon", "Periods to forecast", false),
            (
                "hierarchy",
                "Optional JSON file or description of parent/child edges",
                false,
            ),
        ],
        text: "Forecast the panel in {file} (id column `{id}`, horizon {horizon}). Use only 8ball tools and report numbers they return, never invented ones.\n\
1. Profile: call `classify_items` (file, id) to see ABC/XYZ and demand classes. Lumpy or intermittent items will also try Croston/SBA/TSB.\n\
2. Forecast with honest validation: call `forecast_data` with file, id, horizon and `backtest_length` (about 2 × horizon, leaving at least 4 training periods) and `measure` (`mase` or `wape` for panels; `smape` if scale differs a lot). Read each series' `quality` findings and any `error` entries before trusting results.\n\
3. Evaluate: summarise `summary.wins`, pooled `wape`/`smape`, and `summary.coverage` (out-of-sample coverage of 80%/95% intervals; `conformal` should be within about ±5 points of nominal). Say which interval source each series uses (`calibration.interval_method`) and whether a `learned_ensemble` was kept or dropped and why.\n\
4. Reconcile (if there is a hierarchy {hierarchy}): prefer call `forecast_hierarchy` with the leaf file and either `id` + `hierarchy` edges or `keys` (`crossed` for grouped totals); it forecasts every level, simulates joint paths at shared dates and reconciles with `mint_shrink`. To reconcile forecasts you already have, call `reconcile_forecasts` (`bottom_up` for leaves only). Never sum interval endpoints.\n\
5. Simulate: put the chosen totals into a model (`get_template`/`validate_model`; a forecast with a `hierarchy` block backs `from_forecast` with a reconciled node, as in the `shop-hierarchy-plan` template) and call `run_simulation`, then `sensitivity`. Validate before running; repair from diagnostics.\n\
6. Report what is measured versus assumed, interval coverage, and any series that failed quality checks.",
    },
    Prompt {
        name: "inventory_plan",
        title: "Stock levels from demand history",
        description: "Classify items, forecast demand with intermittent-aware methods, and choose stock levels by simulation.",
        arguments: &[
            ("file", "Long-format demand file", true),
            ("id", "Item column", true),
            (
                "service_level",
                "Target chance of not running out, e.g. 0.95",
                false,
            ),
        ],
        text: "Plan stock for the items in {file} (item column `{id}`) at a {service_level} service level, using only 8ball tools.\n\
1. Call `classify_items`. Focus first on A items; report the X/Y/Z and demand classes.\n\
2. For focus items call `forecast_data` with `backtest_length` and `measure: mase`; check `demand.class` and whether Croston/SBA/TSB won.\n\
3. Start from `get_template` `reorder-point` (normal lead-time demand) or `spare-parts` (forecast-backed, lumpy). Replace inputs with the item's numbers, `validate_model`, then `optimize` with a requirement on stockout probability ≤ 1 − service level.\n\
4. Use `decision_table` to show cost and stockout risk across stock levels, and `two_dimensional_simulation` if demand parameters themselves are uncertain.\n\
5. Report chosen levels, expected cost, achieved stockout probability and its interval-coverage evidence.",
    },
    Prompt {
        name: "decision_under_uncertainty",
        title: "Build, check and optimize a decision model",
        description: "Turn a business question into a validated 8ball model, run it, explain the drivers and choose decisions.",
        arguments: &[("question", "The decision to analyse", true)],
        text: "Analyse this decision with 8ball tools: {question}\n\
1. Call `model_schema` and `list_templates`; start from the closest template with `get_template`.\n\
2. Write the model; call `validate_model` and fix every error from its diagnostics.\n\
3. `run_simulation`, then `sensitivity` (tornado) to find the drivers; `scenario_discovery` for when outcomes are bad.\n\
4. If there are decisions: `optimize` (requirements for risk limits), `decision_table` to show the trade-off, `value_of_information` to see what is worth learning first. For staged choices with discrete chance events (test first, then launch), add a `decision_tree` section and call `decision_tree` for the policy, break-even probabilities and EVPI.\n\
5. `write_report`. State the assumptions you made and which numbers came from data.",
    },
    Prompt {
        name: "enrich_model",
        title: "Enrich a model with public data",
        description: "Pick admitted public sources, add them as fetch-backed data entries, refresh the snapshots, align frequencies and use them as forecast series, regressors or events.",
        arguments: &[
            ("model_path", "Path of the saved model file to enrich", true),
            (
                "goal",
                "What the data should inform, e.g. 'EUR revenue in USD' or 'weather-driven demand'",
                false,
            ),
        ],
        text: "Enrich the model at {model_path} with public data. Goal: {goal}. Use only 8ball tools and report numbers they return, never invented ones.\n\
1. Read the model: call `validate_model` with `path`. Decide which drivers could come from data (exchange rates, prices, inflation, weather, holidays, demand signals) and which stay assumptions.\n\
2. Choose sources: call `list_data_sources`. Prefer the primary publisher for each driver. Check `key`: `required` means the user must store `key_env` (`8ball credentials set` or the environment variable) first; never write a key into the model. Check `licence`: the Open-Meteo free API tier (`open_meteo`) and Nager.Date (`holidays` with provider nager) are for non-commercial use only, so for commercial work use `nasa_power` for weather and `holidays` with `provider: govuk` for UK bank holidays, or ask the user. Start from the row's `example` request.\n\
3. Check the request: call `fetch_data` with it and a scratch `output` CSV; read `description`, `first` and `last` to confirm it is the series you meant.\n\
4. Add a fetch-backed data entry to the model file: `data.<name>: { source: data/<name>.csv, time: date, value: <name>, fetch: <request> }`, plus `units:` and `adjustment: sa|nsa` when you know them. Save the file, then call `refresh_data` with `path` = {model_path} and `names: [<name>]`. It writes the snapshot CSV and `<source>.meta.json`; runs and validation only read them.\n\
5. Use the data: as the `series` of a forecast behind a `from_forecast` assumption; as `regressors: [{ series: <name> }]` of a forecast (multiple linear regression); or as `events_from: <name>` for holiday dates; or as the `data` (or `holidays`) of an `estimates:` entry (`kind: elasticity | lift`, see estimate_elasticity / estimate_lift) behind a `from_estimate: { estimate, parameter, dist }` assumption. Align frequencies with `resample: { to: daily|weekly|monthly|quarterly|yearly, how: sum|mean|last|first|max|min }` on an entry: daily rates or temperatures to a monthly `mean`, daily sales to a monthly `sum`.\n\
6. Call `validate_model` with `path` and fix what it reports: E015 (snapshot missing: refresh), W008 (snapshot stale: refresh), W009 (snapshot edited by hand: refresh), W010 (series and regressor differ in units or seasonal adjustment), W011 (regressor coarser than the series: resample the series), W012 (same row count but different dates, so rows pair in order: give both the same dates or resample both).\n\
7. Call `run_simulation` with `path`; its `attribution` lists every fetched source and `write_report` prints it. Tell the user each source's attribution and licence, which numbers came from data and which are assumptions. The templates `fx-exposed-cash-flow`, `weather-driven-demand`, `holiday-aware-sales` and `cpi-indexed-contract` (`get_template`) show each pattern; `beauty-ingredient-cost-risk` combines two fetched series (BLS and ECB) with correlations and a hedging decision.",
    },
];

fn get_prompt(params: &Value) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let p = PROMPTS
        .iter()
        .find(|p| p.name == name)
        .ok_or((-32602, format!("unknown prompt '{name}'")))?;
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    let mut text = p.text.to_string();
    for (arg, _, required) in p.arguments {
        let value = args.get(*arg).and_then(Value::as_str);
        if *required && value.is_none() {
            return Err((-32602, format!("prompt '{name}' needs argument '{arg}'")));
        }
        let fallback = match *arg {
            "horizon" => "12",
            "service_level" => "95%",
            _ => "(none given)",
        };
        text = text.replace(&format!("{{{arg}}}"), value.unwrap_or(fallback));
    }
    Ok(json!({
        "description": p.description,
        "messages": [{ "role": "user", "content": { "type": "text", "text": text } }],
    }))
}

// ---------------------------------------------------------------------------------------------
// Tool catalog

fn model_props() -> Value {
    json!({
        "model": { "type": "string", "description": "Model text (YAML or JSON, schema 8ball/v0). Give this or `path`." },
        "path": { "type": "string", "description": "Path to a .8ball.yaml / .json model file (or an encrypted .age one; the passphrase comes from EIGHTBALL_PASSPHRASE or the OS keychain). Give this or `model`." },
        "base_dir": { "type": "string", "description": "Folder that relative data paths resolve against (default: the model file's folder)." },
    })
}

fn with_model(extra: Value) -> Value {
    let mut props = model_props();
    if let (Some(p), Some(e)) = (props.as_object_mut(), extra.as_object()) {
        p.extend(e.clone());
    }
    json!({ "type": "object", "properties": props })
}

fn ro() -> Value {
    json!({ "readOnlyHint": true, "openWorldHint": false })
}

pub fn tools() -> Vec<Value> {
    vec![
        json!({
            "name": "model_schema",
            "title": "Model format (JSON Schema)",
            "description": "JSON Schema of the 8ball model format (YAML/JSON). Read this, or a template, before writing a model.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": ro(),
        }),
        json!({
            "name": "list_templates",
            "title": "List example models",
            "description": "Bundled example models: Crystal Ball tutorials, a DCF, forecasting and optimization examples.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": ro(),
        }),
        json!({
            "name": "get_template",
            "title": "Get an example model",
            "description": "YAML text of a bundled example model. With `write_to` (a folder), also writes the model and its data files there and returns the model path.",
            "inputSchema": { "type": "object", "properties": {
                "id": { "type": "string", "description": "Template id from list_templates." },
                "write_to": { "type": "string", "description": "Folder to write <id>.8ball.yaml and data/ into (optional)." }
            }, "required": ["id"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false },
        }),
        json!({
            "name": "validate_model",
            "title": "Validate a model",
            "description": "Check a model: schema, names, formulas (unknown names, cycles), distributions, and modeling lint warnings. Returns all problems at once with paths and codes.",
            "inputSchema": with_model(json!({})),
            "annotations": ro(),
        }),
        json!({
            "name": "run_simulation",
            "title": "Run a Monte Carlo simulation",
            "description": "Simulate the model. Returns per-output statistics (mean, std, percentiles, certainty for the output's range, capability, and VaR/CVaR, plus max drawdown on per-period outputs, for outputs that declare `risk`), rank-correlation sensitivity, warnings, a reproducibility receipt and, for forecast-backed assumptions, each forecast's method and (with `rolling_windows` validation) backtest interval coverage.",
            "inputSchema": with_model(json!({
                "trials": { "type": "integer", "minimum": 1, "description": "Trials (default: model settings)." },
                "seed": { "type": "integer", "minimum": 0 },
                "sampling": { "type": "string", "enum": ["monte_carlo", "latin_hypercube", "sobol"] },
                "decisions": { "type": "object", "additionalProperties": { "type": "number" }, "description": "Decision values to use (default: their initial values)." },
                "inputs": { "type": "object", "description": "Replace values of the model's existing `inputs` for this run (e.g. from spreadsheet cells)." },
                "scenario": { "type": "string", "description": "Run this scenario of the model's `scenarios` section instead of the base model (the receipt names it)." }
            })),
            "annotations": ro(),
        }),
        json!({
            "name": "run_scenarios",
            "title": "Run and compare scenarios",
            "description": "Run the base model and every scenario of its `scenarios` section with common random numbers (one seed, trials and sampling; each assumption's random stream is keyed by its name), as `8ball scenarios`. Returns the shared `seed`, `trials` and `sampling`, `scenarios` (base first: name, description, overrides in words) and `comparison` as compare_runs gives it, the base being the baseline: each output's mean, median, std, p5, p95 and certainty per run, differences from the base and `beyond_error` (|difference| > 1.96 standard errors, treating runs as independent, so conservative here; null where not tested).",
            "inputSchema": with_model(json!({
                "trials": { "type": "integer", "minimum": 1 },
                "seed": { "type": "integer", "minimum": 0, "description": "Seed shared by every run (default: the model's, else one drawn for all runs)." },
                "sampling": { "type": "string", "enum": ["monte_carlo", "latin_hypercube", "sobol"] },
                "decisions": { "type": "object", "additionalProperties": { "type": "number" } }
            })),
            "annotations": ro(),
        }),
        json!({
            "name": "diff_models",
            "title": "What changed between two models",
            "description": "Semantic diff of two models, as `8ball diff --json`: `counts` (added, removed, changed) and `changes`, each with `path` (e.g. assumptions.churn), `kind`, `section`, `name`, `summary` (the change in a sentence, e.g. `Assumption churn (beta pert): max 0.15 → 0.2`) and `detail`. Covers inputs, assumptions (distribution and parameters), formulas, outputs, decisions, data (fetch, prepare steps), forecasts, estimates, scenarios, settings and every other field; formatting, comments and key order do not count.",
            "inputSchema": { "type": "object", "properties": {
                "old_path": { "type": "string", "description": "Older model file. Give this or `old_model`." },
                "old_model": { "type": "string", "description": "Older model text (YAML or JSON)." },
                "new_path": { "type": "string", "description": "Newer model file. Give this or `new_model`." },
                "new_model": { "type": "string", "description": "Newer model text (YAML or JSON)." }
            } },
            "annotations": ro(),
        }),
        json!({
            "name": "sensitivity",
            "title": "Sensitivity analysis",
            "description": "Which assumptions drive the outputs. `tornado`: swing of each output when one assumption moves from its 10th to 90th percentile (others at median). `sobol`: variance-based first-order and total indices (captures interactions).",
            "inputSchema": with_model(json!({
                "method": { "type": "string", "enum": ["tornado", "sobol"], "default": "tornado" },
                "samples": { "type": "integer", "minimum": 64, "description": "Sobol base sample size (default 4096)." }
            })),
            "annotations": ro(),
        }),
        json!({
            "name": "optimize",
            "title": "Optimize decisions",
            "description": "Search decision values that optimize output statistics subject to the model's constraints and requirements (chance constraints), with common random numbers. One objective → best solution; several → Pareto front.",
            "inputSchema": with_model(json!({
                "algorithm": { "type": "string", "enum": ["auto", "cma_es", "nsga2", "bayes"] },
                "max_candidates": { "type": "integer", "minimum": 1, "description": "Simulated candidates in total (across islands)." },
                "islands": { "type": "integer", "minimum": 1, "description": "Parallel CMA-ES populations with migration (default: the model's optimize.islands, else 1); same result for a seed on any core count." },
                "trials": { "type": "integer", "minimum": 1, "description": "Trials per candidate (default adaptive)." },
                "seed": { "type": "integer", "minimum": 0 },
                "apply_to": { "type": "string", "description": "Write the model with the best solution applied (as decision defaults) to this path." }
            })),
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false },
        }),
        json!({
            "name": "efficient_frontier",
            "title": "Efficient frontier",
            "description": "Trade-off between two objectives (epsilon-constraint): optimize each alone for the range of the second, then optimize the first under evenly spaced bounds on the second. The second is the model's second objective or, with one objective, its first requirement's statistic (ge/gt → maximize, le/lt → minimize); that requirement is replaced by the swept bound and its own value is swept too. Returns feasible, non-dominated points (decisions, both statistics, bound, seed) from the best first objective to the best second.",
            "inputSchema": with_model(json!({
                "points": { "type": "integer", "minimum": 2, "default": 10, "description": "Points: the two ends plus evenly spaced bounds." },
                "max_candidates": { "type": "integer", "minimum": 1, "description": "Simulated candidates per point (default 100)." },
                "trials": { "type": "integer", "minimum": 1, "description": "Trials per candidate (default: the optimize section, else adaptive)." },
                "islands": { "type": "integer", "minimum": 1, "description": "Parallel CMA-ES populations per point (default: the model's optimize.islands, else 1)." },
                "seed": { "type": "integer", "minimum": 0 }
            })),
            "annotations": ro(),
        }),
        json!({
            "name": "forecast_data",
            "title": "Forecast a time series",
            "description": "Forecast a column of a data file (CSV, TSV, XLSX, ODS, JSON, Parquet, SQLite), or provide `id` for a long-format panel: one best method per series in parallel, per-series errors, method win counts and pooled WAPE. Panel mode requires a file and does not yet support regressors or events. Returns forecasts and intervals without simulation paths or full histories.",
            "inputSchema": { "type": "object", "properties": {
                "file": { "type": "string", "description": "Data file. Give this or `values`." },
                "values": { "type": "array", "items": { "type": ["number", "null"] }, "description": "The series itself (null = missing)." },
                "labels": { "type": "array", "items": { "type": "string" }, "description": "Dates/period labels for `values` (optional)." },
                "id": { "type": "string", "minLength": 1, "description": "Series-id column for long-format panel data (file only). Results contain `summary` and `series`; an unforecastable series gets an error entry without failing the others." },
                "value": { "type": "string", "description": "Value column (default: first numeric column, excluding id in panel mode)." },
                "time": { "type": "string", "description": "Time column (default: first date column)." },
                "sheet": { "type": "string", "description": "Worksheet, or SQLite table / SELECT query." },
                "horizon": { "type": "integer", "minimum": 1, "default": 12 },
                "measure": { "type": "string", "enum": ["rmse", "mad", "mape", "mase", "crps", "wape", "smape"] },
                "methods": { "type": "array", "items": { "type": "string" }, "description": "Methods to compare; include `chronos_bolt` to run the local ONNX model and automatically test an ensemble with requested classical methods. `garch` (returns only, never automatic) forecasts volatility: rows gain `volatility`. `regression_arima` (needs `regressors`, never automatic) fits the regressors with seasonal ARIMA errors of automatically chosen order: the result gains `regression_arima` with the error model and the regressor coefficients (standard errors, z, p). Not for panels." },
                "chronos_model": { "type": "string", "enum": ["chronos-bolt-tiny", "chronos-bolt-small", "chronos-2-small"], "description": "Foundation model for `chronos_bolt` (default chronos-bolt-tiny, ~35 MB; chronos-bolt-small downloads ~191 MB; chronos-2-small ~114 MB, horizon at most 672, takes `regressors` as known-future covariates)." },
                "arima_search": { "type": "string", "enum": ["exact", "fast"], "default": "exact", "description": "Automatic ARIMA selection: `exact` refits the two CSS-best candidates by exact maximum likelihood; `fast` refits only the best (about half the exact-likelihood work; the chosen order can differ). Panels with `fast` report `summary.arima_search_check`: the share of up to 20 sampled series whose exact search picks a different order." },
                "holdout": { "type": "integer", "minimum": 1, "description": "Rank methods on forecasts of the last N points; mutually exclusive with backtest_length." },
                "backtest_length": { "type": "integer", "minimum": 1, "description": "Tail periods for expanding-window refits; uses horizon and optional stride. Results include fold metadata and pooled/per-horizon errors, not each fold's predictions. Not supported with events, regressors, Chronos or ensembles." },
                "stride": { "type": "integer", "minimum": 1, "default": 1, "description": "Periods between expanding-window origins; requires backtest_length." },
                "regressors": { "type": "array", "description": "Regressor columns for `multiple_linear_regression` and `regression_arima`. With chronos_model chronos-2-small they are known-future covariates: the rows after the last value of the target must give their values for the whole horizon.", "items": { "type": "object", "properties": { "column": { "type": "string" }, "lag": { "type": "integer", "minimum": 0 } }, "required": ["column"] } },
                "events": { "type": "array", "description": "Known events: { name, start (date label or 1-based period), duration, every }.", "items": { "type": "object" } },
                "events_from": { "type": ["string", "array"], "items": { "type": "string" }, "description": "Data file(s) of event dates, e.g. from fetch_data with source holidays: each dated row is an occurrence of one event named after the file, in the period that contains the date (daily data: that date); dates outside the history and horizon are ignored. Needs dated labels." },
                "resample": { "type": "object", "description": "Downsample the series (and regressor columns) to calendar periods first, as a model data entry's `resample:`: weeks labelled by their last day, months/quarters/years by their first day; periods without values are missing; upsampling is refused. Needs dated labels; not for panels.", "properties": { "to": { "type": "string", "enum": ["daily", "weekly", "monthly", "quarterly", "yearly"] }, "how": { "type": "string", "enum": ["sum", "mean", "last", "first", "max", "min"] }, "week_end": { "type": "string", "enum": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"], "description": "Last day of a week (weekly only; default sun)." } }, "required": ["to", "how"] }
            } },
            "annotations": ro(),
        }),
        json!({
            "name": "forecast_hierarchy",
            "title": "Hierarchical forecast from data",
            "description": "Forecast a hierarchy end to end from a long-format file of leaf series: aggregates are built by summing leaf histories, every node is forecast (same options as forecast_data), joint sample paths are simulated by a block bootstrap of in-sample residuals drawn at the same dates for every node, and everything is reconciled (default `mint_shrink` with those time-aligned residuals). Structure: `id` plus `hierarchy` (edges array or a JSON/CSV file path), or `keys` (columns) with `crossed: true` for grouped totals (every key combination) or nested otherwise. Every leaf must cover the same periods. Returns per-node base methods, reconciled forecasts with intervals from the reconciled joint paths, and notes. `paths: 0` gives point forecasts only; `include_paths` returns the reconciled scenario rows.",
            "inputSchema": { "type": "object", "properties": {
                "file": { "type": "string" }, "sheet": { "type": "string" },
                "id": { "type": "string" }, "hierarchy": { "description": "Edges [{parent, child}] or a JSON/CSV file path." },
                "keys": { "type": "array", "items": { "type": "string" } }, "crossed": { "type": "boolean", "default": false },
                "value": { "type": "string" }, "time": { "type": "string" },
                "horizon": { "type": "integer", "minimum": 1, "default": 12 },
                "method": { "type": "string", "enum": ["bottom_up", "top_down", "middle_out", "ols", "wls_struct", "wls_var", "mint_shrink"], "default": "mint_shrink" },
                "level": { "type": "integer", "minimum": 0 },
                "paths": { "type": "integer", "minimum": 0, "default": 1000 },
                "non_negative": { "type": "boolean", "default": false, "description": "Constrain reconciled forecasts and paths to be ≥ 0 (projection methods: weighted least squares with leaves ≥ 0; others: negative leaves set to zero), keeping them coherent." },
                "include_paths": { "type": "boolean", "default": false },
                "interval": { "type": "number", "exclusiveMinimum": 0, "exclusiveMaximum": 1, "default": 0.95 },
                "measure": { "type": "string", "enum": ["rmse", "mad", "mape", "mase", "crps", "wape", "smape"] },
                "methods": { "type": "array", "items": { "type": "string" } },
                "holdout": { "type": "integer", "minimum": 1 }, "backtest_length": { "type": "integer", "minimum": 1 }, "stride": { "type": "integer", "minimum": 1 },
                "seed": { "type": "integer", "minimum": 0 }
            }, "required": ["file"] },
            "annotations": ro(),
        }),
        json!({
            "name": "reconcile_forecasts",
            "title": "Hierarchy reconciliation",
            "description": "Make forecasts coherent over a strict tree/forest. `bottom_up` (default) needs exactly one input per leaf; `top_down` (forecast proportions), `middle_out` (with `level`), `ols`, `wls_struct`, `wls_var` and `mint_shrink` need a base forecast for every node; `wls_var`/`mint_shrink` also need in-sample `residuals` (time-aligned across nodes for MinT). Projection methods support up to 500 leaves / 2,000 nodes (MinT shrink: 1,000 nodes). Labels must match. Optional paths must be aligned joint scenario rows; they pass through the same reconciliation, and dependence is not inferred. Aggregate intervals come from reconciled paths, never sums of marginal interval endpoints; with points only, no intervals are fabricated. Returns every node (with `base` for non-bottom-up methods); rejects output above 16 million numeric values.",
            "inputSchema": { "type": "object", "properties": {
                "hierarchy": { "type": "array", "minItems": 1, "items": {
                    "type": "object", "properties": { "parent": { "type": "string", "minLength": 1 }, "child": { "type": "string", "minLength": 1 } },
                    "required": ["parent", "child"], "additionalProperties": false
                } },
                "series": { "type": "array", "minItems": 1, "items": {
                    "type": "object", "properties": {
                        "id": { "type": "string", "minLength": 1 },
                        "labels": { "type": "array", "minItems": 1, "items": { "type": "string" } },
                        "forecast": { "type": "array", "minItems": 1, "items": { "type": "number" } },
                        "paths": { "type": "array", "description": "Optional joint scenario rows; same row count across every series, each row matching labels.", "items": { "type": "array", "items": { "type": "number" } } },
                        "residuals": { "type": "array", "description": "In-sample one-step residuals (wls_var, mint_shrink).", "items": { "type": "number" } }
                    }, "required": ["id", "labels", "forecast"], "additionalProperties": false
                } },
                "interval": { "type": "number", "exclusiveMinimum": 0, "exclusiveMaximum": 1, "default": 0.95 },
                "method": { "type": "string", "enum": ["bottom_up", "top_down", "middle_out", "ols", "wls_struct", "wls_var", "mint_shrink"], "default": "bottom_up" },
                "level": { "type": "integer", "minimum": 0, "description": "Middle-out anchor depth (0 = roots)." },
                "non_negative": { "type": "boolean", "default": false, "description": "Constrain reconciled forecasts and paths to be ≥ 0 (projection methods: weighted least squares with leaves ≥ 0; others: negative leaves set to zero), keeping them coherent." }
            }, "required": ["hierarchy", "series"], "additionalProperties": false },
            "annotations": ro(),
        }),
        json!({
            "name": "decision_table",
            "title": "Decision table",
            "description": "Sweep one or two decision variables over evenly spaced values (every allowed value when there are few) and report an output statistic in each cell, all with the same seed (common random numbers). Categorical decisions use 1-based indices. At most 400 cells.",
            "inputSchema": { "type": "object", "properties": {
                "model": { "type": "string" }, "path": { "type": "string" }, "base_dir": { "type": "string" },
                "variables": { "type": "array", "minItems": 1, "maxItems": 2, "items": { "type": "string" } },
                "output": { "type": "string" },
                "stat": { "type": "string", "enum": ["mean", "median", "std", "variance", "min", "max", "percentile", "prob_above", "prob_below", "cpk", "z_total", "defects_ppm", "cvar"], "default": "mean", "description": "`cvar` needs `risk` on the output; `cpk`, `z_total` and `defects_ppm` need `spec`." },
                "p": { "type": "number" }, "threshold": { "type": "number" },
                "points": { "type": "integer", "minimum": 2, "default": 5 },
                "minimize": { "type": "boolean", "default": false },
                "trials": { "type": "integer", "minimum": 1 }, "seed": { "type": "integer", "minimum": 0 }
            }, "required": ["variables", "output"] },
            "annotations": ro(),
        }),
        json!({
            "name": "two_dimensional_simulation",
            "title": "Two-dimensional simulation",
            "description": "Separate uncertainty (what we do not know) from variability (what varies trial to trial). Draws the named `uncertain` assumptions `outer` times; for each draw they are fixed and the rest of the model is simulated for `inner` trials with the same seed. Returns, per output, P5/P50/P95 across outer draws of the inner mean, P5 and P95. Correlations involving uncertainty assumptions are dropped. Set `include_samples` for every outer row.",
            "inputSchema": { "type": "object", "properties": {
                "model": { "type": "string" }, "path": { "type": "string" }, "base_dir": { "type": "string" },
                "uncertain": { "type": "array", "minItems": 1, "items": { "type": "string" } },
                "outer": { "type": "integer", "minimum": 2, "default": 50 },
                "inner": { "type": "integer", "minimum": 2, "default": 1000 },
                "seed": { "type": "integer", "minimum": 0 },
                "include_samples": { "type": "boolean", "default": false }
            }, "required": ["uncertain"] },
            "annotations": ro(),
        }),
        json!({
            "name": "classify_items",
            "title": "ABC/XYZ item classification",
            "description": "Classify items in a long-format file (one row per item and period): ABC by share of the summed value column (A while the cumulative share before the item is below `a`, B below `b`), XYZ by coefficient of variation (X ≤ `x`, Y ≤ `y`), plus the Syntetos–Boylan demand class (smooth/erratic/intermittent/lumpy) where defined. Sorted largest first.",
            "inputSchema": { "type": "object", "properties": {
                "file": { "type": "string" },
                "id": { "type": "string", "minLength": 1 },
                "value": { "type": "string" },
                "time": { "type": "string" },
                "sheet": { "type": "string" },
                "a": { "type": "number", "default": 0.8 },
                "b": { "type": "number", "default": 0.95 },
                "x": { "type": "number", "default": 0.5 },
                "y": { "type": "number", "default": 1.0 }
            }, "required": ["file", "id"], "additionalProperties": false },
            "annotations": ro(),
        }),
        json!({
            "name": "fit_distribution",
            "title": "Fit a distribution to data",
            "description": "Rank candidate distributions for observed values (Anderson–Darling by default). Returns each fit as an 8ball `dist` you can paste into an assumption: the best 8 ranked families (including Johnson SU), then a kernel density (`kde`, `ranked: false`: built from the data, so its scores are in-sample and it has no AIC/BIC).",
            "inputSchema": { "type": "object", "properties": {
                "values": { "type": "array", "items": { "type": "number" } },
                "file": { "type": "string", "description": "Data file (instead of values)." },
                "column": { "type": "string" },
                "rank_by": { "type": "string", "enum": ["anderson_darling", "kolmogorov_smirnov", "aic", "bic"] }
            } },
            "annotations": ro(),
        }),
        json!({
            "name": "statistical_test",
            "title": "Hypothesis test on data columns",
            "description": "Run a hypothesis test on columns of a data file (CSV/Excel/Parquet/SQLite/JSON). Kinds: t (Welch by default; equal_var for Student), paired_t, one_sample_t, mann_whitney, wilcoxon, anova, kruskal, tukey (ANOVA with Tukey HSD pairwise comparisons: mean difference, simultaneous 95% CI, p), dunn (Kruskal-Wallis with Dunn's pairwise comparisons, Holm or Bonferroni adjusted via p_adjust) (numeric `value` split by a `group` column; t/mann_whitney also take two columns `value` and `value2`), paired_t/wilcoxon/pearson/spearman/kendall (row-aligned `value` and `value2`), one_sample_t/wilcoxon against `mu` (only `value`), chi_square (two categorical columns `value` and `group`). Returns the statistic, df, p-value, effect size (Cohen's d, rank-biserial, eta squared, Cramér's V or the correlation), n per sample, rows dropped as missing, assumption checks (Shapiro-Wilk normality, Levene equal variances, expected counts) as information, and a plain-language reading at the 5% level. Tests are two-sided unless `alternative` is less or greater (t-tests, mann_whitney, wilcoxon, correlations; less means the first sample, the paired difference or the correlation is smaller). Rank tests use exact p-values for small samples as SciPy does.",
            "inputSchema": { "type": "object", "properties": {
                "file": { "type": "string" },
                "kind": { "type": "string", "enum": ["t", "paired_t", "one_sample_t", "mann_whitney", "wilcoxon", "anova", "kruskal", "tukey", "dunn", "chi_square", "pearson", "spearman", "kendall"] },
                "value": { "type": "string", "description": "Numeric column (categorical for chi_square)." },
                "group": { "type": "string", "description": "Grouping column (second categorical column for chi_square)." },
                "value2": { "type": "string", "description": "Second column: paired measurement, correlation partner, or the second sample of t/mann_whitney." },
                "mu": { "type": "number", "default": 0, "description": "Hypothesised mean/location for one-sample tests." },
                "equal_var": { "type": "boolean", "default": false, "description": "Student's t-test instead of Welch's." },
                "alternative": { "type": "string", "enum": ["two_sided", "less", "greater"], "default": "two_sided" },
                "p_adjust": { "type": "string", "enum": ["holm", "bonferroni"], "default": "holm", "description": "Adjustment of Dunn's pairwise p-values." },
                "sheet": { "type": "string" }
            }, "required": ["file", "kind", "value"], "additionalProperties": false },
            "annotations": ro(),
        }),
        json!({
            "name": "regression",
            "title": "Linear or logistic regression on data columns",
            "description": "Fit y on an intercept and predictor columns of a data file: ordinary least squares (default) or binary logistic regression (`logistic`; y must have exactly two distinct values, the larger is the event). Text columns are categorical, coded as 0/1 dummies `col[T.level]` against a reference level (default: the first in sorted order; set per column in `reference`, which also makes a numeric column categorical). Rows with a missing value are dropped. Returns coefficients with standard errors, t or z, p-values and 95% CIs; linear: R², adjusted R², F test, residual standard error and residual checks (Shapiro-Wilk normality, Breusch-Pagan constant variance); logistic: odds ratios with CIs, log-likelihood, McFadden pseudo-R², likelihood-ratio test and iterations. Errors explain singular designs, perfect separation and non-binary outcomes. Matches statsmodels OLS and Logit.",
            "inputSchema": { "type": "object", "properties": {
                "file": { "type": "string" },
                "y": { "type": "string", "description": "Outcome column." },
                "x": { "type": "array", "items": { "type": "string" }, "minItems": 1, "description": "Predictor columns." },
                "logistic": { "type": "boolean", "default": false },
                "reference": { "type": "object", "additionalProperties": { "type": "string" }, "description": "Reference level per categorical column, e.g. {\"region\": \"north\"}; naming a numeric column makes it categorical." },
                "sheet": { "type": "string" }
            }, "required": ["file", "y", "x"], "additionalProperties": false },
            "annotations": ro(),
        }),
        json!({
            "name": "estimate_elasticity",
            "title": "Price elasticity from sales history",
            "description": "Estimate the price elasticity of demand from a sales history (rows = periods in time order) in a data file: OLS of ln(units) on ln(price) (the elasticity, term log_price) plus, when given, a promotion flag column (non-zero = promoted, term promotion), a promotion depth column (term depth), seasonality dummies (month, or ISO week of the year, from the `time` date column) and a holiday term (1 in periods containing a date of the `holidays` file). Units and prices must be positive (zero-sales periods are refused; filter them out first). Rows with a missing value are dropped. Returns the elasticity with standard error, t, p and 95% CI, the whole regression (every term, R², adjusted R², F test, residual SE, residual checks) and a reading. Matches statsmodels OLS. A model uses it through `estimates:` + `from_estimate`.",
            "inputSchema": { "type": "object", "properties": {
                "file": { "type": "string" },
                "units": { "type": "string", "description": "Units sold column." },
                "price": { "type": "string", "description": "Price column." },
                "promotion": { "type": "string", "description": "Promotion flag column (non-zero = promoted)." },
                "depth": { "type": "string", "description": "Promotion depth column (e.g. 0.2 for 20% off)." },
                "time": { "type": "string", "description": "Date column (default: the first column of dates)." },
                "seasonality": { "type": "string", "enum": ["none", "month", "week"], "default": "none" },
                "holidays": { "type": "string", "description": "File of holiday dates (first date column)." },
                "sheet": { "type": "string" }
            }, "required": ["file", "units", "price"], "additionalProperties": false },
            "annotations": ro(),
        }),
        json!({
            "name": "estimate_lift",
            "title": "Promotion lift from sales history",
            "description": "Measure promotion lift in a sales history (rows = periods in time order): a baseline OLS of units on a linear trend (default on), seasonality dummies (month or ISO week) and a holiday term is fitted to the periods that are neither promoted nor within `dip_periods` after a promotion, and predicted for every period. Each run of consecutive promoted periods is one promotion: lift = units / baseline − 1 over its periods; its post-promotion dip (pantry loading) is the same ratio over up to `dip_periods` following periods. Returns every promotion, the average lift and average dip over promotions with standard errors and 95% t intervals, the baseline regression and a reading. Needs at least 2 promotions. Matches statsmodels OLS and pandas.",
            "inputSchema": { "type": "object", "properties": {
                "file": { "type": "string" },
                "units": { "type": "string", "description": "Units sold column." },
                "promotion": { "type": "string", "description": "Promotion flag column (non-zero = promoted)." },
                "time": { "type": "string", "description": "Date column (default: the first column of dates)." },
                "seasonality": { "type": "string", "enum": ["none", "month", "week"], "default": "none" },
                "holidays": { "type": "string", "description": "File of holiday dates (first date column)." },
                "trend": { "type": "boolean", "default": true },
                "dip_periods": { "type": "integer", "minimum": 0, "default": 0, "description": "Periods after each promotion measured as the post-promotion dip (and left out of the baseline fit)." },
                "sheet": { "type": "string" }
            }, "required": ["file", "units", "promotion"], "additionalProperties": false },
            "annotations": ro(),
        }),
        json!({
            "name": "scenario_discovery",
            "title": "Scenario discovery (PRIM)",
            "description": "Find the ranges of assumptions where an outcome of interest concentrates, e.g. where profit < 0. Returns a trajectory of boxes (coverage vs density) and a suggested box with at most 3 restricted assumptions.",
            "inputSchema": with_model(json!({
                "output": { "type": "string" },
                "below": { "type": "number", "description": "Interesting when output < below." },
                "above": { "type": "number", "description": "Interesting when output > above." },
                "min_coverage": { "type": "number", "default": 0.5 },
                "trials": { "type": "integer", "minimum": 100 },
                "seed": { "type": "integer", "minimum": 0 }
            })),
            "annotations": ro(),
        }),
        json!({
            "name": "bootstrap",
            "title": "Bootstrap: precision of statistics",
            "description": "How precise are an output's statistics (mean, median, std, P5, P95, min, max)? Standard errors and confidence intervals by resampling one simulation's trials, or by repeating the simulation with new seeds (multi_sim).",
            "inputSchema": with_model(json!({
                "output": { "type": "string" },
                "method": { "type": "string", "enum": ["resample", "multi_sim"], "default": "resample" },
                "samples": { "type": "integer", "minimum": 10, "default": 200 },
                "confidence": { "type": "number", "default": 0.95 },
                "trials": { "type": "integer", "minimum": 2 },
                "seed": { "type": "integer", "minimum": 0 }
            })),
            "annotations": ro(),
        }),
        json!({
            "name": "value_of_information",
            "title": "Value of information (EVPI / EVPPI)",
            "description": "How much it would be worth to learn uncertain quantities before deciding: compares the model's decision alternatives on an output's mean; returns EVPI and per-assumption EVPPI (what to research first).",
            "inputSchema": with_model(json!({
                "output": { "type": "string" },
                "minimize": { "type": "boolean", "default": false },
                "levels": { "type": "integer", "minimum": 2, "default": 5, "description": "Grid points per continuous decision." },
                "trials": { "type": "integer", "minimum": 100 },
                "seed": { "type": "integer", "minimum": 0 }
            })),
            "annotations": ro(),
        }),
        json!({
            "name": "decision_tree",
            "title": "Decision tree",
            "description": "Roll back the model's `decision_tree` (decision, chance and end nodes) under its criterion (expected_value, certainty_equivalent with risk_tolerance, or cvar with alpha; payoffs are maximized). Returns the root value, the best option at every decision node, every node's value, expected value and probability under the optimal policy (`optimal_path` marks the nodes it reaches), one-way sensitivity of the policy to each branch probability (break-even points, siblings rescaled proportionally) and EVPI per chance node and overall (chance nodes taken as independent). Payoff or probability expressions over model nodes are simulated (`trials`, `seed`): probabilities enter at their mean, payoffs per trial; then `std_error` and `simulation` report the Monte Carlo error.",
            "inputSchema": with_model(json!({
                "trials": { "type": "integer", "minimum": 2 },
                "seed": { "type": "integer", "minimum": 0 }
            })),
            "annotations": ro(),
        }),
        json!({
            "name": "fetch_data",
            "title": "Fetch a public time series",
            "description": "Download data to CSV: FRED, World Bank, SEC EDGAR, Alpha Vantage, Polygon, Tiingo, SDMX statistics (ECB, Eurostat, IMF, BIS; not OECD), US BLS, US Treasury Fiscal Data, NASA POWER and Open-Meteo weather, US EIA energy, GB grid carbon intensity, Wikimedia pageviews, a CSV/JSON file at an https URL (the caller is responsible for its terms), or a caller-selected Prometheus/VictoriaMetrics-compatible query_range endpoint. Credentials use the environment/keychain; no inline tokens. Metrics queries produce id,timestamp,value (numeric Unix seconds, not raw samples); gaps stay absent and must be resampled before forecasting. Returns the path and column metadata.",
            "inputSchema": { "type": "object", "properties": {
                "request": { "type": "object", "description": "One of: {source: fred, series, vintage?: YYYY-MM-DD} (vintage: values as published then, from ALFRED) | {source: world_bank, country, indicator} | {source: edgar, company, concept, taxonomy?, period?: annual|quarterly} | {source: alpha_vantage, symbol, interval?: daily|weekly|monthly} | {source: polygon|tiingo, symbol, from, to} (dates YYYY-MM-DD) | {source: sdmx, agency: ecb|eurostat|imf|bis, flow, key, start?, end?} (one series; dates are period starts, 2024-Q2 → 2024-04-01) | {source: bls, series, start_year?, end_year?} (BLS_API_KEY optional) | {source: treasury, dataset, field, date_field?: record_date, filter?} (filter must leave one row per date, e.g. security_desc:eq:Treasury Bills) | {source: fx, base, quote, from, to} (ECB reference rates via Frankfurter, business days) | {source: holidays, country, from_year, to_year, provider?: nager|govuk, region?} (one row per holiday date, value 1; govuk is GB with region england-and-wales|scotland|northern-ireland) | {source: nasa_power, lat, lon, parameter (e.g. T2M), start, end, temporal?: daily|monthly} | {source: open_meteo, lat, lon, variable (e.g. temperature_2m_mean), start, end, kind?: archive|forecast} (free tier non-commercial; OPEN_METEO_API_KEY for commercial use) | {source: eia, route (e.g. electricity/retail-sales), frequency, facets?: {facet: value}, data_column?: value, start?, end?} (EIA_API_KEY; facets must leave one series) | {source: gb_carbon, from, to} (daily mean gCO2/kWh) | {source: pageviews, article, from, to, project?: en.wikipedia, agent?: user} | {source: url, url, format: csv|json, json_path? (e.g. data.items[*]), time, value} (https only, no credentials in the URL, ISO times) | {source: prometheus, endpoint, query, start, end, step, bearer_token_env?}. Metrics start/end are finite ordered Unix seconds (fractional allowed), step is positive seconds; endpoint may include a path prefix but no userinfo/query/fragment. bearer_token_env names a stored credential, never its value." },
                "output": { "type": "string", "description": "CSV file to write." }
            }, "required": ["request", "output"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": true },
        }),
        json!({
            "name": "list_data_sources",
            "title": "List admitted data sources",
            "description": "The admitted public data sources (docs/data-sources.md): name, publisher, terms URL, whether a key is needed (`none`, `optional`, `required`, with its credential name), licence, attribution, update cadence in days, and an example `fetch:` request. Check the licence before use: the Open-Meteo free tier and Nager.Date are non-commercial.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": ro(),
        }),
        json!({
            "name": "refresh_data",
            "title": "Refresh fetched data snapshots",
            "description": "For data entries with a `fetch:` request, download the data and rewrite the snapshot file (`source`) and its `<source>.meta.json` (request, URL without credentials, fetched_at, sha256, units, adjustment, attribution, licence). Runs and validation never fetch; a missing snapshot is a validation error until this runs. Returns each refreshed entry with its metadata.",
            "inputSchema": with_model(json!({
                "names": { "type": "array", "items": { "type": "string" }, "description": "Data entries to refresh (default: every entry with `fetch:`)." }
            })),
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": true },
        }),
        json!({
            "name": "prepare_data",
            "title": "Prepare data (preview)",
            "description": "Run data preparation steps on a data file (`file`, optional `sheet`) or on a model's data entry (`path` or `model` with `entry`; `steps` then replace the entry's `prepare:`), as the model's `prepare:` does when a run reads the data. Nothing is written. Steps, in order: {compute: {name, expr}} (8ball formula over columns, row by row; non-finite results are missing) | {recode: {column, name?, map: {old: new} | bins: [edges] with labels: [...] (right-closed bins), default?}} | {filter: {expr}} or {filter: {column, equals | in | not_in}} (exact text; missing never matches) | {sort: {by: [cols], descending?}} (stable, missing last) | {aggregate: {by: [cols], columns: {out: {column, how: sum|mean|min|max|count|first|last|median}}}} | {pivot_wider: {id, names_from, values_from}} | {pivot_longer: {id, columns?, names_to, values_to}} | {rename: {old: new}} | {select: [cols]} | {drop_missing: {columns?}} | {fill_missing: {column, value | method: previous|next|mean}}. Returns the column names, the rows (first `rows` only if given), the total row count and rows in → out per step; errors name the step and column.",
            "inputSchema": with_model(json!({
                "file": { "type": "string", "description": "Data file (CSV, TSV, Excel/ODS, JSON, Parquet, SQLite). Give this or a model with `entry`." },
                "sheet": { "type": "string", "description": "Sheet or table of `file`." },
                "entry": { "type": "string", "description": "Data entry of the model." },
                "steps": { "type": "array", "items": { "type": "object" }, "description": "Preparation steps (default: the entry's `prepare:`)." },
                "rows": { "type": "integer", "minimum": 0, "description": "Return only the first N rows (default: all)." }
            })),
            "annotations": ro(),
        }),
        json!({
            "name": "resample_data",
            "title": "Resample a dated series",
            "description": "Downsample a dated series of a data file to calendar periods, as `8ball data resample` and a data entry's `resample:` do: weeks are labelled by their last day (`week_end`, default sun), months, quarters and years by their first day, and periods without values are null. Nothing is written. Returns `name` (the value column), `time` (the time column), `labels`, `values` and `frequency`.",
            "inputSchema": { "type": "object", "properties": {
                "file": { "type": "string", "description": "Data file (CSV, TSV, Excel/ODS, JSON, Parquet, SQLite)." },
                "sheet": { "type": "string", "description": "Sheet or table of `file`." },
                "time": { "type": "string", "description": "Time column (default: the first column of dates)." },
                "value": { "type": "string", "description": "Value column (default: the first numeric column)." },
                "to": { "type": "string", "enum": ["daily", "weekly", "monthly", "quarterly", "yearly"] },
                "how": { "type": "string", "enum": ["sum", "mean", "last", "first", "max", "min"] },
                "week_end": { "type": "string", "enum": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"], "description": "Last day of a week (with `to: weekly`)." }
            }, "required": ["file", "to", "how"] },
            "annotations": ro(),
        }),
        json!({
            "name": "import_excel",
            "title": "Import an Excel model",
            "description": "Turn a spreadsheet model (.xlsx, .xlsm, .xls, .ods) into an 8ball model, as `8ball import-excel`: formula cells become formulas, the constants they read become inputs, the output cells become outputs. Returns the model (YAML) and a report listing every cell that is not converted exactly (cell, formula, status, reason) plus the cell → node map; refused cells are not an error. `uncertain` turns imported inputs into assumptions under your names (sampling streams are keyed by name). With `output_model`, also writes the model and `<model>.import.json` next to it.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string", "description": "Workbook file." },
                "outputs": { "type": "array", "items": { "type": "string" }, "description": "Output cells, e.g. [\"Model!C9\"]. Default: every formula cell on `sheet` that no other formula reads." },
                "sheet": { "type": "string", "description": "Sheet whose unread formula cells are the default outputs (default: the first sheet)." },
                "uncertain": { "type": "array", "description": "Constant cells to import as assumptions: {cell: \"Model!C7\", name: \"operating_costs\", dist: {type: normal, mean: 15000, sd: 1000}, truncate?: {min, max}}. A distribution parameter may name another cell (\"Model!B4\", or \"B4\" on the same sheet), which is imported as an input.", "items": { "type": "object", "properties": {
                    "cell": { "type": "string" }, "name": { "type": "string" }, "dist": { "type": "object" }, "truncate": { "type": "object" }
                }, "required": ["cell", "name", "dist"] } },
                "iterate": { "type": "boolean", "description": "Import circular references as formulas solved by iteration with the workbook's iteration settings (default false: cycles are refused)." },
                "ref_as_missing": { "type": "boolean", "description": "Import #REF! (a literal or a lookup table argument) as a missing value (NaN), reported approximated (default false: refused with its dependents)." },
                "output_model": { "type": "string", "description": "Model file to write (optional); the report goes next to it as <model stem>.import.json." },
                "overwrite": { "type": "boolean", "default": false, "description": "Replace existing model and report files." }
            }, "required": ["path"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": true, "openWorldHint": false },
        }),
        json!({
            "name": "compare_runs",
            "title": "Compare saved runs",
            "description": "Compare two or more saved runs side by side, as `8ball compare`: each output's mean, median, standard deviation, P5, P95 and certainty in every run, the difference from the first run (the baseline) and whether it is beyond Monte Carlo error (|difference| > 1.96 standard errors of the difference; `beyond_error` is null where not tested: median, P5 and P95 always). Runs are independent samples: same-seed or Latin hypercube / Sobol runs make the test conservative.",
            "inputSchema": { "type": "object", "properties": {
                "runs": { "type": "array", "minItems": 2, "items": { "type": ["string", "object"] }, "description": "Runs, baseline first: paths of result JSON files (run_simulation output, `8ball run --json`, `run --out` results.json or its folder), history entry ids or branches of `model_path`, or run_simulation result objects." },
                "model_path": { "type": "string", "description": "Model file whose history holds the entries named in `runs`." },
                "labels": { "type": "array", "items": { "type": "string" }, "description": "Names for the runs (default: the path or entry, or run N for result objects)." }
            }, "required": ["runs"] },
            "annotations": ro(),
        }),
        json!({
            "name": "write_report",
            "title": "Write a report (HTML, PDF, Excel)",
            "description": "Simulate the model once and write a self-contained HTML report (charts, statistics, sensitivity, assumptions, receipt) to `output`, the same report as a PDF (vector charts, embedded font) to `pdf`, and/or an Excel workbook (sheets Inputs, Assumptions, Outputs with statistics and percentiles 1-99, Sensitivity, Charts with native Excel charts, Run) to `xlsx`. Give at least one. With `scenario`, the report is of that scenario. With `scenarios: true`, runs the base and every scenario as run_scenarios and writes the scenario report instead (`pdf` and/or `xlsx`: overrides, comparison, each run's statistics). Returns `written` (the first file), `bytes` and every file written in `files`.",
            "inputSchema": with_model(json!({
                "output": { "type": "string", "description": "Path of the .html file to write." },
                "pdf": { "type": "string", "description": "Path of the .pdf file to write." },
                "xlsx": { "type": "string", "description": "Path of the .xlsx workbook to write." },
                "trials": { "type": "integer", "minimum": 1 },
                "seed": { "type": "integer", "minimum": 0 },
                "scenario": { "type": "string", "description": "Report on this scenario of the model instead of the base model." },
                "scenarios": { "type": "boolean", "default": false, "description": "Write the scenario comparison report (PDF and/or xlsx) of the base and every scenario." }
            })),
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false },
        }),
    ]
}

// ---------------------------------------------------------------------------------------------
// Tool implementations

fn s<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a.get(k).and_then(Value::as_str)
}

fn opt_err(e: eightball_opt::OptError) -> String {
    match e {
        eightball_opt::OptError::Invalid(d) => format!(
            "the model has errors:\n{}",
            d.iter()
                .map(|x| format!("{} {}: {}", x.code, x.path, x.message))
                .collect::<Vec<_>>()
                .join("\n")
        ),
        other => other.to_string(),
    }
}

fn u(a: &Value, k: &str) -> Option<u64> {
    a.get(k).and_then(Value::as_u64)
}

/// The model and the folder its relative data paths resolve against.
fn load_model(a: &Value) -> Result<(Model, Option<PathBuf>), String> {
    let base_arg = s(a, "base_dir").map(PathBuf::from);
    match (s(a, "model"), s(a, "path")) {
        (Some(text), _) => {
            let fmt = if text.trim_start().starts_with('{') {
                io::Format::Json
            } else {
                io::Format::Yaml
            };
            let m = io::from_str(text, fmt).map_err(|e| match (e.line, e.column) {
                (Some(l), Some(c)) => format!("parse error at line {l}, column {c}: {}", e.message),
                _ => format!("parse error: {}", e.message),
            })?;
            Ok((m, base_arg.or_else(eightball_templates::data_dir)))
        }
        (None, Some(p)) => {
            let m = eightball_crypt::load_model(Path::new(p)).map_err(|e| e.to_string())?;
            let base = base_arg.or_else(|| Path::new(p).parent().map(Path::to_path_buf));
            Ok((m, base))
        }
        (None, None) => Err("give the model as `model` (YAML text) or `path` (file)".into()),
    }
}

fn diagnostics_json(d: &[eightball_model::Diagnostic]) -> Value {
    json!(
        d.iter()
            .map(|x| json!({
                "severity": if x.severity == Severity::Error { "error" } else { "warning" },
                "code": x.code, "path": x.path, "message": x.message,
            }))
            .collect::<Vec<_>>()
    )
}

fn sim_err(e: eightball_sim::SimError) -> String {
    match e {
        eightball_sim::SimError::Invalid(d) => format!(
            "the model has errors; fix them first:\n{}",
            d.iter()
                .map(|x| format!("{} {}: {}", x.code, x.path, x.message))
                .collect::<Vec<_>>()
                .join("\n")
        ),
        other => other.to_string(),
    }
}

pub fn call(name: &str, a: &Value) -> Result<Value, String> {
    match name {
        "model_schema" => Ok(eightball_model::json_schema()),
        "list_templates" => Ok(
            json!({ "templates": eightball_templates::TEMPLATES.iter().map(|t| json!({
            "id": t.id, "name": t.name,
            "description": t.text.lines().find_map(|l| l.strip_prefix("description:")).map(str::trim),
        })).collect::<Vec<_>>() }),
        ),
        "list_data_sources" => Ok(
            json!({ "sources": eightball_connectors::catalog().iter().map(|r| json!({
            "name": r.name, "publisher": r.publisher, "terms_url": r.terms_url,
            "key": match (r.key_env, r.key_required) { (None, _) => "none", (Some(_), false) => "optional", (Some(_), true) => "required" },
            "key_env": r.key_env, "licence": r.licence, "attribution": r.attribution,
            "cadence_days": r.cadence_days,
            "example": serde_json::from_str::<Value>(r.example).expect("catalog examples are JSON"),
        })).collect::<Vec<_>>() }),
        ),
        "get_template" => {
            let id = s(a, "id").ok_or("`id` is required")?;
            let t =
                eightball_templates::get(id).ok_or_else(|| format!("unknown template '{id}'"))?;
            let mut out = json!({ "id": t.id, "yaml": t.text });
            if let Some(dir) = s(a, "write_to") {
                let dir = Path::new(dir);
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                let p = dir.join(format!("{id}.8ball.yaml"));
                std::fs::write(&p, t.text).map_err(|e| e.to_string())?;
                if t.text.contains("source: data/") {
                    eightball_templates::write_data(dir).map_err(|e| e.to_string())?;
                }
                out["path"] = json!(p.display().to_string());
            }
            Ok(out)
        }
        "validate_model" => {
            let (m, base) = load_model(a)?;
            let mut diags = eightball_model::validate(&m);
            diags.extend(eightball_model::snapshot::check(
                &m,
                base.as_deref(),
                s(a, "path").unwrap_or("MODEL"),
                eightball_model::snapshot::now_unix(),
            ));
            diags.extend(eightball_sim::forecasting::alignment_warnings(
                &m,
                base.as_deref(),
            ));
            if diags.iter().all(|d| !matches!(d.code, "E002" | "E003")) {
                match eightball_formula::Program::compile(&m) {
                    Err(more) => diags.extend(more),
                    Ok(_) => diags.extend(eightball_sim::lint::lint(&m)),
                }
            }
            let ok = diags.iter().all(|d| d.severity != Severity::Error);
            Ok(json!({
                "ok": ok,
                "content_hash": eightball_model::content_hash(&m),
                "counts": { "assumptions": m.assumptions.len(), "formulas": m.formulas.len(), "outputs": m.outputs.len(), "decisions": m.decisions.len() },
                "diagnostics": diagnostics_json(&diags),
            }))
        }
        "run_simulation" => {
            let (mut m, base) = load_model(a)?;
            for (k, v) in a
                .get("inputs")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                let slot = m
                    .inputs
                    .get_mut(k)
                    .ok_or_else(|| format!("unknown input '{k}'"))?;
                *slot = serde_json::from_value(v.clone()).map_err(|_| {
                    format!("input '{k}': expected a number, list, boolean or text")
                })?;
            }
            let decisions = a
                .get("decisions")
                .and_then(Value::as_object)
                .map(|o| {
                    o.iter()
                        .filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x)))
                        .collect()
                })
                .unwrap_or_default();
            let sampling = match s(a, "sampling") {
                None => None,
                Some(x) => Some(
                    serde_json::from_value(json!(x))
                        .map_err(|_| format!("unknown sampling '{x}'"))?,
                ),
            };
            let o = eightball_sim::RunOptions {
                trials: u(a, "trials"),
                seed: u(a, "seed"),
                sampling,
                decisions,
                base_dir: base,
                ..Default::default()
            };
            let r = match s(a, "scenario") {
                Some(name) => eightball_sim::run_scenario(&m, name, &o).map(|(_, r)| r),
                None => eightball_sim::run(&m, &o),
            }
            .map_err(sim_err)?;
            let mut v = serde_json::to_value(&r).map_err(|e| e.to_string())?;
            // Agents rarely need per-assumption summaries; keep the payload focused.
            if let Some(obj) = v.as_object_mut() {
                obj.remove("assumptions");
            }
            Ok(v)
        }
        "sensitivity" => {
            let (m, base) = load_model(a)?;
            let o = eightball_sim::RunOptions {
                base_dir: base,
                ..Default::default()
            };
            match s(a, "method").unwrap_or("tornado") {
                "sobol" => eightball_sim::sobol::sobol(&m, &o, u(a, "samples").unwrap_or(4096))
                    .map_err(sim_err)
                    .and_then(|r| serde_json::to_value(r).map_err(|e| e.to_string())),
                "tornado" => eightball_sim::tornado::tornado(&m, &o, &[0.1, 0.9])
                    .map_err(sim_err)
                    .and_then(|r| serde_json::to_value(r).map_err(|e| e.to_string())),
                other => Err(format!("unknown method '{other}' (tornado or sobol)")),
            }
        }
        "optimize" => {
            let (m, base) = load_model(a)?;
            let algorithm = match s(a, "algorithm") {
                None => None,
                Some(x) => Some(
                    serde_json::from_value(json!(x))
                        .map_err(|_| format!("unknown algorithm '{x}'"))?,
                ),
            };
            let o = eightball_opt::OptOptions {
                seed: u(a, "seed"),
                trials: u(a, "trials"),
                max_candidates: u(a, "max_candidates"),
                islands: u(a, "islands"),
                algorithm,
                base_dir: base,
                ..Default::default()
            };
            let r = eightball_opt::optimize(&m, &o).map_err(opt_err)?;
            let pick = |i: usize| serde_json::to_value(&r.candidates[i]).unwrap_or(Value::Null);
            let mut out = json!({
                "method": r.method, "seed": r.seed, "evaluations": r.evaluations, "budget": r.budget,
                "trials_per_candidate": r.trials_per_candidate, "warnings": r.warnings,
                "objectives": m.optimize.as_ref().map(|o| serde_json::to_value(&o.objectives).unwrap_or_default()),
            });
            if let Some(b) = r.best {
                out["best"] = pick(b);
            }
            if !r.pareto.is_empty() {
                out["pareto"] = json!(r.pareto.iter().map(|&i| pick(i)).collect::<Vec<_>>());
            }
            if let (Some(p), Some(b)) = (s(a, "apply_to"), r.best_candidate()) {
                eightball_crypt::write(
                    Path::new(p),
                    io::to_yaml_string(&eightball_opt::apply(&m, &b.decisions)),
                )
                .map_err(|e| format!("cannot write {p}: {e}"))?;
                out["applied_to"] = json!(p);
            }
            Ok(out)
        }
        "efficient_frontier" => {
            let (m, base) = load_model(a)?;
            let o = eightball_opt::OptOptions {
                seed: u(a, "seed"),
                trials: u(a, "trials"),
                max_candidates: u(a, "max_candidates"),
                islands: u(a, "islands"),
                base_dir: base,
                ..Default::default()
            };
            let points = u(a, "points").unwrap_or(10) as usize;
            let f = eightball_opt::frontier(&m, points, &o).map_err(opt_err)?;
            serde_json::to_value(f).map_err(|e| e.to_string())
        }
        "forecast_data" => forecast_data(a),
        "forecast_hierarchy" => forecast_hierarchy(a),
        "reconcile_forecasts" => {
            let request: eightball_forecast::reconcile::ReconcileRequest =
                serde_json::from_value(a.clone()).map_err(|e| format!("reconciliation: {e}"))?;
            let result = eightball_forecast::reconcile::reconcile(&request)?;
            serde_json::to_value(result).map_err(|e| e.to_string())
        }
        "decision_table" => {
            let (m, base) = load_model(a)?;
            let names = |k: &str| -> Vec<String> {
                a.get(k)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            };
            let stat: eightball_model::StatKind =
                serde_json::from_value(json!(s(a, "stat").unwrap_or("mean")))
                    .map_err(|_| "unknown `stat`".to_string())?;
            let sref = eightball_model::StatRef {
                output: s(a, "output").ok_or("`output` is required")?.into(),
                stat,
                p: a.get("p").and_then(Value::as_f64),
                threshold: a.get("threshold").and_then(Value::as_f64),
            };
            let o = eightball_sim::RunOptions {
                trials: u(a, "trials"),
                seed: u(a, "seed"),
                base_dir: base,
                ..Default::default()
            };
            let minimize = a.get("minimize").and_then(Value::as_bool).unwrap_or(false);
            let t = eightball_opt::tools::decision_table(
                &m,
                &names("variables"),
                &sref,
                u(a, "points").unwrap_or(5) as usize,
                !minimize,
                &o,
            )?;
            serde_json::to_value(t).map_err(|e| e.to_string())
        }
        "two_dimensional_simulation" => {
            let (m, base) = load_model(a)?;
            let uncertain: Vec<String> = a
                .get("uncertain")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(String::from))
                .collect();
            let o = eightball_sim::RunOptions {
                seed: u(a, "seed"),
                base_dir: base,
                ..Default::default()
            };
            let r = eightball_opt::tools::two_dimensional(
                &m,
                &uncertain,
                u(a, "outer").unwrap_or(50) as usize,
                u(a, "inner").unwrap_or(1000),
                &o,
            )?;
            let mut v = serde_json::to_value(r).map_err(|e| e.to_string())?;
            if !a
                .get("include_samples")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                for out in v["outputs"].as_array_mut().into_iter().flatten() {
                    out.as_object_mut().map(|o| o.remove("samples"));
                }
            }
            Ok(v)
        }
        "classify_items" => {
            let file = s(a, "file").ok_or("classify_items needs `file`")?;
            let id = s(a, "id").ok_or("classify_items needs `id`")?;
            let table =
                eightball_data::load(Path::new(file), s(a, "sheet")).map_err(|e| e.to_string())?;
            let panel = eightball_data::panel(&table, id, s(a, "time"), s(a, "value"))
                .map_err(|e| e.to_string())?;
            let items: Vec<(String, Vec<Option<f64>>)> =
                panel.into_iter().map(|s| (s.name, s.values)).collect();
            let d = eightball_forecast::classify::Cutoffs::default();
            let f = |k: &str, v: f64| a.get(k).and_then(Value::as_f64).unwrap_or(v);
            let cut = eightball_forecast::classify::Cutoffs {
                a: f("a", d.a),
                b: f("b", d.b),
                x: f("x", d.x),
                y: f("y", d.y),
            };
            Ok(json!(eightball_forecast::classify::abc_xyz(&items, cut)?))
        }
        "fit_distribution" => {
            let values: Vec<f64> = match (a.get("values").and_then(Value::as_array), s(a, "file")) {
                (Some(v), _) => v.iter().filter_map(Value::as_f64).collect(),
                (None, Some(f)) => {
                    let t = eightball_data::load(Path::new(f), None).map_err(|e| e.to_string())?;
                    let col = match s(a, "column") {
                        Some(c) => t.column(c).map_err(|e| e.to_string())?,
                        None => t
                            .columns
                            .iter()
                            .find(|c| c.numeric_share() > 0.9)
                            .ok_or("no numeric column")?,
                    };
                    col.numbers().into_iter().flatten().collect()
                }
                (None, None) => return Err("give `values` or `file`".into()),
            };
            use eightball_stats::fit::RankBy;
            let rank = match s(a, "rank_by").unwrap_or("anderson_darling") {
                "anderson_darling" => RankBy::AndersonDarling,
                "kolmogorov_smirnov" => RankBy::KolmogorovSmirnov,
                "aic" => RankBy::Aic,
                "bic" => RankBy::Bic,
                other => return Err(format!("unknown rank_by '{other}'")),
            };
            let fits = eightball_stats::fit::fit(&values, None, rank).map_err(|e| e.to_string())?;
            // The best 8 ranked fits, then the unranked kernel density.
            let shown: Vec<_> = fits
                .iter()
                .filter(|f| f.ranked)
                .take(8)
                .chain(fits.iter().filter(|f| !f.ranked))
                .collect();
            Ok(json!({ "n": values.len(), "fits": shown }))
        }
        "statistical_test" => statistical_test(a),
        "regression" => regression(a),
        "estimate_elasticity" => estimate(a, "elasticity"),
        "estimate_lift" => estimate(a, "lift"),
        "scenario_discovery" => {
            let (m, base) = load_model(a)?;
            let output = s(a, "output").ok_or("`output` is required")?;
            let o = eightball_sim::RunOptions {
                trials: Some(u(a, "trials").unwrap_or(10_000)),
                seed: u(a, "seed"),
                base_dir: base,
                ..Default::default()
            };
            let f = |k: &str| a.get(k).and_then(Value::as_f64);
            let r = eightball_sim::prim::discover(
                &m,
                &o,
                output,
                f("below"),
                f("above"),
                f("min_coverage").unwrap_or(0.5),
            )
            .map_err(sim_err)?;
            serde_json::to_value(r).map_err(|e| e.to_string())
        }
        "bootstrap" => {
            let (m, base) = load_model(a)?;
            let output = s(a, "output").ok_or("`output` is required")?;
            let method = match s(a, "method").unwrap_or("resample") {
                "resample" => eightball_sim::bootstrap::Method::Resample,
                "multi_sim" => eightball_sim::bootstrap::Method::MultiSim,
                other => return Err(format!("unknown method '{other}'")),
            };
            let o = eightball_sim::RunOptions {
                trials: u(a, "trials"),
                seed: u(a, "seed"),
                base_dir: base,
                ..Default::default()
            };
            let conf = a.get("confidence").and_then(Value::as_f64).unwrap_or(0.95);
            let r = eightball_sim::bootstrap::bootstrap(
                &m,
                &o,
                output,
                method,
                u(a, "samples").unwrap_or(200) as usize,
                conf,
            )
            .map_err(sim_err)?;
            serde_json::to_value(r).map_err(|e| e.to_string())
        }
        "value_of_information" => {
            let (m, base) = load_model(a)?;
            let output = s(a, "output").ok_or("`output` is required")?;
            let minimize = a.get("minimize").and_then(Value::as_bool).unwrap_or(false);
            let seed = u(a, "seed").or(m.settings.seed).unwrap_or(1);
            let r = eightball_opt::voi::voi(
                &m,
                output,
                !minimize,
                u(a, "trials").unwrap_or(10_000),
                seed,
                u(a, "levels").unwrap_or(5),
                base,
            )
            .map_err(sim_err)?;
            serde_json::to_value(r).map_err(|e| e.to_string())
        }
        "decision_tree" => {
            let (m, base) = load_model(a)?;
            let o = eightball_sim::RunOptions {
                trials: u(a, "trials"),
                seed: u(a, "seed"),
                base_dir: base,
                ..Default::default()
            };
            let r = eightball_opt::tree::decision_tree(&m, &o).map_err(sim_err)?;
            serde_json::to_value(r).map_err(|e| e.to_string())
        }
        "fetch_data" => {
            let req: eightball_connectors::Request =
                serde_json::from_value(a.get("request").cloned().unwrap_or_default())
                    .map_err(|e| format!("request: {e}"))?;
            let out = s(a, "output").ok_or("`output` (a .csv path) is required")?;
            let f = eightball_connectors::fetch(&req).map_err(|e| e.to_string())?;
            if let Some(parent) = Path::new(out)
                .parent()
                .filter(|d| !d.as_os_str().is_empty())
            {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(out, f.to_csv()).map_err(|e| format!("cannot write {out}: {e}"))?;
            let last = f
                .labels
                .iter()
                .zip(&f.values)
                .rev()
                .find(|(_, v)| v.is_some());
            let mut result = json!({
                "written": out, "description": f.description, "column": f.name, "time_column": "date",
                "values": f.values.len(), "first": f.labels.first(), "last": last.map(|(l, v)| json!({ "date": l, "value": v })),
                "url": f.url,
            });
            if let Some(ids) = &f.series_ids {
                result["time_column"] = json!("timestamp");
                result["id_column"] = json!("id");
                result["series"] =
                    json!(ids.iter().collect::<std::collections::HashSet<_>>().len());
                result["last"] =
                    last.map_or(Value::Null, |(l, v)| json!({ "timestamp": l, "value": v }));
            }
            Ok(result)
        }
        "refresh_data" => {
            if s(a, "path").is_none() && s(a, "base_dir").is_none() {
                return Err(
                    "refresh_data writes snapshot files: give `path` (or `model` with `base_dir`)"
                        .into(),
                );
            }
            let (m, base) = load_model(a)?;
            let names: Vec<String> = a
                .get("names")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(String::from))
                .collect();
            let refreshed =
                eightball_connectors::refresh(&m, &base.unwrap_or_else(|| ".".into()), &names)?;
            Ok(json!({ "refreshed": refreshed }))
        }
        "write_report" => {
            let (m, base) = load_model(a)?;
            if ["output", "pdf", "xlsx"].iter().all(|k| s(a, k).is_none()) {
                return Err(
                    "give `output` (an .html path), `pdf` (a .pdf path) or `xlsx` (an .xlsx path)"
                        .into(),
                );
            }
            let o = eightball_sim::RunOptions {
                trials: u(a, "trials"),
                seed: u(a, "seed"),
                base_dir: base,
                ..Default::default()
            };
            let today = eightball_report::today_utc();
            if a.get("scenarios").and_then(Value::as_bool) == Some(true) {
                return scenario_report(a, &m, &o, &today);
            }
            let (m, r) = match s(a, "scenario") {
                Some(name) => eightball_sim::run_scenario(&m, name, &o),
                None => eightball_sim::run(&m, &o).map(|r| (m, r)),
            }
            .map_err(sim_err)?;
            let mut files = Vec::new();
            if let Some(out) = s(a, "output") {
                files.push((out, eightball_report::render(&m, &r, &today).into_bytes()));
            }
            if let Some(out) = s(a, "pdf") {
                files.push((out, eightball_report::render_pdf(&m, &r, &today)));
            }
            if let Some(out) = s(a, "xlsx") {
                files.push((out, eightball_report::render_xlsx(&m, &r, &today)?));
            }
            for (out, bytes) in &files {
                std::fs::write(out, bytes).map_err(|e| format!("cannot write {out}: {e}"))?;
            }
            Ok(json!({
                "written": files[0].0, "bytes": files[0].1.len(), "run_id": r.receipt.run_id,
                "files": files.iter().map(|(p, b)| json!({ "path": p, "bytes": b.len() })).collect::<Vec<_>>(),
            }))
        }
        "compare_runs" => compare_runs(a),
        "run_scenarios" => {
            let (m, base) = load_model(a)?;
            let o = run_options(a, base)?;
            let sc = run_scenarios(&m, &o)?;
            serde_json::to_value(sc).map_err(|e| e.to_string())
        }
        "diff_models" => {
            let side = |which: &str| -> Result<Model, String> {
                let mut args = serde_json::Map::new();
                if let Some(p) = s(a, &format!("{which}_path")) {
                    args.insert("path".into(), json!(p));
                }
                if let Some(t) = s(a, &format!("{which}_model")) {
                    args.insert("model".into(), json!(t));
                }
                load_model(&Value::Object(args))
                    .map(|(m, _)| m)
                    .map_err(|e| match e.as_str() {
                        "give the model as `model` (YAML text) or `path` (file)" => {
                            format!("give `{which}_path` or `{which}_model`")
                        }
                        _ => format!("{which}: {e}"),
                    })
            };
            let changes = eightball_store::model_diff(&side("old")?, &side("new")?);
            let count =
                |k: eightball_store::ChangeKind| changes.iter().filter(|c| c.kind == k).count();
            Ok(json!({
                "counts": {
                    "added": count(eightball_store::ChangeKind::Added),
                    "removed": count(eightball_store::ChangeKind::Removed),
                    "changed": count(eightball_store::ChangeKind::Changed),
                },
                "changes": changes,
            }))
        }
        "import_excel" => import_excel(a),
        "prepare_data" => prepare_data(a),
        "resample_data" => resample_data(a),
        other => Err(format!("unknown tool '{other}'")),
    }
}

/// Run options shared by every scenario run: trials, seed, sampling and decisions.
fn run_options(
    a: &Value,
    base: Option<PathBuf>,
) -> Result<eightball_sim::RunOptions<'static>, String> {
    let sampling = match s(a, "sampling") {
        None => None,
        Some(x) => {
            Some(serde_json::from_value(json!(x)).map_err(|_| format!("unknown sampling '{x}'"))?)
        }
    };
    Ok(eightball_sim::RunOptions {
        trials: u(a, "trials"),
        seed: u(a, "seed"),
        sampling,
        decisions: a
            .get("decisions")
            .and_then(Value::as_object)
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x)))
                    .collect()
            })
            .unwrap_or_default(),
        base_dir: base,
        ..Default::default()
    })
}

fn run_scenarios(
    m: &Model,
    o: &eightball_sim::RunOptions,
) -> Result<eightball_store::ScenarioComparison, String> {
    if m.scenarios.is_empty() {
        return Err("the model has no `scenarios` section to compare".into());
    }
    eightball_store::run_scenarios(m, o).map_err(sim_err)
}

/// `write_report` with `scenarios: true`: the scenario PDF and/or workbook.
fn scenario_report(
    a: &Value,
    m: &Model,
    o: &eightball_sim::RunOptions,
    today: &str,
) -> Result<Value, String> {
    if s(a, "output").is_some() || (s(a, "pdf").is_none() && s(a, "xlsx").is_none()) {
        return Err(
            "the scenario report is a PDF (`pdf`) and/or workbook (`xlsx`), not HTML".into(),
        );
    }
    let sc = run_scenarios(m, o)?;
    let mut files = Vec::new();
    if let Some(out) = s(a, "pdf") {
        files.push((out, eightball_report::render_scenarios_pdf(&sc, today)));
    }
    if let Some(out) = s(a, "xlsx") {
        files.push((out, eightball_report::render_scenarios_xlsx(&sc, today)?));
    }
    for (out, bytes) in &files {
        std::fs::write(out, bytes).map_err(|e| format!("cannot write {out}: {e}"))?;
    }
    Ok(json!({
        "written": files[0].0, "bytes": files[0].1.len(), "seed": sc.seed,
        "files": files.iter().map(|(p, b)| json!({ "path": p, "bytes": b.len() })).collect::<Vec<_>>(),
    }))
}

fn compare_runs(a: &Value) -> Result<Value, String> {
    let specs = a
        .get("runs")
        .and_then(Value::as_array)
        .filter(|r| r.len() >= 2)
        .ok_or("`runs` needs at least two runs")?;
    let model = s(a, "model_path").map(Path::new);
    let mut runs = specs
        .iter()
        .enumerate()
        .map(|(i, r)| match r {
            Value::String(spec) => eightball_store::load_run(spec, model),
            _ => eightball_store::record_from_result_json(r)
                .map(|rec| (format!("run {}", i + 1), rec))
                .map_err(|e| format!("runs[{i}]: {e}")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (run, label) in runs.iter_mut().zip(
        a.get("labels")
            .and_then(Value::as_array)
            .into_iter()
            .flatten(),
    ) {
        if let Some(l) = label.as_str() {
            run.0 = l.to_string();
        }
    }
    serde_json::to_value(eightball_store::compare(&runs)).map_err(|e| e.to_string())
}

fn resample_data(a: &Value) -> Result<Value, String> {
    let file = s(a, "file").ok_or("give a data `file`")?;
    let r: eightball_model::Resample = serde_json::from_value(
        json!({ "to": a.get("to"), "how": a.get("how"), "week_end": a.get("week_end") }),
    )
    .map_err(|e| format!("resample: {e}"))?;
    if r.week_end.is_some() && r.to != eightball_model::ResampleFrequency::Weekly {
        return Err("week_end only applies to to: weekly".into());
    }
    let table = eightball_data::load(Path::new(file), s(a, "sheet")).map_err(|e| e.to_string())?;
    let series =
        eightball_data::series(&table, s(a, "time"), s(a, "value")).map_err(|e| e.to_string())?;
    let series = eightball_sim::forecasting::resample(&series, &r)?;
    serde_json::to_value(series).map_err(|e| e.to_string())
}

fn prepare_data(a: &Value) -> Result<Value, String> {
    let steps: Option<Vec<eightball_model::PrepareStep>> = a
        .get("steps")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()).map_err(|e| format!("steps: {e}")))
        .transpose()?;
    let (table, counts) = match (s(a, "file"), s(a, "entry")) {
        (Some(file), _) => {
            let t =
                eightball_data::load(Path::new(file), s(a, "sheet")).map_err(|e| e.to_string())?;
            eightball_data::prepare(t, steps.as_deref().unwrap_or_default())
                .map_err(|e| e.to_string())?
        }
        (None, Some(entry)) => {
            let (mut m, base) = load_model(a)?;
            let d = m
                .data
                .get_mut(entry)
                .ok_or_else(|| format!("unknown data entry '{entry}'"))?;
            if let Some(steps) = steps {
                d.prepare = steps;
            }
            eightball_sim::forecasting::load_data_entry(&m, base.as_deref(), entry)?
        }
        (None, None) => {
            return Err("give a data `file`, or a model (`path` or `model`) with `entry`".into());
        }
    };
    let total = table.rows();
    let shown = u(a, "rows").map_or(total, |n| (n as usize).min(total));
    // A column whose filled cells are all plain numbers is numeric; other cells keep their text.
    let columns: Vec<Vec<Value>> = table
        .columns
        .iter()
        .map(|c| {
            let cells = &c.cells[..shown];
            let numeric = c.cells.iter().all(|x| match x {
                eightball_data::Cell::Text(t) => t.parse::<f64>().is_ok_and(f64::is_finite),
                _ => true,
            });
            cells
                .iter()
                .map(|x| match x {
                    eightball_data::Cell::Text(t) if numeric => json!(t.parse::<f64>().ok()),
                    other => json!(other),
                })
                .collect()
        })
        .collect();
    let rows: Vec<Value> = (0..shown)
        .map(|r| Value::Array(columns.iter().map(|c| c[r].clone()).collect()))
        .collect();
    Ok(json!({
        "columns": table.columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
        "rows": rows,
        "total_rows": total,
        "steps": counts,
    }))
}

fn import_excel(a: &Value) -> Result<Value, String> {
    let path = s(a, "path").ok_or("`path` (a workbook) is required")?;
    let mut options = eightball_excel::ImportOptions::default();
    for c in a
        .get("outputs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let c = c.as_str().ok_or("`outputs` are cells like \"Model!C9\"")?;
        options.outputs.push(
            c.parse()
                .map_err(|e: eightball_excel::ImportError| e.to_string())?,
        );
    }
    options.sheet = s(a, "sheet").map(String::from);
    options.iterate = a.get("iterate").and_then(Value::as_bool).unwrap_or(false);
    options.ref_as_missing = a
        .get("ref_as_missing")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if let Some(u) = a.get("uncertain").filter(|u| !u.is_null()) {
        options.uncertain = serde_json::from_value(u.clone())
            .map_err(|e| format!("invalid list of uncertain cells: {e}"))?;
    }
    let files = s(a, "output_model").map(|m| {
        let m = PathBuf::from(m);
        (eightball_excel::report_path(&m), m)
    });
    if let Some((report_path, model_path)) = &files
        && a.get("overwrite").and_then(Value::as_bool) != Some(true)
    {
        for p in [model_path, report_path] {
            if p.exists() {
                return Err(format!(
                    "{} already exists; pass overwrite: true to replace it",
                    p.display()
                ));
            }
        }
    }

    let (model, report) =
        eightball_excel::import(Path::new(path), &options).map_err(|e| e.to_string())?;
    let mut out = json!({ "model": io::to_string(&model, io::Format::Yaml), "report": report });
    if let Some((report_path, model_path)) = files {
        let mut text = io::to_string(&model, io::Format::from_path(&model_path));
        if !text.ends_with('\n') {
            text.push('\n');
        }
        eightball_crypt::write(&model_path, text)
            .map_err(|e| format!("cannot write {}: {e}", model_path.display()))?;
        let json = serde_json::to_string_pretty(&report).expect("report serializes") + "\n";
        std::fs::write(&report_path, json)
            .map_err(|e| format!("cannot write {}: {e}", report_path.display()))?;
        out["model_path"] = json!(model_path);
        out["report_path"] = json!(report_path);
    }
    Ok(out)
}

fn forecast_data(a: &Value) -> Result<Value, String> {
    use eightball_forecast::{Options, RegressorInput, forecast};
    let id = match a.get("id") {
        None => None,
        Some(v) => Some(
            v.as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or("`id` must be a non-empty column name")?,
        ),
    };
    if id.is_some() {
        if s(a, "file").is_none() {
            return Err("panel forecasting requires `file` and an `id` column".into());
        }
        for name in ["regressors", "events", "events_from", "resample"] {
            if let Some(v) = a.get(name)
                && v.as_array().is_none_or(|items| !items.is_empty())
            {
                return Err(
                    "regressors, events and resample are not supported for panel forecasts yet"
                        .into(),
                );
            }
        }
    }
    let table = match (s(a, "file"), a.get("values").and_then(Value::as_array)) {
        (Some(file), _) => {
            eightball_data::load(Path::new(file), s(a, "sheet")).map_err(|e| e.to_string())?
        }
        (None, Some(vals)) => {
            // In-memory series: `values` (null = missing) and optional `labels` (dates/periods).
            let mut columns = vec![];
            if let Some(labels) = a.get("labels").and_then(Value::as_array) {
                columns.push(eightball_data::Column {
                    name: "period".into(),
                    cells: labels
                        .iter()
                        .map(|l| {
                            eightball_data::Cell::Text(
                                l.as_str().map_or_else(|| l.to_string(), str::to_string),
                            )
                        })
                        .collect(),
                });
            }
            columns.push(eightball_data::Column {
                name: "value".into(),
                cells: vals
                    .iter()
                    .map(|v| {
                        v.as_f64()
                            .map_or(eightball_data::Cell::Empty, eightball_data::Cell::Number)
                    })
                    .collect(),
            });
            eightball_data::Table { columns }
        }
        (None, None) => return Err("give `file` or `values`".into()),
    };
    let panel = id
        .map(|id| eightball_data::panel(&table, id, s(a, "time"), s(a, "value")))
        .transpose()
        .map_err(|e| e.to_string())?;
    let resample: Option<eightball_model::Resample> = match a.get("resample") {
        None | Some(Value::Null) => None,
        Some(r) => Some(serde_json::from_value(r.clone()).map_err(|e| format!("resample: {e}"))?),
    };
    // The series (or a regressor column), resampled when asked.
    let read = |value: Option<&str>| -> Result<eightball_data::Series, String> {
        let s = eightball_data::series(&table, s(a, "time"), value).map_err(|e| e.to_string())?;
        match &resample {
            Some(r) => {
                eightball_sim::forecasting::resample(&s, r).map_err(|e| format!("resample: {e}"))
            }
            None => Ok(s),
        }
    };
    let series = match &panel {
        Some(p) => p.first().cloned().ok_or("the file has no rows")?,
        None => read(s(a, "value"))?,
    };
    let horizon = u(a, "horizon").unwrap_or(12).clamp(1, 1000) as usize;
    let regressors = a
        .get("regressors")
        .and_then(Value::as_array)
        .map(|rs| {
            rs.iter()
                .map(|r| {
                    let col = s(r, "column").ok_or("each regressor needs `column`")?;
                    let values = match &resample {
                        Some(_) => read(Some(col))?.values,
                        None => table.column(col).map_err(|e| e.to_string())?.numbers(),
                    };
                    Ok(RegressorInput {
                        name: col.to_string(),
                        values,
                        lag: u(r, "lag").unwrap_or(0) as usize,
                    })
                })
                .collect::<Result<Vec<_>, String>>()
        })
        .transpose()?
        .unwrap_or_default();
    let event_specs: Vec<eightball_model::EventSpec> = match a.get("events") {
        None => vec![],
        Some(e) => serde_json::from_value(e.clone()).map_err(|e| format!("events: {e}"))?,
    };
    let mut events = eightball_sim::forecasting::resolve_events(&event_specs, &series)?;
    let events_from: Vec<String> = match a.get("events_from") {
        None | Some(Value::Null) => vec![],
        Some(Value::String(f)) => vec![f.clone()],
        Some(v) => serde_json::from_value(v.clone())
            .map_err(|_| "events_from: give a file path or a list of them".to_string())?,
    };
    for file in &events_from {
        let path = Path::new(file);
        let name = path
            .file_stem()
            .map_or("events".into(), |s| s.to_string_lossy().into_owned());
        let table =
            eightball_data::load(path, None).map_err(|e| format!("events_from {file}: {e}"))?;
        let dates = eightball_sim::forecasting::event_dates(&table, None, None)
            .map_err(|e| format!("events_from {file}: {e}"))?;
        events.extend(eightball_sim::forecasting::date_event(
            &name, &dates, &series, horizon,
        )?);
    }
    let base = forecast_options(a, horizon)?;
    let opts = Options {
        period_hint: if panel.is_some() {
            None
        } else {
            series.frequency.season()
        },
        regressors,
        events,
        ..base
    };
    if let Some(series) = panel {
        use eightball_forecast::panel::{PanelInput, forecast_panel};
        let inputs: Vec<_> = series
            .iter()
            .map(|s| PanelInput {
                id: &s.name,
                values: &s.values,
                period_hint: s.frequency.season(),
            })
            .collect();
        let panel = forecast_panel(&inputs, &opts)?;
        let entries: Vec<Value> = panel
            .entries
            .iter()
            .zip(&series)
            .map(|(entry, series)| {
                let mut result = match &entry.forecast {
                    Some(f) => forecast_result(series, f),
                    None => json!({ "error": entry.error }),
                };
                if !entry.quality.is_empty() {
                    result["quality"] = json!(entry.quality);
                }
                result["id"] = json!(entry.id);
                result
            })
            .collect();
        return Ok(json!({ "summary": panel.summary, "series": entries }));
    }
    let f = forecast(&series.values, &opts).map_err(|e| e.to_string())?;
    Ok(forecast_result(&series, &f))
}

/// Horizon, ranking measure, methods and validation shared by the forecasting tools.
fn forecast_options(a: &Value, horizon: usize) -> Result<eightball_forecast::Options, String> {
    use eightball_forecast::{ErrorMeasure, Options, Validation};
    let measure = match s(a, "measure").unwrap_or("rmse") {
        "rmse" => ErrorMeasure::Rmse,
        "mad" => ErrorMeasure::Mad,
        "mape" => ErrorMeasure::Mape,
        "mase" => ErrorMeasure::Mase,
        "crps" => ErrorMeasure::Crps,
        "wape" => ErrorMeasure::Wape,
        "smape" => ErrorMeasure::Smape,
        other => return Err(format!("unknown measure '{other}'")),
    };
    let methods = a
        .get("methods")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    serde_json::from_value(item.clone())
                        .map_err(|_| format!("unknown forecast method {item}"))
                })
                .collect::<Result<Vec<_>, String>>()
        })
        .transpose()?;
    let chronos_model = match s(a, "chronos_model") {
        None => eightball_forecast::ChronosModel::default(),
        Some(name) => eightball_forecast::ChronosModel::from_name(name)
            .ok_or_else(|| format!("unknown chronos_model '{name}'"))?,
    };
    let positive_count = |key: &str| -> Result<Option<usize>, String> {
        a.get(key)
            .map(|v| {
                v.as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .filter(|&n| n > 0)
                    .ok_or_else(|| format!("`{key}` must be a positive integer"))
            })
            .transpose()
    };
    let backtest_length = positive_count("backtest_length")?;
    let stride = positive_count("stride")?;
    let validation = match backtest_length {
        Some(_) if a.get("holdout").is_some() => {
            return Err("holdout and backtest_length are mutually exclusive".into());
        }
        Some(backtest_length) => Validation::RollingWindows {
            backtest_length,
            stride: stride.unwrap_or(1),
        },
        None if stride.is_some() => return Err("stride requires backtest_length".into()),
        None => u(a, "holdout").map_or(Validation::InSample, |n| Validation::Holdout(n as usize)),
    };
    let arima_search = match s(a, "arima_search") {
        None => eightball_forecast::arima::Search::Exact,
        Some(m) => serde_json::from_value(json!(m))
            .map_err(|_| format!("unknown arima_search '{m}' (exact or fast)"))?,
    };
    Ok(Options {
        horizon,
        methods,
        measure,
        validation,
        chronos_model,
        arima_search,
        ..Options::default()
    })
}

fn forecast_hierarchy(a: &Value) -> Result<Value, String> {
    use eightball_forecast::hierarchy::{Request, Structure, forecast};
    use eightball_forecast::panel::PanelInput;
    let file = s(a, "file").ok_or("forecast_hierarchy needs `file`")?;
    let table = eightball_data::load(Path::new(file), s(a, "sheet")).map_err(|e| e.to_string())?;
    let keys: Vec<String> = a
        .get("keys")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    let (series, structure) = match (s(a, "id"), keys.is_empty()) {
        (Some(id), true) => {
            let edges: Vec<eightball_forecast::reconcile::Edge> = match a.get("hierarchy") {
                Some(Value::String(path)) => {
                    eightball_forecast::reconcile::read_edges(Path::new(path))?
                }
                Some(v) => {
                    serde_json::from_value(v.clone()).map_err(|e| format!("hierarchy: {e}"))?
                }
                None => return Err("give `hierarchy` edges (or `keys` instead of `id`)".into()),
            };
            let p = eightball_data::panel(&table, id, s(a, "time"), s(a, "value"))
                .map_err(|e| e.to_string())?;
            (p, Structure::Tree(edges))
        }
        (None, false) => {
            let (p, maps) =
                eightball_data::panel_by_keys(&table, &keys, s(a, "time"), s(a, "value"))
                    .map_err(|e| e.to_string())?;
            let values = p.iter().map(|s| s.name.clone()).zip(maps).collect();
            let crossed = a.get("crossed").and_then(Value::as_bool).unwrap_or(false);
            (
                p,
                Structure::Keys {
                    keys,
                    values,
                    crossed,
                },
            )
        }
        _ => return Err("give either `id` with `hierarchy` edges, or `keys`".into()),
    };
    let first = series.first().ok_or("the file has no rows")?;
    if let Some(odd) = series.iter().find(|s| s.labels != first.labels) {
        return Err(format!(
            "series '{}' has a different time grid from '{}'; every leaf must cover the same periods",
            odd.name, first.name
        ));
    }
    let horizon = u(a, "horizon").unwrap_or(12).clamp(1, 1000) as usize;
    let mut options = forecast_options(a, horizon)?;
    if let Some(i) = a.get("interval").and_then(Value::as_f64) {
        options.interval = i;
    }
    if let Some(seed) = u(a, "seed") {
        options.seed = seed;
    }
    let method = match s(a, "method") {
        None => eightball_forecast::reconcile::Method::MintShrink,
        Some(m) => serde_json::from_value(json!(m))
            .map_err(|_| format!("unknown reconciliation method '{m}'"))?,
    };
    let hint = first.frequency.season();
    let request = Request {
        leaves: series
            .iter()
            .map(|s| PanelInput {
                id: &s.name,
                values: &s.values,
                period_hint: hint,
            })
            .collect(),
        structure,
        labels: eightball_data::future_labels(&first.labels, first.frequency, horizon),
        method,
        level: u(a, "level").map(|l| l as usize),
        options,
        paths: u(a, "paths").unwrap_or(1000).min(100_000) as usize,
        non_negative: a
            .get("non_negative")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };
    let result = forecast(&request)?;
    let mut v = serde_json::to_value(&result).map_err(|e| e.to_string())?;
    if !a
        .get("include_paths")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        for node in v["reconciliation"]["series"]
            .as_array_mut()
            .into_iter()
            .flatten()
        {
            node.as_object_mut().map(|o| o.remove("paths"));
        }
    }
    Ok(v)
}

/// Extract the samples a test needs from a data file, dropping rows with missing values.
fn statistical_test(a: &Value) -> Result<Value, String> {
    use eightball_data::{Cell, Column};
    use eightball_stats::inference::{self, Sample, TestData, TestKind as K, TestOptions};
    let file = s(a, "file").ok_or("statistical_test needs `file`")?;
    let kind: K = serde_json::from_value(a.get("kind").cloned().unwrap_or_default()).map_err(|_| {
        "`kind` must be one of t, paired_t, one_sample_t, mann_whitney, wilcoxon, anova, kruskal, tukey, dunn, chi_square, pearson, spearman, kendall".to_string()
    })?;
    let table = eightball_data::load(Path::new(file), s(a, "sheet")).map_err(|e| e.to_string())?;
    let col = |k: &str| -> Result<Option<&Column>, String> {
        s(a, k)
            .map(|n| table.column(n).map_err(|e| e.to_string()))
            .transpose()
    };
    let (value, group, value2) = (col("value")?, col("group")?, col("value2")?);
    let x = value.ok_or("statistical_test needs `value` (a column name)")?;
    let num = |c: &Cell| c.number().filter(|v| v.is_finite());
    let cat = |c: &Cell| (*c != Cell::Empty).then(|| c.text());
    let name = serde_json::to_value(kind).unwrap_or_default();
    let name = name.as_str().unwrap_or_default();
    let rows = 0..table.rows();
    let mut missing = 0;
    let data = match (kind, group, value2) {
        (K::ChiSquare, Some(g), _) => {
            let (mut av, mut bv) = (Vec::new(), Vec::new());
            for i in rows {
                match (cat(&x.cells[i]), cat(&g.cells[i])) {
                    (Some(p), Some(q)) => {
                        av.push(p);
                        bv.push(q);
                    }
                    _ => missing += 1,
                }
            }
            TestData::Categories([(x.name.clone(), av), (g.name.clone(), bv)])
        }
        (K::ChiSquare, None, _) => {
            return Err("chi_square needs `value` and `group` (two categorical columns)".into());
        }
        (K::T | K::MannWhitney | K::Anova | K::Kruskal | K::Tukey | K::Dunn, Some(g), _) => {
            let mut groups: Vec<Sample> = Vec::new();
            for i in rows {
                match (num(&x.cells[i]), cat(&g.cells[i])) {
                    (Some(v), Some(k)) => match groups.iter_mut().find(|s| s.name == k) {
                        Some(s) => s.values.push(v),
                        None => groups.push(Sample {
                            name: k,
                            values: vec![v],
                        }),
                    },
                    _ => missing += 1,
                }
            }
            if matches!(kind, K::T | K::MannWhitney) && groups.len() != 2 {
                return Err(format!(
                    "{name} compares two groups but '{}' has {} ({}); use anova or kruskal for more",
                    g.name,
                    groups.len(),
                    groups
                        .iter()
                        .map(|s| s.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            TestData::Samples(groups)
        }
        (K::T | K::MannWhitney, None, Some(y)) => {
            let mut one = |c: &Column| {
                let v: Vec<f64> = c.cells.iter().filter_map(num).collect();
                missing += c.cells.len() - v.len();
                Sample {
                    name: c.name.clone(),
                    values: v,
                }
            };
            TestData::Samples(vec![one(x), one(y)])
        }
        (K::T | K::MannWhitney | K::Anova | K::Kruskal | K::Tukey | K::Dunn, None, _) => {
            return Err(format!(
                "{name} needs `group` (a grouping column){}",
                if matches!(kind, K::T | K::MannWhitney) {
                    " or `value2` (a second sample column)"
                } else {
                    ""
                }
            ));
        }
        (K::PairedT | K::Pearson | K::Spearman | K::Kendall | K::Wilcoxon, _, Some(y)) => {
            let (mut av, mut bv) = (Vec::new(), Vec::new());
            for i in rows {
                match (num(&x.cells[i]), num(&y.cells[i])) {
                    (Some(p), Some(q)) => {
                        av.push(p);
                        bv.push(q);
                    }
                    _ => missing += 1,
                }
            }
            TestData::Samples(vec![
                Sample {
                    name: x.name.clone(),
                    values: av,
                },
                Sample {
                    name: y.name.clone(),
                    values: bv,
                },
            ])
        }
        (K::PairedT | K::Pearson | K::Spearman | K::Kendall, _, None) => {
            return Err(format!(
                "{name} needs `value2` (the second, row-aligned column)"
            ));
        }
        (K::OneSampleT | K::Wilcoxon, _, _) => {
            let v: Vec<f64> = x.cells.iter().filter_map(num).collect();
            missing = x.cells.len() - v.len();
            TestData::Samples(vec![Sample {
                name: x.name.clone(),
                values: v,
            }])
        }
    };
    let opts = TestOptions {
        mu: a.get("mu").and_then(Value::as_f64).unwrap_or(0.0),
        equal_var: a.get("equal_var").and_then(Value::as_bool).unwrap_or(false),
        alternative: serde_json::from_value(
            a.get("alternative").cloned().unwrap_or(json!("two_sided")),
        )
        .map_err(|_| "`alternative` must be two_sided, less or greater".to_string())?,
        p_adjust: serde_json::from_value(a.get("p_adjust").cloned().unwrap_or(json!("holm")))
            .map_err(|_| "`p_adjust` must be holm or bonferroni".to_string())?,
    };
    let mut report = inference::run(kind, &data, opts).map_err(|e| e.to_string())?;
    report.missing = missing;
    serde_json::to_value(report).map_err(|e| e.to_string())
}

/// Price elasticity or promotion lift on a data file, through the model's `estimates:` spec.
fn estimate(a: &Value, kind: &str) -> Result<Value, String> {
    let file = s(a, "file").ok_or_else(|| format!("estimate_{kind} needs `file`"))?;
    let mut spec = a.as_object().cloned().unwrap_or_default();
    for k in ["file", "sheet"] {
        spec.remove(k);
    }
    spec.insert("kind".into(), json!(kind));
    spec.insert("data".into(), json!(file));
    let spec: eightball_model::EstimateSpec =
        serde_json::from_value(Value::Object(spec)).map_err(|e| e.to_string())?;
    let table = eightball_data::load(Path::new(file), s(a, "sheet")).map_err(|e| e.to_string())?;
    let holidays = match s(a, "holidays") {
        Some(h) => {
            let t = eightball_data::load(Path::new(h), None).map_err(|e| format!("{h}: {e}"))?;
            Some(
                eightball_sim::forecasting::event_dates(&t, None, None)
                    .map_err(|e| format!("{h}: {e}"))?,
            )
        }
        None => None,
    };
    let est = eightball_sim::estimates::estimate(&table, &spec, holidays.as_deref())?;
    serde_json::to_value(est).map_err(|e| e.to_string())
}

/// Linear or logistic regression of a column on predictor columns, dropping incomplete rows.
fn regression(a: &Value) -> Result<Value, String> {
    use eightball_data::Cell;
    use eightball_stats::regress::{self, Predictor};
    let file = s(a, "file").ok_or("regression needs `file`")?;
    let y_name = s(a, "y").ok_or("regression needs `y` (the outcome column)")?;
    let x_names: Vec<&str> = a
        .get("x")
        .and_then(Value::as_array)
        .map(|v| v.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if x_names.is_empty() {
        return Err("regression needs `x` (one or more predictor columns)".into());
    }
    let logistic = a.get("logistic").and_then(Value::as_bool).unwrap_or(false);
    let reference = a.get("reference").cloned().unwrap_or(json!({}));
    let table = eightball_data::load(Path::new(file), s(a, "sheet")).map_err(|e| e.to_string())?;
    let y = table.column(y_name).map_err(|e| e.to_string())?;
    let xs = x_names
        .iter()
        .map(|n| table.column(n).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(r) = reference
        .as_object()
        .and_then(|o| o.keys().find(|k| !x_names.contains(&k.as_str())))
    {
        return Err(format!(
            "`reference` names '{r}', which is not one of the `x` columns"
        ));
    }
    let num = |c: &Cell| c.number().filter(|v| v.is_finite());
    // A predictor is numeric when every filled cell is a number, else categorical.
    let numeric: Vec<bool> = xs
        .iter()
        .map(|c| {
            c.cells
                .iter()
                .all(|v| *v == Cell::Empty || num(v).is_some())
                && reference.get(&c.name).is_none()
        })
        .collect();
    let complete = |i: usize| {
        let y_ok = if logistic {
            y.cells[i] != Cell::Empty
        } else {
            num(&y.cells[i]).is_some()
        };
        y_ok && xs.iter().zip(&numeric).all(|(c, &n)| {
            if n {
                num(&c.cells[i]).is_some()
            } else {
                c.cells[i] != Cell::Empty
            }
        })
    };
    let rows: Vec<usize> = (0..table.rows()).filter(|&i| complete(i)).collect();
    let missing = table.rows() - rows.len();
    let predictors: Vec<Predictor> = xs
        .iter()
        .zip(&numeric)
        .map(|(c, &n)| {
            if n {
                Predictor::Numeric {
                    name: c.name.clone(),
                    values: rows
                        .iter()
                        .map(|&i| num(&c.cells[i]).unwrap_or(f64::NAN))
                        .collect(),
                }
            } else {
                Predictor::Categorical {
                    name: c.name.clone(),
                    values: rows.iter().map(|&i| c.cells[i].text()).collect(),
                    reference: reference
                        .get(&c.name)
                        .and_then(Value::as_str)
                        .map(String::from),
                }
            }
        })
        .collect();
    if logistic {
        let yv: Vec<String> = rows.iter().map(|&i| y.cells[i].text()).collect();
        let mut fit = regress::logistic(&y.name, &yv, &predictors).map_err(|e| e.to_string())?;
        fit.missing = missing;
        serde_json::to_value(fit)
    } else {
        let yv: Vec<f64> = rows
            .iter()
            .map(|&i| num(&y.cells[i]).unwrap_or(f64::NAN))
            .collect();
        let mut fit = regress::linear(&y.name, &yv, &predictors).map_err(|e| e.to_string())?;
        fit.missing = missing;
        serde_json::to_value(fit)
    }
    .map_err(|e| e.to_string())
}

fn forecast_result(series: &eightball_data::Series, f: &eightball_forecast::Forecast) -> Value {
    // Chronos-2 covariate runs end the history at the last target value.
    let labels = eightball_data::future_labels(
        &series.labels[..f.history.len().min(series.labels.len())],
        series.frequency,
        f.forecast.len(),
    );
    let mut result = json!({
        "series": series.name,
        "frequency": series.frequency,
        "observations": f.history.len(),
        "seasonal_period": f.period,
        "best": { "method": f.best.label, "fit": f.best.fit, "validation": f.best.validation },
        "ranking": f.ranking.iter().map(|r| json!({ "method": r.label, "score": r.score, "rmse": r.validation.rmse, "mape": r.validation.mape, "wape": r.validation.wape, "smape": r.validation.smape })).collect::<Vec<_>>(),
        "forecast": labels.iter().enumerate().map(|(k, l)| {
            let mut row = json!({ "period": l, "forecast": f.forecast[k], "lower": f.lower[k], "upper": f.upper[k] });
            if let Some(v) = &f.volatility {
                row["volatility"] = json!(v[k]);
            }
            row
        }).collect::<Vec<_>>(),
        "interval": f.interval,
        "regression": f.regression,
        "events": f.events,
        "notes": f.notes,
        "demand": f.demand,
        "calibration": f.calibration,
        "learned_ensemble": f.ensemble,
        "quality": f.quality,
    });
    if let Some(r) = &f.regression_arima {
        result["regression_arima"] = json!(r);
    }
    if let Some(bt) = &f.backtest {
        result["backtest"] = json!({
            "horizon": bt.horizon, "backtest_length": bt.backtest_length, "stride": bt.stride,
            "folds": bt.folds.iter().map(|fold| json!({ "origin": fold.origin,
                "horizon": fold.horizon, "observed": fold.observed, "period": fold.period })).collect::<Vec<_>>(),
            "methods": bt.methods,
        });
    }
    result
}

/// Per-trial values of every output and assumption (for library callers; too large for agents).
pub fn trial_values(a: &Value) -> Result<Value, String> {
    let (m, base) = load_model(a)?;
    let decisions = a
        .get("decisions")
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x)))
                .collect()
        })
        .unwrap_or_default();
    let o = eightball_sim::RunOptions {
        trials: u(a, "trials"),
        seed: u(a, "seed"),
        decisions,
        base_dir: base,
        ..Default::default()
    };
    let r = eightball_sim::run(&m, &o).map_err(sim_err)?;
    let mut out = serde_json::Map::new();
    for x in &r.outputs {
        out.insert(x.name.clone(), json!(x.values));
    }
    for x in &r.assumptions {
        out.entry(x.name.clone()).or_insert(json!(x.values));
    }
    Ok(Value::Object(out))
}

#[cfg(test)]
mod fetch_data_tests {
    /// The request shapes the `fetch_data` description documents for the e20 weather, energy,
    /// URL and pageviews sources parse as connector requests.
    #[test]
    fn documented_weather_energy_url_and_pageviews_requests_deserialise() {
        for request in [
            r#"{"source":"nasa_power","lat":51.5,"lon":-0.1,"parameter":"T2M","start":"2024-01-01","end":"2024-12-31","temporal":"monthly"}"#,
            r#"{"source":"open_meteo","lat":51.5,"lon":-0.1,"variable":"temperature_2m_mean","start":"2024-01-01","end":"2024-01-31","kind":"forecast"}"#,
            r#"{"source":"eia","route":"electricity/retail-sales","frequency":"monthly","facets":{"stateid":"CO","sectorid":"RES"},"data_column":"price","start":"2020-01"}"#,
            r#"{"source":"gb_carbon","from":"2024-01-01","to":"2024-01-31"}"#,
            r#"{"source":"pageviews","article":"Monte Carlo method","from":"2024-01-01","to":"2024-01-31"}"#,
            r#"{"source":"url","url":"https://example.org/x.json","format":"json","json_path":"data.items[*]","time":"date","value":"v"}"#,
        ] {
            let parsed: Result<eightball_connectors::Request, _> = serde_json::from_str(request);
            assert!(parsed.is_ok(), "{request}: {parsed:?}");
        }
    }

    /// `list_data_sources` gives one row per catalog source with its key need and licence.
    #[test]
    fn list_data_sources_has_every_catalog_row() {
        let v = super::call("list_data_sources", &serde_json::json!({})).unwrap();
        let rows = v["sources"].as_array().unwrap();
        assert_eq!(rows.len(), eightball_connectors::catalog().len());
        let row = |n: &str| rows.iter().find(|r| r["name"] == n).unwrap();
        assert_eq!(row("eia")["key"], "required");
        assert_eq!(row("fred")["key"], "optional");
        assert_eq!(row("nasa_power")["key"], "none");
        assert!(
            row("open_meteo")["licence"]
                .as_str()
                .unwrap()
                .contains("non-commercial")
        );
        assert_eq!(row("holidays_govuk")["example"]["provider"], "govuk");
    }
}

#[cfg(test)]
mod forecast_data_resample_tests {
    use super::*;

    /// `resample` on daily values forecasts exactly like the monthly totals; panels refuse it.
    #[test]
    fn resampled_daily_values_forecast_like_monthly_totals() {
        let (mut labels, mut values, mut months, mut totals) = (vec![], vec![], vec![], vec![]);
        for m in 0..36 {
            let (y, mo) = (2021 + m / 12, m % 12 + 1);
            let mut total = 0.0;
            for d in 1..=28 {
                let v = f64::from(40 + m % 12 * 2 + d % 5);
                total += v;
                labels.push(format!("{y}-{mo:02}-{d:02}"));
                values.push(v);
            }
            months.push(format!("{y}-{mo:02}-01"));
            totals.push(total);
        }
        let run = |v: Value| call("forecast_data", &v).unwrap()["forecast"].clone();
        let methods = json!(["single_exponential_smoothing"]);
        let resampled = run(json!({ "values": values, "labels": labels, "horizon": 3,
            "methods": methods, "resample": { "to": "monthly", "how": "sum" } }));
        let monthly =
            run(json!({ "values": totals, "labels": months, "horizon": 3, "methods": methods }));
        assert_eq!(resampled, monthly);
        let up = call(
            "forecast_data",
            &json!({ "values": totals, "labels": months,
            "resample": { "to": "daily", "how": "sum" } }),
        )
        .unwrap_err();
        assert!(up.contains("upsampling"), "{up}");
        let panel = call(
            "forecast_data",
            &json!({ "file": "x.csv", "id": "store",
            "resample": { "to": "monthly", "how": "sum" } }),
        )
        .unwrap_err();
        assert!(panel.contains("resample"), "{panel}");
    }
}

#[cfg(test)]
mod prompt_tests {
    use super::*;

    /// Prompts may only direct agents to tools that exist, and every placeholder is filled.
    #[test]
    fn prompts_reference_only_existing_tools_and_fill_arguments() {
        let names: Vec<String> = tools()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        for p in PROMPTS {
            // Every "call `x`" and every backticked tool the steps name must exist.
            for chunk in p.text.split("call `").skip(1) {
                let tool = chunk.split('`').next().unwrap();
                assert!(
                    names.iter().any(|n| n == tool),
                    "prompt {} calls unknown tool {tool}",
                    p.name
                );
            }
            for tool in [
                "get_template",
                "validate_model",
                "optimize",
                "decision_table",
                "two_dimensional_simulation",
                "run_simulation",
                "sensitivity",
                "write_report",
            ] {
                if p.text.contains(&format!("`{tool}`")) {
                    assert!(names.iter().any(|n| n == tool), "{tool}");
                }
            }
            let args: serde_json::Map<String, Value> = p
                .arguments
                .iter()
                .map(|(n, _, _)| (n.to_string(), json!("ARG")))
                .collect();
            let got = get_prompt(&json!({ "name": p.name, "arguments": args })).unwrap();
            let text = got["messages"][0]["content"]["text"].as_str().unwrap();
            for (n, _, _) in p.arguments {
                assert!(
                    !text.contains(&format!("{{{n}}}")),
                    "unfilled {{{n}}} in {}",
                    p.name
                );
            }
        }
        assert!(get_prompt(&json!({ "name": "forecast_pipeline", "arguments": {} })).is_err());
        assert!(get_prompt(&json!({ "name": "nope" })).is_err());
    }
}

#[cfg(test)]
mod import_excel_tests {
    use super::call;
    use serde_json::{Value, json};
    use std::path::{Path, PathBuf};

    fn futura() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../specs/epics/e15-excel-model-import/spike/fixtures/futura-apartments.xlsx")
    }

    /// `outputs_sha256` of a seed-1 run, in output order.
    fn shas(model: &str) -> Vec<Value> {
        let r = call("run_simulation", &json!({ "model": model, "seed": 1 })).unwrap();
        r["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| r["receipt"]["outputs_sha256"][o["name"].as_str().unwrap()].clone())
            .collect()
    }

    fn uncertain() -> Value {
        json!([
            { "cell": "Model!C5", "name": "units_rented", "dist": { "type": "uniform_discrete", "min": 30, "max": 40 } },
            { "cell": "Model!C7", "name": "operating_costs", "dist": { "type": "normal", "mean": 15000, "sd": 1000 } }
        ])
    }

    #[test]
    fn futura_marked_with_the_template_cells_reproduces_the_template() {
        let r = call(
            "import_excel",
            &json!({ "path": futura(), "uncertain": uncertain() }),
        )
        .unwrap();
        assert_eq!(r["report"]["summary"]["converted"], 2);
        assert_eq!(r["report"]["names"]["Model!C7"], "operating_costs");
        assert!(r.get("model_path").is_none());
        let template = eightball_templates::get("futura-apartments").unwrap().text;
        assert_eq!(shas(r["model"].as_str().unwrap()), shas(template));
    }

    #[test]
    fn output_model_writes_the_model_and_report_and_keeps_existing_files() {
        let dir = std::env::temp_dir().join(format!("8ball-mcp-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let model = dir.join("futura.8ball.yaml");
        let args = json!({ "path": futura(), "outputs": ["Model!C9"], "output_model": model });
        let r = call("import_excel", &args).unwrap();
        let report = dir.join("futura.import.json");
        assert_eq!(r["model_path"], json!(model));
        assert_eq!(r["report_path"], json!(report));
        assert_eq!(
            std::fs::read_to_string(&model).unwrap(),
            r["model"].as_str().unwrap()
        );
        let written: Value =
            serde_json::from_str(&std::fs::read_to_string(&report).unwrap()).unwrap();
        assert_eq!(written, r["report"]);

        std::fs::write(&model, "kept").unwrap();
        let e = call("import_excel", &args).unwrap_err();
        assert!(e.contains("already exists; pass overwrite: true"), "{e}");
        assert_eq!(std::fs::read_to_string(&model).unwrap(), "kept");
        let mut again = args.clone();
        again["overwrite"] = json!(true);
        call("import_excel", &again).unwrap();
        assert_ne!(std::fs::read_to_string(&model).unwrap(), "kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bad_arguments_are_clear_errors() {
        let f = futura();
        let cases = [
            (json!({}), "`path` (a workbook) is required"),
            (
                json!({ "path": "missing.xlsx" }),
                "cannot read missing.xlsx",
            ),
            (
                json!({ "path": "model.csv" }),
                "unsupported file type 'csv'",
            ),
            (
                json!({ "path": f, "outputs": ["C9"] }),
                "invalid cell 'C9' (expected Sheet!A1)",
            ),
            (
                json!({ "path": f, "outputs": ["Nope!C9"] }),
                "no sheet named 'Nope'",
            ),
            (
                json!({ "path": f, "uncertain": [{ "cell": "Model!C7", "name": "c", "dist": { "type": "normal", "mean": 1 } }] }),
                "invalid list of uncertain cells",
            ),
            (
                json!({ "path": f, "uncertain": [{ "cell": "Model!C6", "name": "c", "dist": { "type": "normal", "mean": 1, "sd": 1 } }] }),
                "it is a formula cell",
            ),
        ];
        for (args, message) in cases {
            let e = call("import_excel", &args).unwrap_err();
            assert!(e.contains(message), "{args}: {e}");
        }
    }

    #[test]
    fn ref_as_missing_imports_ref_as_nan() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../eightball-excel/tests/fixtures/refused_raw.xlsx");
        let path = path.to_str().unwrap();
        let b5 = |r: &Value| {
            let c = r["report"]["cells"].as_array().unwrap().iter();
            let b5 = c.clone().find(|c| c["cell"] == "Model!B5").unwrap();
            (b5["status"].clone(), b5["reason"].clone())
        };
        let r = call("import_excel", &json!({ "path": path })).unwrap();
        assert_eq!(b5(&r).0, "refused");
        let r = call(
            "import_excel",
            &json!({ "path": path, "ref_as_missing": true }),
        )
        .unwrap();
        assert_eq!(
            b5(&r),
            (json!("approximated"), json!("#REF! treated as missing"))
        );
    }

    #[test]
    fn iterate_imports_circular_references() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../eightball-excel/tests/fixtures/cycles.xlsx");
        let path = path.to_str().unwrap();
        let circular = |r: &Value| {
            r["report"]["cells"].as_array().unwrap().iter().any(|c| {
                c["status"] == "refused" && c["reason"].as_str().unwrap_or("").contains("circular")
            })
        };
        let refused = call("import_excel", &json!({ "path": path })).unwrap();
        assert!(circular(&refused));
        let r = call("import_excel", &json!({ "path": path, "iterate": true })).unwrap();
        assert!(!circular(&r), "{}", r["report"]);
        assert!(r["model"].as_str().unwrap().contains("iteration"));
    }
}

#[cfg(test)]
mod prepare_tests {
    use super::*;

    fn dir() -> PathBuf {
        // One directory per call: tests run in parallel and would rewrite each other's files.
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("8ball-mcp-prepare-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("sales.csv"),
            "store,month,units\na,2024-01,3\nb,2024-01,\na,2024-02,5\nb,2024-02,7\n",
        )
        .unwrap();
        d
    }

    #[test]
    fn prepare_data_runs_steps_on_a_file_and_reports_rows_per_step() {
        let f = dir().join("sales.csv");
        let r = call(
            "prepare_data",
            &json!({ "file": f, "rows": 1, "steps": [
                { "drop_missing": {} },
                { "aggregate": { "by": ["store"], "columns": { "total": { "column": "units", "how": "sum" } } } }
            ] }),
        )
        .unwrap();
        assert_eq!(r["columns"], json!(["store", "total"]));
        assert_eq!(r["rows"], json!([["a", 8.0]]));
        assert_eq!(r["total_rows"], 2);
        assert_eq!(
            r["steps"][0],
            json!({ "step": 1, "kind": "drop_missing", "rows_in": 4, "rows_out": 3 })
        );
        assert_eq!(r["steps"][1]["rows_out"], 2);
    }

    #[test]
    fn prepare_data_uses_a_model_entry_and_steps_replace_its_prepare() {
        let d = dir();
        let model = "schema: 8ball/v0\nname: t\ndata:\n  sales:\n    source: sales.csv\n    prepare:\n      - filter: { column: store, equals: b }\n";
        let base = json!({ "model": model, "base_dir": d, "entry": "sales" });
        let r = call("prepare_data", &base).unwrap();
        assert_eq!(
            r["rows"],
            json!([["b", "2024-01", null], ["b", "2024-02", 7.0]])
        );
        let mut other = base.clone();
        other["steps"] = json!([{ "sort": { "by": ["units"], "descending": true } }]);
        let r = call("prepare_data", &other).unwrap();
        assert_eq!(r["rows"][0], json!(["b", "2024-02", 7.0]));
        assert_eq!(r["total_rows"], 4);
        other["steps"] = json!([{ "select": ["unit"] }]);
        let e = call("prepare_data", &other).unwrap_err();
        assert!(
            e.contains("data 'sales': prepare step 1 (select): no column 'unit'"),
            "{e}"
        );
        let e = call("prepare_data", &json!({ "model": model, "entry": "nope" })).unwrap_err();
        assert!(e.contains("unknown data entry 'nope'"), "{e}");
    }
}

#[cfg(test)]
mod scenario_tests {
    use super::*;

    fn template(id: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../templates/{id}.8ball.yaml"))
    }

    #[test]
    fn run_scenarios_equals_separate_scenario_runs() {
        let path = template("saas-dcf-scenarios");
        let args = json!({ "path": path, "seed": 5, "trials": 1000 });
        let sc = call("run_scenarios", &args).unwrap();
        assert_eq!(sc["seed"], 5);
        let names: Vec<&str> = sc["scenarios"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["base", "bear", "bull", "higher_discount_rate"]);
        assert_eq!(sc["comparison"]["runs"][1]["label"], "bear");
        let mean = |r: &Value| {
            r["outputs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|o| o["name"] == "enterprise_value")
                .unwrap()["summary"]["mean"]
                .clone()
        };
        let compared = sc["comparison"]["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["output"] == "enterprise_value")
            .unwrap()["stats"][0]["values"]
            .clone();
        for (i, name) in names.iter().enumerate() {
            let mut a = args.clone();
            if i > 0 {
                a["scenario"] = json!(name);
            }
            let r = call("run_simulation", &a).unwrap();
            assert_eq!(compared[i], mean(&r), "{name}");
            assert_eq!(
                r["receipt"].get("scenario").map(|s| s == name),
                (i > 0).then_some(true)
            );
        }
        let err = call(
            "run_simulation",
            &json!({ "path": path, "scenario": "nope" }),
        )
        .unwrap_err();
        assert!(err.contains("E026") && err.contains("bear"), "{err}");
        assert!(
            call("run_scenarios", &json!({ "path": template("saas-dcf") }))
                .unwrap_err()
                .contains("no `scenarios`")
        );

        let dir = std::env::temp_dir().join(format!("8ball-mcp-scenarios-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (pdf, xlsx) = (dir.join("s.pdf"), dir.join("s.xlsx"));
        let w = call("write_report", &json!({ "path": path, "scenarios": true, "pdf": pdf, "xlsx": xlsx, "trials": 500, "seed": 1 })).unwrap();
        assert_eq!(w["files"].as_array().unwrap().len(), 2);
        assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF-"));
        assert!(
            call(
                "write_report",
                &json!({ "path": path, "scenarios": true, "output": dir.join("s.html") })
            )
            .is_err()
        );
        let w = call(
            "write_report",
            &json!({ "path": path, "scenario": "bear", "pdf": pdf, "trials": 500 }),
        )
        .unwrap();
        assert!(w["bytes"].as_u64().unwrap() > 1000);
    }

    #[test]
    fn diff_models_takes_paths_or_text() {
        let old = template("saas-dcf");
        let new_text = std::fs::read_to_string(template("saas-dcf-scenarios")).unwrap();
        let d = call(
            "diff_models",
            &json!({ "old_path": old, "new_model": new_text }),
        )
        .unwrap();
        assert_eq!(
            d["counts"],
            json!({ "added": 3, "removed": 0, "changed": 3 })
        );
        let summaries: Vec<&str> = d["changes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["summary"].as_str().unwrap())
            .collect();
        assert!(
            summaries.contains(&"New scenario bear (2 overrides)"),
            "{summaries:?}"
        );
        assert_eq!(
            call("diff_models", &json!({ "old_path": old })).unwrap_err(),
            "give `new_path` or `new_model`"
        );
    }
}
