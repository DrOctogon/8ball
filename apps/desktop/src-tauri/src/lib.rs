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
use serde::{Deserialize, Serialize};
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
            // Graph lints need a compiled model; distribution and correlation lints do not, so
            // their warnings show next to the errors.
            match names_ok.then(|| eightball_formula::Program::compile(&model)) {
                Some(Ok(_)) => diagnostics.extend(eightball_sim::lint::lint(&model)),
                Some(Err(more)) => {
                    diagnostics.extend(more);
                    diagnostics.extend(eightball_sim::lint::model_lints(&model));
                }
                None => diagnostics.extend(eightball_sim::lint::model_lints(&model)),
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
    eightball_templates::TEMPLATES
        .iter()
        .map(|t| Template {
            id: t.id,
            name: t.name,
            text: t.text,
        })
        .collect()
}

/// Read a model file, decrypting `.age` files in memory.
pub fn read_text(path: &str) -> Result<String, UiError> {
    eightball_crypt::read_to_string(std::path::Path::new(path))
        .map_err(|e| err(format!("cannot read {path}: {e}")))
}

/// Write a model file, encrypting it again when the path ends in `.age`.
pub fn write_text(path: &str, text: &str) -> Result<(), UiError> {
    eightball_crypt::write(std::path::Path::new(path), text)
        .map_err(|e| err(format!("cannot write {path}: {e}")))
}

/// The running LAN share (at most one; read-only, e13).
static SHARE: Mutex<Option<eightball_share::Share>> = Mutex::new(None);

#[derive(Serialize)]
pub struct ShareInfo {
    path: String,
    url: String,
    code: String,
    locked: bool,
}

fn share_info(s: &eightball_share::Share) -> ShareInfo {
    ShareInfo {
        path: s.path().display().to_string(),
        url: s.url.clone(),
        code: s.code.clone(),
        locked: s.locked(),
    }
}

/// Share the saved file at `path` read-only on the LAN, replacing any running share.
/// `bind` defaults to this machine's private LAN address.
pub fn share_start(path: &str, bind: Option<std::net::IpAddr>) -> Result<ShareInfo, UiError> {
    let mut slot = SHARE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *slot = None;
    let path = std::path::Path::new(path);
    let share = eightball_share::Share::start(path, bind, eightball_share::DEFAULT_PORT)
        .or_else(|_| eightball_share::Share::start(path, bind, 0))
        .map_err(err)?;
    let info = share_info(&share);
    *slot = Some(share);
    Ok(info)
}

pub fn share_status() -> Option<ShareInfo> {
    SHARE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .map(share_info)
}

pub fn share_stop() {
    *SHARE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

/// The current text of a model shared by another 8ball (`code`: its pairing code).
pub fn share_fetch(url: &str, code: &str) -> Result<eightball_share::Snapshot, UiError> {
    eightball_share::fetch(url, code, None)
        .map_err(err)?
        .ok_or_else(|| err("no model received"))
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

fn template_dir() -> Option<std::path::PathBuf> {
    eightball_templates::data_dir()
}

/// Folder that relative data paths resolve against: the saved model's directory, or the
/// bundled template data for an unsaved model.
fn base_of(path: Option<&str>) -> Option<std::path::PathBuf> {
    match path {
        Some(p) => std::path::Path::new(p)
            .parent()
            .map(std::path::Path::to_path_buf),
        None => template_dir(),
    }
}

/// Run a simulation from model text: the body of `run_simulation`, shared with the dev bridge.
pub fn run_model(
    text: &str,
    path: Option<&str>,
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
        base_dir: base_of(path),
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
pub fn sobol_for(text: &str, samples: u64, path: Option<&str>) -> Result<SobolResult, UiError> {
    let model = parse(text)?;
    eightball_sim::sobol::sobol(
        &model,
        &RunOptions {
            base_dir: base_of(path),
            ..Default::default()
        },
        samples,
    )
    .map_err(Into::into)
}

#[tauri::command]
async fn run_simulation(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
    trials: Option<u64>,
    seed: Option<u64>,
    sampling: Option<Sampling>,
    path: Option<String>,
) -> Result<RunResponse, UiError> {
    let cancel = state.cancel.clone();
    let record_text = text.clone();
    let path_for_run = path.clone();
    cancel.store(false, Ordering::Relaxed);
    let response = tauri::async_runtime::spawn_blocking(move || {
        let emit = |e: ProgressEvent| {
            let _ = app.emit("sim-progress", e);
        };
        run_model(
            &text,
            path_for_run.as_deref(),
            trials,
            seed,
            sampling,
            &cancel,
            Some(&emit),
        )
    })
    .await
    .map_err(err)??;
    *state.last.lock().expect("lock") = Some(response.result.clone());
    // Saved models keep a history of every run (model text + result summary).
    if let Some(p) = path {
        let _ = eightball_store::History::for_model(std::path::Path::new(&p)).record_run(
            &record_text,
            &response.result,
            "run",
        );
    }
    Ok(response)
}

#[derive(Serialize, Clone)]
struct OptProgress {
    done: usize,
    budget: usize,
    candidate: eightball_opt::Candidate,
}

#[tauri::command]
async fn optimize(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
    path: Option<String>,
    max_candidates: Option<u64>,
    trials: Option<u64>,
) -> Result<OptimizeView, UiError> {
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::Relaxed);
    tauri::async_runtime::spawn_blocking(move || {
        let emit = |c: &eightball_opt::Candidate, done: usize, budget: usize| {
            let _ = app.emit(
                "opt-progress",
                OptProgress {
                    done,
                    budget,
                    candidate: c.clone(),
                },
            );
        };
        optimize_model(
            &text,
            path.as_deref(),
            max_candidates,
            trials,
            &cancel,
            Some(&emit),
        )
    })
    .await
    .map_err(err)?
}

#[tauri::command]
async fn frontier(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
    path: Option<String>,
    points: usize,
    max_candidates: Option<u64>,
    trials: Option<u64>,
) -> Result<eightball_opt::Frontier, UiError> {
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::Relaxed);
    tauri::async_runtime::spawn_blocking(move || {
        let emit = |p: eightball_opt::FrontierProgress| {
            let _ = app.emit("frontier-progress", p);
        };
        frontier_model(
            &text,
            path.as_deref(),
            points,
            max_candidates,
            trials,
            &cancel,
            Some(&emit),
        )
    })
    .await
    .map_err(err)?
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
async fn sensitivity(
    text: String,
    samples: u64,
    path: Option<String>,
) -> Result<SobolResult, UiError> {
    tauri::async_runtime::spawn_blocking(move || sobol_for(&text, samples, path.as_deref()))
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

/// Per-trial values of an output or assumption from a result.
fn series<'a>(r: &'a SimResult, name: &str) -> Option<&'a [f64]> {
    r.output(name).map(|o| o.values.as_slice()).or_else(|| {
        r.assumptions
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.values.as_slice())
    })
}

#[derive(Serialize)]
pub struct Overlay {
    edges: Vec<f64>,
    series: Vec<(String, Vec<f64>)>,
}

/// Histograms of several series on one shared range (frequencies, each summing to 1).
pub fn overlay_of(r: &SimResult, names: &[String], bins: usize) -> Result<Overlay, UiError> {
    let data: Vec<(&String, &[f64])> = names
        .iter()
        .map(|n| {
            series(r, n)
                .map(|v| (n, v))
                .ok_or_else(|| err(format!("unknown series '{n}'")))
        })
        .collect::<Result<_, _>>()?;
    let mut all: Vec<f64> = data
        .iter()
        .flat_map(|(_, v)| v.iter().copied())
        .filter(|x| x.is_finite())
        .collect();
    eightball_stats::sort_finite(&mut all);
    if all.is_empty() {
        return Ok(Overlay {
            edges: vec![],
            series: vec![],
        });
    }
    let range = (
        eightball_stats::percentile(&all, 0.005),
        eightball_stats::percentile(&all, 0.995),
    );
    let mut edges = vec![];
    let series = data
        .iter()
        .map(|(n, v)| {
            let h = histogram(v, bins, Some(range));
            edges = h.edges.clone();
            let total = h.total.max(1) as f64;
            (
                (*n).clone(),
                h.counts.iter().map(|&c| c as f64 / total).collect(),
            )
        })
        .collect();
    Ok(Overlay { edges, series })
}

#[derive(Serialize)]
pub struct Scatter {
    points: Vec<(f64, f64)>,
    pearson: f64,
    spearman: f64,
    n: usize,
}

/// Up to `max` (x, y) trial pairs (evenly strided, deterministic) plus correlations over all trials.
pub fn scatter_of(r: &SimResult, x: &str, y: &str, max: usize) -> Result<Scatter, UiError> {
    let xs = series(r, x).ok_or_else(|| err(format!("unknown series '{x}'")))?;
    let ys = series(r, y).ok_or_else(|| err(format!("unknown series '{y}'")))?;
    let pairs: Vec<(f64, f64)> = xs
        .iter()
        .zip(ys)
        .map(|(&a, &b)| (a, b))
        .filter(|(a, b)| a.is_finite() && b.is_finite())
        .collect();
    let stride = (pairs.len() / max.max(1)).max(1);
    let (ax, ay): (Vec<f64>, Vec<f64>) = pairs.iter().copied().unzip();
    Ok(Scatter {
        points: pairs.iter().step_by(stride).copied().collect(),
        pearson: eightball_sim::analysis::pearson(&ax, &ay),
        spearman: eightball_sim::analysis::spearman(&ax, &ay),
        n: pairs.len(),
    })
}

/// One-at-a-time sweep (tornado / spider).
pub fn tornado_for(
    text: &str,
    percentiles: &[f64],
    path: Option<&str>,
) -> Result<eightball_sim::tornado::TornadoResult, UiError> {
    let model = parse(text)?;
    let opts = RunOptions {
        base_dir: base_of(path),
        ..Default::default()
    };
    eightball_sim::tornado::tornado(&model, &opts, percentiles).map_err(Into::into)
}

/// The validation the Time series view ranks with. Automatic holds back the last quarter (at most 12
/// periods) from 24 observations; below that it ranks in-sample, whatever the manual setting was.
fn choose_validation(
    auto: bool,
    manual: eightball_forecast::Validation,
    n: usize,
) -> (eightball_forecast::Validation, Option<String>) {
    match (auto, n) {
        (false, _) => (manual, None),
        (true, n) if n >= 24 => (
            eightball_forecast::Validation::Holdout((n / 4).clamp(1, 12)),
            None,
        ),
        (true, n) => (
            eightball_forecast::Validation::InSample,
            Some(format!(
                "Only {n} observations, fewer than the 24 needed to hold a quarter back, so methods are ranked on the data they were fitted to (in-sample)."
            )),
        ),
    }
}

/// A time-series analysis request from the desktop's Time series view.
#[derive(Debug, Deserialize)]
pub struct SeriesRequest {
    /// Data file; relative paths resolve against the model's folder.
    pub file: String,
    pub model_path: Option<String>,
    pub sheet: Option<String>,
    pub time: Option<String>,
    pub value: Option<String>,
    #[serde(default = "default_horizon")]
    pub horizon: usize,
    pub methods: Option<Vec<eightball_forecast::Method>>,
    #[serde(default)]
    pub measure: eightball_forecast::ErrorMeasure,
    #[serde(default)]
    pub validation: eightball_forecast::Validation,
    /// Hold back the last quarter of the series (at most 12 periods) when it has at least 24
    /// observations, else rank in-sample; the answer says which (`validation_note`).
    #[serde(default)]
    pub auto_validation: bool,
    /// A fixed ARIMA order (a model forecast's `arima:`); `m` 0 takes the series' season.
    pub arima: Option<eightball_forecast::arima::Order>,
    pub period: Option<usize>,
    /// Clip outliers beyond this many robust standard deviations.
    pub screen: Option<f64>,
    pub interval: Option<f64>,
    /// Regressor columns (same file) for multiple linear regression.
    #[serde(default)]
    pub regressors: Vec<RegressorRequest>,
    #[serde(default)]
    pub regression: eightball_forecast::regression::Settings,
    #[serde(default)]
    pub events: Vec<eightball_model::EventSpec>,
    /// Model data entries whose dated rows are event occurrences (`events_from`).
    #[serde(default)]
    pub events_from: Vec<EventsFromRequest>,
    /// Foundation model behind `chronos_bolt` (default Chronos-Bolt Tiny).
    #[serde(default)]
    pub chronos_model: eightball_forecast::ChronosModel,
    /// The data entry's `prepare:` steps, applied to `file` as runs do.
    #[serde(default)]
    pub prepare: Vec<eightball_model::PrepareStep>,
}

/// A data entry of event dates; relative files resolve against the model's folder.
#[derive(Debug, Deserialize)]
pub struct EventsFromRequest {
    pub name: String,
    pub file: String,
    pub sheet: Option<String>,
    pub time: Option<String>,
    pub value: Option<String>,
    #[serde(default)]
    pub prepare: Vec<eightball_model::PrepareStep>,
}

#[derive(Debug, Deserialize)]
pub struct RegressorRequest {
    pub column: String,
    #[serde(default)]
    pub lag: usize,
}

fn default_horizon() -> usize {
    12
}

#[derive(Debug, Serialize)]
pub struct ColumnInfo {
    pub name: String,
    pub numeric: bool,
    pub dates: bool,
    /// Empty cells.
    pub missing: usize,
    pub distinct: usize,
    /// Numeric columns: min / mean / max / standard deviation; date columns: first / last label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<[f64; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<[String; 2]>,
}

#[derive(Debug, Serialize)]
pub struct SeriesAnalysis {
    /// Absolute path that was read.
    pub file: String,
    pub rows: usize,
    /// First rows of the table (as text), for the data preview.
    pub preview: Vec<Vec<String>>,
    pub columns: Vec<ColumnInfo>,
    pub value: String,
    pub time: Option<String>,
    pub frequency: eightball_data::Frequency,
    pub labels: Vec<String>,
    /// Raw values (`null` = missing) before cleaning.
    pub raw: Vec<Option<f64>>,
    pub future: Vec<String>,
    pub forecast: eightball_forecast::Forecast,
    /// The validation the methods were ranked with (differs from the request under `auto_validation`).
    pub validation: eightball_forecast::Validation,
    /// Why automatic validation fell back to in-sample.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub validation_note: Option<String>,
    /// Event occurrences over history + horizon: `(first period, periods, event name)`.
    pub event_marks: Vec<(usize, usize, String)>,
}

/// Load a series from a data file and run Predictor-style forecasting on it.
pub fn analyze_series(req: &SeriesRequest) -> Result<SeriesAnalysis, UiError> {
    let resolve = |f: &str| {
        let file = std::path::PathBuf::from(f);
        match base_of(req.model_path.as_deref()) {
            Some(base) if file.is_relative() => base.join(file),
            _ => file,
        }
    };
    let file = resolve(&req.file);
    let table = eightball_data::load(&file, req.sheet.as_deref()).map_err(err)?;
    let (table, _) = eightball_data::prepare(table, &req.prepare).map_err(err)?;
    let columns = table
        .columns
        .iter()
        .map(|c| {
            let filled: Vec<_> = c
                .cells
                .iter()
                .filter(|x| **x != eightball_data::Cell::Empty)
                .collect();
            let numeric = c.numeric_share() > 0.9;
            let dates = !filled.is_empty()
                && filled
                    .iter()
                    .all(|x| eightball_data::parse_date(&x.text()).is_some());
            let distinct = filled
                .iter()
                .map(|x| x.text())
                .collect::<std::collections::HashSet<_>>()
                .len();
            let nums: Vec<f64> = c.numbers().into_iter().flatten().collect();
            let stats = (numeric && !dates && !nums.is_empty()).then(|| {
                let n = nums.len() as f64;
                let mean = nums.iter().sum::<f64>() / n;
                let sd = (nums.iter().map(|v| (v - mean).powi(2)).sum::<f64>()
                    / (n - 1.0).max(1.0))
                .sqrt();
                [
                    nums.iter().copied().fold(f64::INFINITY, f64::min),
                    mean,
                    nums.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                    sd,
                ]
            });
            let range = (dates || !numeric)
                .then(|| {
                    filled
                        .first()
                        .zip(filled.last())
                        .map(|(a, b)| [a.text(), b.text()])
                })
                .flatten();
            ColumnInfo {
                name: c.name.clone(),
                numeric,
                dates,
                missing: c.cells.len() - filled.len(),
                distinct,
                stats,
                range,
            }
        })
        .collect();
    let series =
        eightball_data::series(&table, req.time.as_deref(), req.value.as_deref()).map_err(err)?;
    let horizon = req.horizon.clamp(1, 1000);
    let mut events =
        eightball_sim::forecasting::resolve_events(&req.events, &series).map_err(err)?;
    for e in &req.events_from {
        let t = eightball_data::load(&resolve(&e.file), e.sheet.as_deref())
            .and_then(|t| eightball_data::prepare(t, &e.prepare))
            .map_err(|x| err(format!("data '{}': {x}", e.name)))?
            .0;
        let dates =
            eightball_sim::forecasting::event_dates(&t, e.time.as_deref(), e.value.as_deref())
                .map_err(|x| err(format!("data '{}': {x}", e.name)))?;
        events.extend(
            eightball_sim::forecasting::date_event(&e.name, &dates, &series, horizon)
                .map_err(err)?,
        );
    }
    // Observations up to the last value: Chronos-2 covariate rows after it are not history.
    let n_obs = series
        .values
        .iter()
        .rposition(Option::is_some)
        .map_or(0, |i| i + 1);
    let (validation, validation_note) =
        choose_validation(req.auto_validation, req.validation, n_obs);
    let opts = eightball_forecast::Options {
        horizon,
        methods: req.methods.clone(),
        measure: req.measure,
        validation,
        arima: req.arima.map(|mut o| {
            if o.m == 0 && (o.sp + o.sd + o.sq > 0) {
                o.m = series.frequency.season().unwrap_or(0);
            }
            o
        }),
        period: req.period,
        period_hint: series.frequency.season(),
        screen_outliers: req
            .screen
            .map(|k| (eightball_forecast::OutlierRule::MedianMad, k)),
        interval: req.interval.unwrap_or(0.95),
        regressors: req
            .regressors
            .iter()
            .map(|r| {
                table
                    .column(&r.column)
                    .map(|c| eightball_forecast::RegressorInput {
                        name: r.column.clone(),
                        values: c.numbers(),
                        lag: r.lag,
                    })
            })
            .collect::<Result<_, _>>()
            .map_err(err)?,
        regression: req.regression,
        events,
        chronos_model: req.chronos_model,
        ..Default::default()
    };
    let forecast = eightball_forecast::forecast(&series.values, &opts).map_err(err)?;
    // Chronos-2 covariate runs end the history at the last target value.
    let mut series = series;
    series.labels.truncate(forecast.history.len());
    series.values.truncate(forecast.history.len());
    let future = eightball_data::future_labels(&series.labels, series.frequency, opts.horizon);
    let mut event_marks: Vec<(usize, usize, String)> = Vec::new();
    if let Ok(lay) =
        eightball_forecast::events::layout(&opts.events, series.values.len() + opts.horizon)
    {
        for (t, slot) in lay.iter().enumerate() {
            if let Some((e, k)) = slot {
                if *k == 0 || event_marks.is_empty() {
                    event_marks.push((t, 1, opts.events[*e].name.clone()));
                } else if let Some(last) = event_marks.last_mut() {
                    last.1 += 1;
                }
            }
        }
    }
    let preview = (0..table.rows().min(8))
        .map(|r| {
            table
                .columns
                .iter()
                .map(|c| {
                    c.cells
                        .get(r)
                        .map(eightball_data::Cell::text)
                        .unwrap_or_default()
                })
                .collect()
        })
        .collect();
    Ok(SeriesAnalysis {
        file: file.display().to_string(),
        rows: table.rows(),
        preview,
        columns,
        value: series.name,
        time: series.time,
        frequency: series.frequency,
        labels: series.labels,
        raw: series.values,
        future,
        forecast,
        validation,
        validation_note,
        event_marks,
    })
}

/// Optimization results for the UI, with display labels for decisions and statistics.
#[derive(Serialize)]
pub struct OptimizeView {
    pub result: eightball_opt::OptResult,
    /// Objective labels, e.g. "max mean(profit)".
    pub objectives: Vec<String>,
    /// Requirement labels, e.g. "prob_below(profit) <= 0.1".
    pub requirements: Vec<String>,
    /// Decision name → display text per candidate value (categories by name).
    pub categories: std::collections::BTreeMap<String, Vec<String>>,
}

fn stat_label(s: &eightball_model::StatRef) -> String {
    let k = serde_json::to_value(s.stat)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    let arg =
        s.p.map(|p| format!(" p{}", p * 100.0))
            .or(s.threshold.map(|t| format!(" {t}")))
            .unwrap_or_default();
    format!("{k}{arg}({})", s.output)
}

/// Optimize the model's decisions (OptQuest).
pub fn optimize_model(
    text: &str,
    path: Option<&str>,
    max_candidates: Option<u64>,
    trials: Option<u64>,
    cancel: &AtomicBool,
    progress: Option<&eightball_opt::ProgressFn>,
) -> Result<OptimizeView, UiError> {
    let model = parse(text)?;
    let opts = eightball_opt::OptOptions {
        max_candidates,
        trials,
        base_dir: base_of(path),
        cancel: Some(cancel),
        progress,
        ..Default::default()
    };
    let result = eightball_opt::optimize(&model, &opts).map_err(|e| match e {
        eightball_opt::OptError::Invalid(d) => UiError::Invalid { diagnostics: d },
        other => err(other.to_string()),
    })?;
    let opt = model.optimize.as_ref().expect("optimized");
    Ok(OptimizeView {
        objectives: opt
            .objectives
            .iter()
            .map(|o| {
                let dir = if matches!(o, eightball_model::Objective::Maximize(_)) {
                    "max"
                } else {
                    "min"
                };
                format!("{dir} {}", stat_label(o.stat()))
            })
            .collect(),
        requirements: opt
            .requirements
            .iter()
            .map(|q| {
                let op = match q.op {
                    eightball_model::CompareOp::Lt => "<",
                    eightball_model::CompareOp::Le => "≤",
                    eightball_model::CompareOp::Gt => ">",
                    eightball_model::CompareOp::Ge => "≥",
                };
                format!("{} {op} {}", stat_label(&q.stat_ref()), q.value)
            })
            .collect(),
        categories: model
            .decisions
            .iter()
            .filter_map(|(n, d)| match d {
                eightball_model::Decision::Categorical { values } => {
                    Some((n.clone(), values.clone()))
                }
                _ => None,
            })
            .collect(),
        result,
    })
}

/// Efficient frontier of the model's decisions (as MCP `efficient_frontier`); a cancelled sweep
/// returns the points finished so far.
pub fn frontier_model(
    text: &str,
    path: Option<&str>,
    points: usize,
    max_candidates: Option<u64>,
    trials: Option<u64>,
    cancel: &AtomicBool,
    progress: Option<&eightball_opt::FrontierProgressFn>,
) -> Result<eightball_opt::Frontier, UiError> {
    let model = parse(text)?;
    let opts = eightball_opt::OptOptions {
        max_candidates,
        trials,
        base_dir: base_of(path),
        cancel: Some(cancel),
        ..Default::default()
    };
    eightball_opt::frontier_with_progress(&model, points, &opts, progress).map_err(|e| match e {
        eightball_opt::OptError::Invalid(d) => UiError::Invalid { diagnostics: d },
        other => err(other.to_string()),
    })
}

/// The model text with a solution applied (decision defaults set to its values).
pub fn apply_solution(
    text: &str,
    decisions: std::collections::BTreeMap<String, f64>,
) -> Result<String, UiError> {
    let model = parse(text)?;
    Ok(io::to_yaml_string(&eightball_opt::apply(
        &model, &decisions,
    )))
}

// ---------------------------------------------------------------------------------------------
// Assistant (LLM): local models by default, cloud only when the user chooses one.

fn ai_provider(llm: Option<&str>) -> Result<eightball_ai::Provider, UiError> {
    match llm.filter(|s| !s.trim().is_empty()) {
        Some(spec) => eightball_ai::Provider::from_spec(spec),
        None => eightball_ai::Provider::default_provider(),
    }
    .map_err(err)
}

#[derive(Serialize)]
pub struct AiStatus {
    /// Running local servers and their models.
    pub local: Vec<(String, Vec<String>)>,
    /// The provider requests would use, if any.
    pub provider: Option<String>,
    pub cloud: bool,
    pub error: Option<String>,
}

pub fn ai_status(llm: Option<&str>) -> AiStatus {
    let local = eightball_ai::detect_local();
    match ai_provider(llm) {
        Ok(p) => AiStatus {
            local,
            provider: Some(p.label()),
            cloud: p.is_cloud(),
            error: None,
        },
        Err(e) => AiStatus {
            local,
            provider: None,
            cloud: false,
            error: Some(match e {
                UiError::Error { message } => message,
                UiError::Invalid { .. } => "invalid".into(),
            }),
        },
    }
}

pub fn ai_build(
    request: &str,
    current: Option<&str>,
    llm: Option<&str>,
) -> Result<eightball_ai::Built, UiError> {
    eightball_ai::build_model(&ai_provider(llm)?, request, current, 3).map_err(err)
}

pub fn ai_explain(text: &str, path: Option<&str>, llm: Option<&str>) -> Result<String, UiError> {
    let model = parse(text)?;
    let r = eightball_sim::run(
        &model,
        &RunOptions {
            base_dir: base_of(path),
            ..Default::default()
        },
    )?;
    eightball_ai::explain(&ai_provider(llm)?, &model, &r).map_err(err)
}

pub fn ai_review(text: &str, llm: Option<&str>) -> Result<Vec<eightball_ai::Finding>, UiError> {
    eightball_ai::review(&ai_provider(llm)?, text).map_err(err)
}

pub fn ai_elicit(
    judgement: Option<&str>,
    q: Option<[f64; 3]>,
    bounds: (Option<f64>, Option<f64>),
    llm: Option<&str>,
) -> Result<eightball_model::Distribution, UiError> {
    match (q, judgement) {
        (Some([l, m, h]), _) => eightball_ai::elicit(l, m, h, bounds.0, bounds.1).map_err(err),
        (None, Some(j)) => eightball_ai::elicit_text(&ai_provider(llm)?, j).map_err(err),
        _ => Err(err("give low/likely/high or a judgement in words")),
    }
}

/// Simulate and render a report: `kind` is `html` (default), `pdf` or `xlsx` (a workbook), or
/// `scenarios-pdf` / `scenarios-xlsx` for the scenario comparison report.
pub fn report_for(
    text: &str,
    trials: Option<u64>,
    seed: Option<u64>,
    path: Option<&str>,
    kind: Option<&str>,
) -> Result<Vec<u8>, UiError> {
    let model = parse(text)?;
    let opts = RunOptions {
        base_dir: base_of(path),
        trials,
        seed,
        ..Default::default()
    };
    let today = eightball_report::today_utc();
    // The scenario report: the base and every scenario with common random numbers.
    if let Some(k @ ("scenarios-pdf" | "scenarios-xlsx")) = kind {
        let sc = eightball_store::run_scenarios(&model, &opts)?;
        return if k == "scenarios-pdf" {
            Ok(eightball_report::render_scenarios_pdf(&sc, &today))
        } else {
            eightball_report::render_scenarios_xlsx(&sc, &today).map_err(err)
        };
    }
    let result = eightball_sim::run(&model, &opts)?;
    Ok(match kind {
        Some("pdf") => eightball_report::render_pdf(&model, &result, &today),
        Some("xlsx") => eightball_report::render_xlsx(&model, &result, &today).map_err(err)?,
        _ => eightball_report::render(&model, &result, &today).into_bytes(),
    })
}

#[derive(Serialize)]
pub struct HistoryView {
    current: String,
    branches: std::collections::BTreeMap<String, String>,
    entries: Vec<eightball_store::Entry>,
}

fn store_err(e: eightball_store::StoreError) -> UiError {
    err(e)
}

pub fn history_log(path: &str) -> Result<HistoryView, UiError> {
    let h = eightball_store::History::for_model(std::path::Path::new(path));
    Ok(HistoryView {
        current: h.current_branch(),
        branches: h.branches().map_err(store_err)?,
        entries: h.log(None).map_err(store_err)?,
    })
}

pub fn history_snapshot(
    path: &str,
    text: &str,
    message: &str,
) -> Result<eightball_store::Entry, UiError> {
    eightball_store::History::for_model(std::path::Path::new(path))
        .snapshot(text, message)
        .map_err(store_err)
}

pub fn history_text(path: &str, id: &str) -> Result<String, UiError> {
    let h = eightball_store::History::for_model(std::path::Path::new(path));
    h.entry(id).and_then(|e| h.text(&e)).map_err(store_err)
}

pub fn history_branch(path: &str, name: &str) -> Result<(), UiError> {
    eightball_store::History::for_model(std::path::Path::new(path))
        .create_branch(name, None)
        .map_err(store_err)
}

pub fn history_switch(path: &str, name: &str) -> Result<String, UiError> {
    let h = eightball_store::History::for_model(std::path::Path::new(path));
    h.switch(name).map_err(store_err)?;
    h.entry(name).and_then(|e| h.text(&e)).map_err(store_err)
}

/// Attribute the change between a history entry and the current text to each model edit.
pub fn history_explain(
    path: &str,
    from: &str,
    text: &str,
    trials: u64,
) -> Result<eightball_store::Explanation, UiError> {
    let old_text = history_text(path, from)?;
    let (old, new) = (parse(&old_text)?, parse(text)?);
    eightball_store::explain(&old, &new, trials, 1, std::path::Path::new(path).parent())
        .map_err(Into::into)
}

/// Recorded runs side by side, the first being the baseline (`8ball compare --model`).
pub fn history_compare(path: &str, ids: &[String]) -> Result<eightball_store::Comparison, UiError> {
    let runs = ids
        .iter()
        .map(|id| eightball_store::load_run(id, Some(std::path::Path::new(path))).map_err(err))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(eightball_store::compare(&runs))
}

/// Model changes between a history entry and the current text.
pub fn history_diff(
    path: &str,
    from: &str,
    text: &str,
) -> Result<Vec<eightball_store::Change>, UiError> {
    let old = parse(&history_text(path, from)?)?;
    Ok(eightball_store::model_diff(&old, &parse(text)?))
}

/// Analysis tools the UI may call through the shared MCP implementations. Read-only by design:
/// no tool here writes files or makes network requests.
pub const ENGINE_TOOLS: &[&str] = &[
    "forecast_data",
    "reconcile_forecasts",
    "forecast_hierarchy",
    "classify_items",
    "decision_table",
    "two_dimensional_simulation",
    "decision_tree",
    "statistical_test",
    "regression",
    "estimate_elasticity",
    "estimate_lift",
    "efficient_frontier",
    "prepare_data",
    "run_scenarios",
    "diff_models",
    "fit_distribution",
    "bootstrap",
    "scenario_discovery",
    "value_of_information",
    "resample_data",
];

pub fn engine_call(tool: &str, args: &serde_json::Value) -> Result<serde_json::Value, UiError> {
    if !ENGINE_TOOLS.contains(&tool) {
        return Err(err(format!("'{tool}' is not available in the app")));
    }
    eightball_mcp::call(tool, args).map_err(err)
}

/// Fetch the `fetch:` requests of data entries in `text` and rewrite their snapshots next to
/// `model_path`. Separate from [`ENGINE_TOOLS`] because it writes files and uses the network.
pub fn refresh_data(
    text: &str,
    model_path: &str,
    names: &[String],
) -> Result<serde_json::Value, UiError> {
    let base = std::path::Path::new(model_path)
        .parent()
        .ok_or_else(|| err("save the model first: snapshots are written next to it"))?;
    eightball_mcp::call(
        "refresh_data",
        &serde_json::json!({ "model": text, "base_dir": base, "names": names }),
    )
    .map_err(err)
}

/// The admitted data sources (the MCP `list_data_sources` rows: key need, licence, example request).
pub fn data_sources() -> Result<serde_json::Value, UiError> {
    eightball_mcp::call("list_data_sources", &serde_json::json!({})).map_err(err)
}

/// Rows shown by the source catalog's preview.
const PREVIEW_ROWS: usize = 12;

/// Fetch `request` (network) and return its first rows without writing anything, so the user can
/// check the series before adding it to the model as a fetch-backed data entry.
pub fn fetch_preview(request: &serde_json::Value) -> Result<serde_json::Value, UiError> {
    let req: eightball_connectors::Request =
        serde_json::from_value(request.clone()).map_err(|e| err(format!("request: {e}")))?;
    let f = eightball_connectors::fetch(&req).map_err(err)?;
    let ids = f.series_ids.as_deref();
    let rows: Vec<serde_json::Value> = (0..f.labels.len().min(PREVIEW_ROWS))
        .map(|i| serde_json::json!([ids.map(|s| s[i].clone()), f.labels[i], f.values[i]]))
        .collect();
    let info = eightball_connectors::source_info(req.catalog_name());
    Ok(serde_json::json!({
        "description": f.description,
        "column": f.name,
        "long": ids.is_some(),
        "values": f.values.len(),
        "first": f.labels.first(),
        "last": f.labels.last(),
        "rows": rows,
        "url": f.url,
        "attribution": info.map(|i| i.attribution),
        "licence": info.map(|i| i.licence),
    }))
}

/// Fetch `request` (network) and write it as CSV to `output`, as `8ball fetch … --out` does (MCP
/// `fetch_data`). Separate from [`ENGINE_TOOLS`] because it writes a file and uses the network.
pub fn fetch_save(request: &serde_json::Value, output: &str) -> Result<serde_json::Value, UiError> {
    eightball_mcp::call(
        "fetch_data",
        &serde_json::json!({ "request": request, "output": output }),
    )
    .map_err(err)
}

/// Every formula cell of a workbook, the default outputs flagged (File → Import Excel…).
pub fn excel_cells(path: &str) -> Result<Vec<eightball_excel::FormulaCell>, UiError> {
    eightball_excel::formula_cells(std::path::Path::new(path)).map_err(err)
}

/// Import a workbook as MCP `import_excel` does, without writing files: `{model, report}`.
/// `uncertain`: `[{cell, name, dist, truncate?}]`.
pub fn import_excel(
    path: &str,
    outputs: &[String],
    uncertain: &serde_json::Value,
    iterate: bool,
) -> Result<serde_json::Value, UiError> {
    eightball_mcp::call(
        "import_excel",
        &serde_json::json!({ "path": path, "outputs": outputs, "uncertain": uncertain, "iterate": iterate }),
    )
    .map_err(err)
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
    pub fn read_text(path: String) -> Result<String, UiError> {
        super::read_text(&path)
    }
    #[tauri::command]
    pub fn write_text(path: String, text: String) -> Result<(), UiError> {
        super::write_text(&path, &text)
    }
    #[tauri::command]
    pub fn share_start(path: String) -> Result<ShareInfo, UiError> {
        super::share_start(&path, None)
    }
    #[tauri::command]
    pub fn share_status() -> Option<ShareInfo> {
        super::share_status()
    }
    #[tauri::command]
    pub fn share_stop() {
        super::share_stop()
    }
    #[tauri::command]
    pub async fn share_fetch(
        url: String,
        code: String,
    ) -> Result<eightball_share::Snapshot, UiError> {
        tauri::async_runtime::spawn_blocking(move || super::share_fetch(&url, &code))
            .await
            .map_err(err)?
    }
    /// The passphrase dialog's answer, used for encrypted files for the rest of the session.
    #[tauri::command]
    pub fn set_passphrase(passphrase: String) {
        eightball_crypt::remember(&passphrase);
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
    pub async fn analyze_series(
        req: super::SeriesRequest,
    ) -> Result<super::SeriesAnalysis, UiError> {
        tauri::async_runtime::spawn_blocking(move || super::analyze_series(&req))
            .await
            .map_err(err)?
    }
    #[tauri::command]
    pub async fn engine_call(
        tool: String,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, UiError> {
        tauri::async_runtime::spawn_blocking(move || super::engine_call(&tool, &args))
            .await
            .map_err(err)?
    }
    #[tauri::command]
    pub async fn refresh_data(
        text: String,
        model_path: String,
        names: Vec<String>,
    ) -> Result<serde_json::Value, UiError> {
        tauri::async_runtime::spawn_blocking(move || {
            super::refresh_data(&text, &model_path, &names)
        })
        .await
        .map_err(err)?
    }
    #[tauri::command]
    pub async fn excel_cells(path: String) -> Result<Vec<eightball_excel::FormulaCell>, UiError> {
        tauri::async_runtime::spawn_blocking(move || super::excel_cells(&path))
            .await
            .map_err(err)?
    }
    #[tauri::command]
    pub async fn import_excel(
        path: String,
        outputs: Vec<String>,
        uncertain: serde_json::Value,
        iterate: Option<bool>,
    ) -> Result<serde_json::Value, UiError> {
        tauri::async_runtime::spawn_blocking(move || {
            super::import_excel(&path, &outputs, &uncertain, iterate.unwrap_or(false))
        })
        .await
        .map_err(err)?
    }
    #[tauri::command]
    pub fn data_sources() -> Result<serde_json::Value, UiError> {
        super::data_sources()
    }
    #[tauri::command]
    pub async fn fetch_preview(request: serde_json::Value) -> Result<serde_json::Value, UiError> {
        tauri::async_runtime::spawn_blocking(move || super::fetch_preview(&request))
            .await
            .map_err(err)?
    }
    #[tauri::command]
    pub async fn fetch_save(
        request: serde_json::Value,
        output: String,
    ) -> Result<serde_json::Value, UiError> {
        tauri::async_runtime::spawn_blocking(move || super::fetch_save(&request, &output))
            .await
            .map_err(err)?
    }
    #[tauri::command]
    pub fn apply_solution(
        text: String,
        decisions: std::collections::BTreeMap<String, f64>,
    ) -> Result<String, UiError> {
        super::apply_solution(&text, decisions)
    }
    #[tauri::command]
    pub async fn ai_status(llm: Option<String>) -> Result<super::AiStatus, UiError> {
        tauri::async_runtime::spawn_blocking(move || super::ai_status(llm.as_deref()))
            .await
            .map_err(err)
    }
    #[tauri::command]
    pub async fn ai_build(
        request: String,
        current: Option<String>,
        llm: Option<String>,
    ) -> Result<eightball_ai::Built, UiError> {
        tauri::async_runtime::spawn_blocking(move || {
            super::ai_build(&request, current.as_deref(), llm.as_deref())
        })
        .await
        .map_err(err)?
    }
    #[tauri::command]
    pub async fn ai_explain(
        text: String,
        path: Option<String>,
        llm: Option<String>,
    ) -> Result<String, UiError> {
        tauri::async_runtime::spawn_blocking(move || {
            super::ai_explain(&text, path.as_deref(), llm.as_deref())
        })
        .await
        .map_err(err)?
    }
    #[tauri::command]
    pub async fn ai_review(
        text: String,
        llm: Option<String>,
    ) -> Result<Vec<eightball_ai::Finding>, UiError> {
        tauri::async_runtime::spawn_blocking(move || super::ai_review(&text, llm.as_deref()))
            .await
            .map_err(err)?
    }
    #[tauri::command]
    pub fn ai_elicit(
        judgement: Option<String>,
        low: Option<f64>,
        likely: Option<f64>,
        high: Option<f64>,
        min: Option<f64>,
        max: Option<f64>,
        llm: Option<String>,
    ) -> Result<eightball_model::Distribution, UiError> {
        let q = match (low, likely, high) {
            (Some(a), Some(b), Some(c)) => Some([a, b, c]),
            _ => None,
        };
        super::ai_elicit(judgement.as_deref(), q, (min, max), llm.as_deref())
    }
    #[tauri::command]
    pub fn model_schema() -> serde_json::Value {
        super::model_schema()
    }
    #[tauri::command]
    pub async fn tornado(
        text: String,
        percentiles: Vec<f64>,
        path: Option<String>,
    ) -> Result<eightball_sim::tornado::TornadoResult, UiError> {
        tauri::async_runtime::spawn_blocking(move || {
            super::tornado_for(&text, &percentiles, path.as_deref())
        })
        .await
        .map_err(err)?
    }
    #[tauri::command]
    pub async fn export_report(
        text: String,
        path: String,
        trials: Option<u64>,
        seed: Option<u64>,
        model_path: Option<String>,
        kind: Option<String>,
    ) -> Result<(), UiError> {
        let bytes = tauri::async_runtime::spawn_blocking(move || {
            super::report_for(&text, trials, seed, model_path.as_deref(), kind.as_deref())
        })
        .await
        .map_err(err)??;
        std::fs::write(&path, bytes).map_err(|e| err(format!("cannot write {path}: {e}")))
    }
    #[tauri::command]
    pub fn overlay(
        state: State<'_, AppState>,
        names: Vec<String>,
        bins: usize,
    ) -> Result<Overlay, UiError> {
        let guard = state.last.lock().expect("lock");
        super::overlay_of(
            guard
                .as_ref()
                .ok_or_else(|| err("no simulation results yet"))?,
            &names,
            bins,
        )
    }
    #[tauri::command]
    pub fn scatter(
        state: State<'_, AppState>,
        x: String,
        y: String,
        max: usize,
    ) -> Result<Scatter, UiError> {
        let guard = state.last.lock().expect("lock");
        super::scatter_of(
            guard
                .as_ref()
                .ok_or_else(|| err("no simulation results yet"))?,
            &x,
            &y,
            max,
        )
    }
    #[tauri::command]
    pub fn history_log(path: String) -> Result<HistoryView, UiError> {
        super::history_log(&path)
    }
    #[tauri::command]
    pub fn history_snapshot(
        path: String,
        text: String,
        message: String,
    ) -> Result<eightball_store::Entry, UiError> {
        super::history_snapshot(&path, &text, &message)
    }
    #[tauri::command]
    pub fn history_text(path: String, id: String) -> Result<String, UiError> {
        super::history_text(&path, &id)
    }
    #[tauri::command]
    pub fn history_branch(path: String, name: String) -> Result<(), UiError> {
        super::history_branch(&path, &name)
    }
    #[tauri::command]
    pub fn history_switch(path: String, name: String) -> Result<String, UiError> {
        super::history_switch(&path, &name)
    }
    #[tauri::command]
    pub fn history_diff(
        path: String,
        from: String,
        text: String,
    ) -> Result<Vec<eightball_store::Change>, UiError> {
        super::history_diff(&path, &from, &text)
    }
    #[tauri::command]
    pub fn history_compare(
        path: String,
        ids: Vec<String>,
    ) -> Result<eightball_store::Comparison, UiError> {
        super::history_compare(&path, &ids)
    }
    #[tauri::command]
    pub async fn history_explain(
        path: String,
        from: String,
        text: String,
        trials: u64,
    ) -> Result<eightball_store::Explanation, UiError> {
        tauri::async_runtime::spawn_blocking(move || {
            super::history_explain(&path, &from, &text, trials)
        })
        .await
        .map_err(err)?
    }
}

/// Native e2e tests only (debug builds; never compiled into release): with `EIGHTBALL_TEST_DIALOG_PATH`
/// set, this stands in for the dialog plugin so WebDriver drives the real file commands without a
/// native dialog. `open` returns that path; `save` returns `EIGHTBALL_TEST_SAVE_DIR` joined with the
/// dialog's suggested file name.
#[cfg(debug_assertions)]
mod native_e2e {
    /// msedgedriver passes its DevTools switches in `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, but
    /// WebView2 ignores the variable when the app sets arguments itself, as wry always does.
    pub fn webdriver_browser_args(config: &mut tauri::Config) {
        if let Ok(args) = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS") {
            for window in &mut config.app.windows {
                window.additional_browser_args = Some(args.clone());
            }
        }
    }

    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct SaveOptions {
        default_path: Option<String>,
    }

    /// The next Open answer: the first line of `open-path.txt` in the save directory when the test
    /// wrote one, else `EIGHTBALL_TEST_DIALOG_PATH`.
    #[tauri::command]
    fn open() -> Option<String> {
        let chosen = std::env::var_os("EIGHTBALL_TEST_SAVE_DIR")
            .map(|dir| std::path::Path::new(&dir).join("open-path.txt"))
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| text.lines().next().map(|l| l.trim().to_string()))
            .filter(|p| !p.is_empty());
        chosen.or_else(|| std::env::var("EIGHTBALL_TEST_DIALOG_PATH").ok())
    }

    /// WebDriver cannot raise the window's close request itself: the test emits `e2e-close-window`
    /// and the real `window.close()` runs, as the X button or ⌘Q would.
    pub fn close_on_event<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
        use tauri::{Listener, Manager};
        if std::env::var_os("EIGHTBALL_TEST_DIALOG_PATH").is_none() {
            return;
        }
        let handle = app.clone();
        app.listen("e2e-close-window", move |_| {
            if let Some(window) = handle.get_webview_window("main") {
                let _ = window.close();
            }
        });
    }

    #[tauri::command]
    fn save(options: SaveOptions) -> Option<String> {
        let dir = std::env::var_os("EIGHTBALL_TEST_SAVE_DIR")?;
        let name = options.default_path.unwrap_or_else(|| "untitled".into());
        let name = std::path::Path::new(&name).file_name()?.to_owned();
        Some(
            std::path::Path::new(&dir)
                .join(name)
                .to_string_lossy()
                .into_owned(),
        )
    }

    pub fn plugin<R: tauri::Runtime>() -> Option<tauri::plugin::TauriPlugin<R>> {
        std::env::var_os("EIGHTBALL_TEST_DIALOG_PATH")?;
        Some(
            tauri::plugin::Builder::new("dialog")
                .invoke_handler(tauri::generate_handler![open, save])
                .build(),
        )
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().plugin(tauri_plugin_opener::init());
    #[cfg(debug_assertions)]
    let builder = match native_e2e::plugin() {
        Some(stub) => builder.plugin(stub),
        None => builder.plugin(tauri_plugin_dialog::init()),
    };
    #[cfg(not(debug_assertions))]
    let builder = builder.plugin(tauri_plugin_dialog::init());
    #[allow(unused_mut)]
    let mut context = tauri::generate_context!();
    #[cfg(debug_assertions)]
    native_e2e::webdriver_browser_args(context.config_mut());
    let app = builder
        .manage(AppState::default())
        .setup(|_app| {
            #[cfg(debug_assertions)]
            native_e2e::close_on_event(_app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::validate_model,
            commands::model_to_yaml,
            commands::templates,
            commands::read_text,
            commands::write_text,
            commands::set_passphrase,
            commands::share_start,
            commands::share_status,
            commands::share_stop,
            commands::share_fetch,
            run_simulation,
            cancel_simulation,
            certainty,
            output_histogram,
            commands::dist_preview,
            sensitivity,
            commands::summarize,
            commands::model_schema,
            commands::analyze_series,
            commands::engine_call,
            commands::refresh_data,
            commands::data_sources,
            commands::excel_cells,
            commands::import_excel,
            commands::fetch_preview,
            commands::fetch_save,
            commands::apply_solution,
            commands::ai_status,
            commands::ai_build,
            commands::ai_explain,
            commands::ai_review,
            commands::ai_elicit,
            optimize,
            frontier,
            commands::tornado,
            commands::export_report,
            commands::overlay,
            commands::scatter,
            commands::history_log,
            commands::history_snapshot,
            commands::history_text,
            commands::history_branch,
            commands::history_switch,
            commands::history_diff,
            commands::history_compare,
            commands::history_explain
        ])
        .build(context)
        .expect("error while building tauri application");
    app.run(|handle, event| {
        // ⌘Q on macOS (and the last window going away) asks to exit without a code. While the window
        // still exists, send it through its own close request so the unsaved-changes prompt runs;
        // once it is destroyed no window is left and the exit goes ahead.
        if let tauri::RunEvent::ExitRequested {
            api, code: None, ..
        } = event
        {
            use tauri::Manager;
            if let Some(window) = handle.get_webview_window("main") {
                api.prevent_exit();
                let _ = window.close();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn validate_model_keeps_distribution_warnings_when_formulas_fail() {
        let v = super::validate_model(
            "schema: 8ball/v0\nname: t\nassumptions:\n  units: { dist: { type: normal, mean: 1, sd: 2 } }\nformulas:\n  rev: units * price\noutputs: { rev: {} }\n",
            "yaml",
        );
        let codes: Vec<_> = v.diagnostics.iter().map(|d| d.code).collect();
        assert!(!v.ok);
        assert!(codes.contains(&"W104"), "{codes:?}");
    }

    #[test]
    fn automatic_validation_holds_back_from_24_observations_else_in_sample() {
        use eightball_forecast::Validation as V;
        let manual = V::Holdout(5);
        assert_eq!(super::choose_validation(true, manual, 23).0, V::InSample);
        assert!(
            super::choose_validation(true, manual, 23)
                .1
                .unwrap()
                .contains("23 observations")
        );
        assert_eq!(
            super::choose_validation(true, manual, 24),
            (V::Holdout(6), None)
        );
        assert_eq!(
            super::choose_validation(true, manual, 200),
            (V::Holdout(12), None)
        );
        assert_eq!(super::choose_validation(false, manual, 10), (manual, None));
    }

    #[test]
    fn analyze_series_applies_the_data_entry_prepare_steps() {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../templates/data/shop-sales.csv"
        );
        let req: super::SeriesRequest = serde_json::from_value(serde_json::json!({
            "file": file, "time": "month", "value": "sales", "horizon": 3,
            "prepare": [{ "filter": { "column": "store", "equals": "shop_b" } }, { "select": ["month", "sales"] }]
        }))
        .unwrap();
        let Ok(a) = super::analyze_series(&req) else {
            panic!("analyze_series failed");
        };
        assert_eq!((a.rows, a.columns.len()), (48, 2));
    }
}
