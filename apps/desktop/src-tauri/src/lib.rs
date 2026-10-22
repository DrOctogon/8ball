//! Tauri shell. Commands are thin wrappers over the engine crates; all logic lives there.
//! `core` holds the command bodies as plain functions so the dev HTTP bridge
//! (`src/bin/dev_bridge.rs`, browser-based UI testing) runs exactly the same code.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use eightball_model::{
    Bounds, Diagnostic, Distribution, Model, Sampling, Severity, content_hash,
    io::{self, Format, ParseError},
    validate,
};
use eightball_sim::{Histogram, RunOptions, SimError, SimResult, histogram, sobol::SobolResult};
use eightball_stats::{Dist, Summary};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

const BINS: usize = 50;

#[derive(Default)]
struct AppState {
    last: Mutex<Option<Arc<SimResult>>>,
    cancel: Arc<AtomicBool>,
}

#[derive(Serialize)]
pub struct ValidationResult {
    ok: bool,
    content_hash: Option<String>,
    parse_error: Option<ParseError>,
    diagnostics: Vec<Diagnostic>,
    model: Option<Model>,
}

/// Errors returned to the UI.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UiError {
    Invalid { diagnostics: Vec<Diagnostic> },
    Error { message: String },
}

impl From<SimError> for UiError {
    fn from(e: SimError) -> Self {
        match e {
            SimError::Invalid(diagnostics) => UiError::Invalid { diagnostics },
            SimError::Unsupported(message) => UiError::Error { message },
        }
    }
}

fn err(message: impl ToString) -> UiError {
    UiError::Error {
        message: message.to_string(),
    }
}

pub fn parse(text: &str) -> Result<Model, UiError> {
    io::from_yaml_str(text).map_err(|e| err(e.message))
}

/// Parse and validate model text (`format`: "yaml" | "json").
pub fn validate_model(text: &str, format: &str) -> ValidationResult {
    let fmt = if format.eq_ignore_ascii_case("json") {
        Format::Json
    } else {
        Format::Yaml
    };
    match io::from_str(text, fmt) {
        Err(e) => ValidationResult {
            ok: false,
            content_hash: None,
            parse_error: Some(e),
            diagnostics: vec![],
            model: None,
        },
        Ok(model) => {
            let mut diagnostics = validate(&model);
            // Formula checks (unknown names, cycles, unsupported functions) need well-formed,
            // unique names; otherwise report them alongside the schema problems.
            let names_ok = diagnostics
                .iter()
                .all(|d| !matches!(d.code, "E002" | "E003"));
            if names_ok {
                if let Err(more) = eightball_formula::Program::compile(&model) {
                    diagnostics.extend(more);
                }
            }
            let ok = diagnostics.iter().all(|d| d.severity != Severity::Error);
            ValidationResult {
                ok,
                content_hash: Some(content_hash(&model)),
                parse_error: None,
                diagnostics,
                model: Some(model),
            }
        }
    }
}

/// Serialize an edited model (from the sheet view) back to canonical YAML.
pub fn model_to_yaml(model: serde_json::Value) -> Result<String, UiError> {
    let m: Model = serde_json::from_value(model).map_err(err)?;
    Ok(io::to_yaml_string(&m))
}

#[derive(Serialize)]
pub struct Template {
    id: &'static str,
    name: &'static str,
    text: &'static str,
}

pub fn templates() -> Vec<Template> {
    macro_rules! t {
        ($id:literal, $name:literal) => {
            Template {
                id: $id,
                name: $name,
                text: include_str!(concat!("../../../../templates/", $id, ".8ball.yaml")),
            }
        };
    }
    vec![
        t!("futura-apartments", "Futura Apartments (CB tutorial 1)"),
        t!("vision-research", "Vision Research (CB tutorial 2)"),
        t!(
            "loan-process-quality",
            "Loan Process Quality (CB tutorial 3)"
        ),
        t!("saas-dcf", "SaaS DCF (multi-period)"),
    ]
}

#[tauri::command]
fn read_text(path: String) -> Result<String, UiError> {
    std::fs::read_to_string(&path).map_err(|e| err(format!("cannot read {path}: {e}")))
}

#[tauri::command]
fn write_text(path: String, text: String) -> Result<(), UiError> {
    std::fs::write(&path, text).map_err(|e| err(format!("cannot write {path}: {e}")))
}

#[derive(Serialize, Clone)]
pub struct OutputHistogram {
    output: String,
    histogram: Histogram,
}

#[derive(Serialize, Clone)]
pub struct ProgressEvent {
    trials_done: u64,
    trials_total: u64,
    histograms: Vec<OutputHistogram>,
}

#[derive(Serialize)]
pub struct RunResponse {
    pub result: Arc<SimResult>,
    histograms: Vec<OutputHistogram>,
}

pub fn histograms(names: &[String], values: &[Vec<f64>]) -> Vec<OutputHistogram> {
    names
        .iter()
        .zip(values)
        .map(|(n, v)| OutputHistogram {
            output: n.clone(),
            histogram: histogram(v, BINS, None),
        })
        .collect()
}

/// Run a simulation from model text: the body of `run_simulation`, shared with the dev bridge.
pub fn run_model(
    text: &str,
    trials: Option<u64>,
    seed: Option<u64>,
    sampling: Option<Sampling>,
    cancel: &AtomicBool,
    on_progress: Option<&(dyn Fn(ProgressEvent) + Sync)>,
) -> Result<RunResponse, UiError> {
    let model = parse(text)?;
    let names: Vec<String> = model.outputs.keys().cloned().collect();
    let last_emit = Mutex::new(Instant::now() - std::time::Duration::from_secs(1));
    let progress = |p: eightball_sim::Progress, outputs: &[Vec<f64>]| {
        let Some(cb) = on_progress else { return };
        let mut last = last_emit.lock().expect("lock");
        // At most ~15 updates per second: histograms of the trials so far.
        if last.elapsed().as_millis() >= 66 || p.trials_done == p.trials_total {
            *last = Instant::now();
            cb(ProgressEvent {
                trials_done: p.trials_done,
                trials_total: p.trials_total,
                histograms: histograms(&names, outputs),
            });
        }
    };
    let opts = RunOptions {
        trials,
        seed,
        sampling,
        cancel: Some(cancel),
        progress: Some(&progress),
        ..Default::default()
    };
    let result = eightball_sim::run(&model, &opts)?;
    let names: Vec<String> = result.outputs.iter().map(|o| o.name.clone()).collect();
    let values: Vec<Vec<f64>> = result.outputs.iter().map(|o| o.values.clone()).collect();
    Ok(RunResponse {
        result: Arc::new(result),
        histograms: histograms(&names, &values),
    })
}

/// P(min ≤ x ≤ max) over finite values (either side open when `None`).
pub fn certainty_of(values: &[f64], min: Option<f64>, max: Option<f64>) -> f64 {
    let finite = values.iter().filter(|x| x.is_finite());
    let n = finite.clone().count() as f64;
    finite
        .filter(|&&x| min.is_none_or(|m| x >= m) && max.is_none_or(|m| x <= m))
        .count() as f64
        / n
}

/// Sobol indices from model text.
pub fn sobol_for(text: &str, samples: u64) -> Result<SobolResult, UiError> {
    let model = parse(text)?;
    eightball_sim::sobol::sobol(&model, &RunOptions::default(), samples).map_err(Into::into)
}

#[tauri::command]
async fn run_simulation(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
    trials: Option<u64>,
    seed: Option<u64>,
    sampling: Option<Sampling>,
) -> Result<RunResponse, UiError> {
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::Relaxed);
    let response = tauri::async_runtime::spawn_blocking(move || {
        let emit = |e: ProgressEvent| {
            let _ = app.emit("sim-progress", e);
        };
        run_model(&text, trials, seed, sampling, &cancel, Some(&emit))
    })
    .await
    .map_err(err)??;
    *state.last.lock().expect("lock") = Some(response.result.clone());
    Ok(response)
}

#[tauri::command]
fn cancel_simulation(state: State<'_, AppState>) {
    state.cancel.store(true, Ordering::Relaxed);
}

fn with_output<T>(
    state: &State<'_, AppState>,
    output: &str,
    f: impl FnOnce(&[f64]) -> T,
) -> Result<T, UiError> {
    let guard = state.last.lock().expect("lock");
    let r = guard
        .as_ref()
        .ok_or_else(|| err("no simulation results yet"))?;
    let o = r
        .output(output)
        .ok_or_else(|| err(format!("unknown output '{output}'")))?;
    Ok(f(&o.values))
}

/// Certainty P(min ≤ x ≤ max) for the last run (either side open when null).
#[tauri::command]
fn certainty(
    state: State<'_, AppState>,
    output: String,
    min: Option<f64>,
    max: Option<f64>,
) -> Result<f64, UiError> {
    with_output(&state, &output, |v| certainty_of(v, min, max))
}

#[tauri::command]
fn output_histogram(
    state: State<'_, AppState>,
    output: String,
    bins: usize,
    min: Option<f64>,
    max: Option<f64>,
) -> Result<Histogram, UiError> {
    with_output(&state, &output, |v| histogram(v, bins, min.zip(max)))
}

#[derive(Serialize)]
pub struct DistPreview {
    discrete: bool,
    /// `[x, density or probability]`
    points: Vec<(f64, f64)>,
    mean: f64,
    sd: f64,
    p5: f64,
    p50: f64,
    p95: f64,
}

/// Density curve and key statistics for the distribution gallery.
pub fn dist_preview(
    dist: serde_json::Value,
    truncate: Option<Bounds>,
) -> Result<DistPreview, UiError> {
    let d: Distribution = serde_json::from_value(dist).map_err(err)?;
    let dist = Dist::from_model(&d, truncate.as_ref()).map_err(err)?;
    let (lo, hi) = (dist.ppf(0.001), dist.ppf(0.999));
    let points = if dist.is_discrete() {
        let (a, b) = (lo.floor() as i64, hi.ceil() as i64);
        let step = ((b - a) / 200).max(1);
        (a..=b)
            .step_by(step as usize)
            .map(|k| (k as f64, dist.density(k as f64).unwrap_or(0.0)))
            .collect()
    } else {
        // Custom distributions have no density; approximate it from the quantile function.
        (0..=200)
            .map(|i| {
                let x = lo + (hi - lo) * f64::from(i) / 200.0;
                let y = dist.density(x).unwrap_or_else(|| {
                    let h = (hi - lo) / 400.0;
                    (dist.cdf(x + h) - dist.cdf(x - h)) / (2.0 * h)
                });
                (x, y)
            })
            .collect()
    };
    let (mean, var) = dist.moments();
    Ok(DistPreview {
        discrete: dist.is_discrete(),
        points,
        mean,
        sd: var.sqrt(),
        p5: dist.ppf(0.05),
        p50: dist.ppf(0.5),
        p95: dist.ppf(0.95),
    })
}

#[tauri::command]
async fn sensitivity(text: String, samples: u64) -> Result<SobolResult, UiError> {
    tauri::async_runtime::spawn_blocking(move || sobol_for(&text, samples))
        .await
        .map_err(err)?
}

/// Summary statistics of a column of numbers (data panel, fitting).
pub fn summarize(values: Vec<f64>) -> Option<Summary> {
    let mut v = values;
    eightball_stats::sort_finite(&mut v);
    Summary::from_sorted(&v)
}

pub fn model_schema() -> serde_json::Value {
    eightball_model::json_schema()
}

/// Tauri entry points for the plain functions above (kept in a module: the command macro
/// cannot wrap `pub` functions at the crate root).
mod commands {
    use super::*;

    #[tauri::command]
    pub fn validate_model(text: &str, format: &str) -> ValidationResult {
        super::validate_model(text, format)
    }
    #[tauri::command]
    pub fn model_to_yaml(model: serde_json::Value) -> Result<String, UiError> {
        super::model_to_yaml(model)
    }
    #[tauri::command]
    pub fn templates() -> Vec<Template> {
        super::templates()
    }
    #[tauri::command]
    pub fn dist_preview(
        dist: serde_json::Value,
        truncate: Option<Bounds>,
    ) -> Result<DistPreview, UiError> {
        super::dist_preview(dist, truncate)
    }
    #[tauri::command]
    pub fn summarize(values: Vec<f64>) -> Option<Summary> {
        super::summarize(values)
    }
    #[tauri::command]
    pub fn model_schema() -> serde_json::Value {
        super::model_schema()
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::validate_model,
            commands::model_to_yaml,
            commands::templates,
            read_text,
            write_text,
            run_simulation,
            cancel_simulation,
            certainty,
            output_histogram,
            commands::dist_preview,
            sensitivity,
            commands::summarize,
            commands::model_schema
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
