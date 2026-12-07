//! The simulation runner.
//!
//! Trials are processed in blocks evaluated in parallel. Every random draw is a pure function of
//! (seed, assumption, trial index), so results are identical for any thread count, and the
//! block layout only decides where precision control may stop (recorded in the receipt).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use eightball_formula::text::TEXT_ERROR;
use eightball_formula::{Ctx, Def, Phase, Program, Val};
use eightball_model::{
    Decision, Diagnostic, Model, Sampling, Severity, content_hash, snapshot, validate,
};
use eightball_stats::{
    Dist, Summary, UniformSource, certainty, max_drawdown, percentile, rng::stream_id,
    sampling::LHS_BLOCK, sort_finite, tail_risk,
};
use rayon::prelude::*;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::analysis::{self, Capability, Sensitivity};
use crate::correlate::Correlator;

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
const BLOCK: usize = 4096;
/// With precision control, check stopping rules every this many trials (Crystal Ball: 500).
const PRECISION_BLOCK: usize = 1000;
/// Maximum blocks evaluated in parallel per round (rounds start at 1 and double).
const ROUND_BLOCKS: usize = 32;
/// Rank-correlation sensitivity uses at most this many leading trials (standard error of a
/// rank correlation ≈ 1/√n ≈ 0.002), keeping memory bounded for very large runs.
pub const SENSITIVITY_MAX_TRIALS: usize = 200_000;

/// Percentiles reported for every output.
pub const PERCENTILES: [f64; 17] = [
    0.0, 0.01, 0.05, 0.1, 0.2, 0.25, 0.3, 0.4, 0.5, 0.6, 0.7, 0.75, 0.8, 0.9, 0.95, 0.99, 1.0,
];

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Progress {
    pub trials_done: u64,
    pub trials_total: u64,
}

/// Progress callback: progress plus the output values collected so far (in output order).
pub type ProgressFn<'a> = dyn Fn(Progress, &[Vec<f64>]) + Sync + 'a;

#[derive(Default)]
pub struct RunOptions<'a> {
    pub trials: Option<u64>,
    pub seed: Option<u64>,
    pub sampling: Option<Sampling>,
    /// Decision variable values (default: `initial`, else midpoint / first value).
    pub decisions: BTreeMap<String, f64>,
    /// Set to stop the run early (UI "Stop").
    pub cancel: Option<&'a AtomicBool>,
    /// Called after each round with progress and the output values collected so far
    /// (in output order), for live charts.
    pub progress: Option<&'a ProgressFn<'a>>,
    /// Directory that relative data paths in the model are resolved against (the model's folder).
    pub base_dir: Option<std::path::PathBuf>,
    /// Forecast fits shared across runs of this model (see `ForecastCache`).
    pub forecasts: Option<&'a crate::forecasting::ForecastCache>,
}

#[derive(Debug, thiserror::Error)]
pub enum SimError {
    #[error("model has errors")]
    Invalid(Vec<Diagnostic>),
    #[error("{0}")]
    Unsupported(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    TrialsReached,
    PrecisionReached,
    Cancelled,
}

#[derive(Debug, Clone, Serialize)]
pub struct Receipt {
    pub run_id: String,
    pub model_sha256: String,
    pub engine: &'static str,
    pub engine_version: &'static str,
    pub platform: String,
    pub rng: &'static str,
    pub seed: u64,
    pub sampling: Sampling,
    pub lhs_block: u64,
    pub block_size: usize,
    /// Leading trials used for rank-correlation sensitivity.
    pub sensitivity_trials: u64,
    pub trials_requested: u64,
    pub trials_run: u64,
    pub stop_reason: StopReason,
    pub decisions: BTreeMap<String, f64>,
    pub started_at_unix_ms: u128,
    pub duration_ms: u128,
    /// SHA-256 of each output's values (f64 little-endian, trial order).
    pub outputs_sha256: BTreeMap<String, String>,
    /// The scenario run (`8ball run --scenario`); `model_sha256` is then that of the scenario's
    /// model, and `8ball replay` applies the scenario again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CertaintyRange {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub certainty: f64,
}

/// Tail risk of an output that declares `risk:`, in the output's own units.
#[derive(Debug, Clone, Serialize)]
pub struct RiskResult {
    pub confidence: f64,
    pub tail: eightball_model::Tail,
    /// Value at Risk: the bad-tail quantile at `confidence`.
    pub var: f64,
    /// Conditional VaR (expected shortfall): the mean of the trials in that tail.
    pub cvar: f64,
    /// Per-period outputs only: the largest peak-to-later-value decline of each trial's path,
    /// measured from the first period's value (the starting value is not part of the path) and
    /// always downward, whatever the risk tail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_drawdown: Option<Drawdown>,
}

/// Distribution across trials of the maximum drawdown, in the output's units.
#[derive(Debug, Clone, Serialize)]
pub struct Drawdown {
    pub mean: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
}

fn drawdown(rows: &[f64], periods: usize) -> Option<Drawdown> {
    let mut dd: Vec<f64> = rows.chunks(periods).map(max_drawdown).collect();
    sort_finite(&mut dd);
    let s = Summary::from_sorted(&dd)?;
    Some(Drawdown {
        mean: s.mean,
        p50: percentile(&dd, 0.5),
        p95: percentile(&dd, 0.95),
        p99: percentile(&dd, 0.99),
    })
}

/// Distribution of a per-period output in one period (fan / trend charts).
#[derive(Debug, Clone, Serialize)]
pub struct PeriodStats {
    pub label: String,
    pub mean: f64,
    pub std: f64,
    pub p5: f64,
    pub p50: f64,
    pub p95: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutputResult {
    pub name: String,
    pub label: Option<String>,
    pub summary: Option<Summary>,
    /// `[p, value]` pairs.
    pub percentiles: Vec<(f64, f64)>,
    pub certainty: Option<CertaintyRange>,
    pub capability: Option<Capability>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk: Option<RiskResult>,
    pub sensitivity: Vec<Sensitivity>,
    /// Trials whose value was NaN (e.g. 0/0, invalid parameters); excluded from statistics.
    pub invalid_trials: usize,
    /// For per-period outputs: statistics in every period. The headline statistics above
    /// describe the final period.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub periods: Option<Vec<PeriodStats>>,
    /// A text output's category frequencies (it has no numeric statistics).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<TextResult>,
    #[serde(skip)]
    pub values: Vec<f64>,
}

/// Frequencies of a text output's values over the valid trials.
#[derive(Debug, Clone, Serialize)]
pub struct TextResult {
    /// By count descending, then value.
    pub categories: Vec<TextCategory>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TextCategory {
    pub value: String,
    pub count: u64,
    /// Of the valid trials.
    pub share: f64,
}

/// A text output's per-trial values over a run: one table for the run, blocks merged in order.
#[derive(Default)]
struct TextColumn {
    cats: Vec<String>,
    index: std::collections::HashMap<String, u32>,
    ids: Vec<u32>,
}

impl TextColumn {
    fn extend(&mut self, v: &Val, len: usize) {
        let Val::Text { cats, ids } = v else {
            unreachable!("text output")
        };
        let map: Vec<u32> = cats
            .iter()
            .map(|c| {
                *self.index.entry(c.clone()).or_insert_with(|| {
                    self.cats.push(c.clone());
                    (self.cats.len() - 1) as u32
                })
            })
            .collect();
        let at = |id: u32| {
            if id == TEXT_ERROR {
                id
            } else {
                map[id as usize]
            }
        };
        match ids.as_slice() {
            [one] => self.ids.extend(std::iter::repeat_n(at(*one), len)),
            many => self.ids.extend(many.iter().map(|&id| at(id))),
        }
    }

    /// (frequencies, error trials, SHA-256 of the per-trial strings: length-prefixed UTF-8, an
    /// error as length u64::MAX).
    fn finish(&self) -> (TextResult, usize, String) {
        let mut counts = vec![0u64; self.cats.len()];
        let mut h = Sha256::new();
        let mut errors = 0;
        for &id in &self.ids {
            if id == TEXT_ERROR {
                errors += 1;
                h.update(u64::MAX.to_le_bytes());
            } else {
                let s = &self.cats[id as usize];
                counts[id as usize] += 1;
                h.update((s.len() as u64).to_le_bytes());
                h.update(s.as_bytes());
            }
        }
        let valid = (self.ids.len() - errors) as f64;
        let mut categories: Vec<TextCategory> = self
            .cats
            .iter()
            .zip(counts)
            .filter(|(_, n)| *n > 0)
            .map(|(v, count)| TextCategory {
                value: v.clone(),
                count,
                share: count as f64 / valid,
            })
            .collect();
        categories.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.value.cmp(&b.value)));
        (TextResult { categories }, errors, hex::encode(h.finalize()))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AssumptionResult {
    pub name: String,
    pub summary: Option<Summary>,
    #[serde(skip)]
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SimResult {
    pub receipt: Receipt,
    pub outputs: Vec<OutputResult>,
    pub assumptions: Vec<AssumptionResult>,
    pub warnings: Vec<String>,
    /// Informational messages (e.g. which forecasting method was chosen).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Time-series forecasts behind `from_forecast` assumptions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forecasts: Vec<crate::forecasting::ForecastSummary>,
    /// Source attribution of every fetch-backed data entry (from its snapshot metadata).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attribution: Vec<String>,
}

impl SimResult {
    pub fn output(&self, name: &str) -> Option<&OutputResult> {
        self.outputs.iter().find(|o| o.name == name)
    }
}

/// One sampled assumption.
pub(crate) struct Sampled {
    pub(crate) name: String,
    node: usize,
    pub(crate) source: UniformSource,
    /// Prebuilt when every parameter is a literal.
    dist: Option<Dist>,
    model_dist: Option<eightball_model::Distribution>,
    truncate: Option<eightball_model::Bounds>,
    per_period: bool,
    /// Sorted empirical sample (forecast-backed assumptions).
    empirical: Option<Vec<f64>>,
    process: Option<eightball_model::Process>,
}

pub(crate) struct Plan<'m> {
    model: &'m Model,
    program: Program,
    pub(crate) sampled: Vec<Sampled>,
    /// Correlation among one-draw assumptions (applied once per block).
    pub(crate) correlator: Option<Correlator>,
    /// Correlation among per-period assumptions and processes (applied in every period).
    pub(crate) period_correlator: Option<Correlator>,
    decisions: BTreeMap<String, f64>,
    pub(crate) outputs: Vec<(String, usize)>,
    pub(crate) seed: u64,
    by_node: BTreeMap<usize, usize>,
    /// Per position in `program.order`, the nodes no later node reads, dropped from a block's
    /// values there so a large model's memory stays bounded (see [`free_after`]).
    free_after: Vec<Vec<usize>>,
    notes: Vec<String>,
    forecasts: Vec<crate::forecasting::ForecastSummary>,
    /// Stale or edited data snapshots; regressors that may not line up with their series.
    snapshot_warnings: Vec<String>,
}

/// Per position in `program.order`, the nodes whose last reader is there (or, read by none,
/// themselves), except `keep` (outputs and sampled assumptions, read after evaluation). Empty, so
/// nothing is dropped, when a node is evaluated outside the single pass over `order`: multi-period
/// models (the loop and post-loop nodes read earlier values) and iterated cycles.
fn free_after(program: &Program, keep: &[usize]) -> Vec<Vec<usize>> {
    if !program.cycles.is_empty() || program.nodes.iter().any(|n| n.phase != Phase::Pre) {
        return Vec::new();
    }
    let mut kept = vec![false; program.nodes.len()];
    for &k in keep {
        kept[k] = true;
    }
    let mut last = vec![0; program.nodes.len()];
    for (pos, &i) in program.order.iter().enumerate() {
        last[i] = last[i].max(pos);
        for &d in &program.deps[i] {
            last[d] = last[d].max(pos);
        }
    }
    let mut out = vec![Vec::new(); program.order.len()];
    for &i in &program.order {
        if !kept[i] {
            out[last[i]].push(i);
        }
    }
    out
}

pub(crate) struct BlockOut {
    pub(crate) outputs: Vec<Vec<f64>>,
    /// Row-major trials × periods for per-period outputs.
    pub(crate) period_outputs: Vec<Option<Vec<f64>>>,
    /// Text outputs' values (their `outputs` entry is NaN).
    pub(crate) texts: Vec<Option<Val>>,
    pub(crate) assumptions: Vec<Vec<f64>>,
    /// Per iterated cycle, the trials that did not converge.
    pub(crate) unconverged: Vec<usize>,
}

pub fn default_decision_value(d: &Decision) -> f64 {
    match d {
        Decision::Continuous {
            min, max, initial, ..
        } => initial.unwrap_or((min + max) / 2.0),
        Decision::Integer {
            min, max, initial, ..
        } => initial.map_or(((min + max) / 2) as f64, |v| v as f64),
        Decision::Discrete { values } => values[0],
        // Categorical decisions are 1-based indexes into `values` in formulas.
        Decision::Categorical { .. } => 1.0,
    }
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

impl<'m> Plan<'m> {
    pub(crate) fn new(model: &'m Model, opts: &RunOptions) -> Result<Plan<'m>, SimError> {
        // Snapshot checks only read files: runs never fetch.
        let (snapshot_warnings, snapshot_errors): (Vec<Diagnostic>, Vec<Diagnostic>) =
            snapshot::check(
                model,
                opts.base_dir.as_deref(),
                "MODEL",
                snapshot::now_unix(),
            )
            .into_iter()
            .partition(|d| d.severity == Severity::Warning);
        let errors: Vec<Diagnostic> = validate(model)
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .chain(snapshot_errors)
            .collect();
        if !errors.is_empty() {
            return Err(SimError::Invalid(errors));
        }
        let program = Program::compile(model).map_err(SimError::Invalid)?;
        let seed = opts
            .seed
            .or(model.settings.seed)
            .unwrap_or_else(|| eightball_stats::rng::mix64(now_ms() as u64));
        let sampling = opts.sampling.unwrap_or(model.settings.sampling);
        let total = opts.trials.unwrap_or(model.settings.trials);

        let fit = || crate::forecasting::run_forecasts(model, opts.base_dir.as_deref(), seed);
        let fitted;
        let forecasts = match opts.forecasts.and_then(|c| c.get(seed, fit)) {
            Some(cached) => cached,
            None => {
                fitted = fit();
                &fitted
            }
        }
        .as_ref()
        .map_err(|e| SimError::Unsupported(e.clone()))?;
        let notes: Vec<String> = forecasts.values().map(|f| f.note.clone()).collect();
        let forecast_summaries: Vec<_> = forecasts.values().map(|f| f.summary.clone()).collect();
        let mut sampled = Vec::new();
        let mut data_warnings = Vec::new();
        for (dim, (name, a)) in model.assumptions.iter().enumerate() {
            let node = program.index_of(name).expect("assumption node");
            let source = UniformSource {
                method: sampling,
                seed,
                stream: stream_id(name),
                dimension: dim as u32,
                total,
            };
            if let Some(ff) = &a.from_forecast {
                let run = &forecasts[&ff.forecast];
                sampled.push(Sampled {
                    name: name.clone(),
                    node,
                    source,
                    dist: None,
                    model_dist: None,
                    truncate: None,
                    per_period: false,
                    empirical: Some(crate::forecasting::aggregate(run, ff)),
                    process: None,
                });
                continue;
            }
            if let Some(p) = &a.process {
                sampled.push(Sampled {
                    name: name.clone(),
                    node,
                    source,
                    dist: None,
                    model_dist: None,
                    truncate: None,
                    per_period: model.timeline.is_some(),
                    empirical: None,
                    process: Some(p.clone()),
                });
                continue;
            }
            let from_estimate;
            let d = match (&a.dist, &a.from_estimate) {
                (Some(d), _) => d,
                (None, Some(fe)) => {
                    from_estimate =
                        crate::estimates::distribution(model, opts.base_dir.as_deref(), fe)
                            .map_err(|e| {
                                SimError::Unsupported(format!("assumption '{name}': {e}"))
                            })?;
                    &from_estimate
                }
                _ => unreachable!("validated: dist, from_forecast, from_estimate or process"),
            };
            let d = &crate::forecasting::resolve_kde_data(
                model,
                opts.base_dir.as_deref(),
                d,
                &mut data_warnings,
            )
            .map_err(|e| SimError::Unsupported(format!("assumption '{name}': {e}")))?;
            let dist = if d.params().iter().all(|(_, p)| p.as_number().is_some()) {
                Some(Dist::from_model(d, a.truncate.as_ref()).map_err(|e| {
                    SimError::Invalid(vec![Diagnostic {
                        severity: Severity::Error,
                        code: "E005",
                        path: format!("assumptions.{name}.dist"),
                        message: e.to_string(),
                    }])
                })?)
            } else {
                None
            };
            sampled.push(Sampled {
                name: name.clone(),
                node,
                source: UniformSource {
                    method: sampling,
                    seed,
                    stream: stream_id(name),
                    dimension: dim as u32,
                    total,
                },
                dist,
                model_dist: Some(d.clone()),
                truncate: a.truncate.clone(),
                per_period: a.per_period && model.timeline.is_some(),
                empirical: None,
                process: None,
            });
        }
        let (correlator, period_correlator) = match &model.correlations {
            Some(c) => {
                let names: Vec<String> = sampled.iter().map(|s| s.name.clone()).collect();
                let per = |n: &str| sampled.iter().any(|s| s.name == n && s.per_period);
                let (mut once, mut each) = (Vec::new(), Vec::new());
                for pair in &c.pairs {
                    let (a, b) = (&pair.0, &pair.1);
                    match (per(a), per(b)) {
                        (false, false) => once.push(pair.clone()),
                        (true, true) => each.push(pair.clone()),
                        (pa, _) => {
                            let (p, o) = if pa { (a, b) } else { (b, a) };
                            return Err(SimError::Unsupported(format!(
                                "'{p}' is per-period and '{o}' is drawn once per trial; only assumptions of the same kind can be correlated"
                            )));
                        }
                    }
                }
                let build = |pairs| {
                    Correlator::new(
                        &eightball_model::Correlations { pairs, ..c.clone() },
                        &names,
                    )
                    .map_err(SimError::Unsupported)
                };
                (build(once)?, build(each)?)
            }
            None => (None, None),
        };
        let mut decisions = BTreeMap::new();
        for (name, d) in &model.decisions {
            let v = opts
                .decisions
                .get(name)
                .copied()
                .unwrap_or_else(|| default_decision_value(d));
            decisions.insert(name.clone(), v);
        }
        for k in opts.decisions.keys() {
            if !model.decisions.contains_key(k) {
                return Err(SimError::Unsupported(format!(
                    "unknown decision variable '{k}'"
                )));
            }
        }
        let outputs: Vec<(String, usize)> = model
            .outputs
            .keys()
            .map(|n| (n.clone(), program.index_of(n).expect("output node")))
            .collect();
        let by_node = sampled
            .iter()
            .enumerate()
            .map(|(i, s)| (s.node, i))
            .collect();
        let keep: Vec<usize> = outputs
            .iter()
            .map(|(_, i)| *i)
            .chain(sampled.iter().map(|s| s.node))
            .collect();
        Ok(Plan {
            model,
            free_after: free_after(&program, &keep),
            program,
            sampled,
            correlator,
            period_correlator,
            decisions,
            outputs,
            seed,
            by_node,
            notes,
            forecasts: forecast_summaries,
            snapshot_warnings: snapshot_warnings
                .into_iter()
                .chain(crate::forecasting::alignment_warnings(
                    model,
                    opts.base_dir.as_deref(),
                ))
                .map(|d| format!("{}: {}", d.path, d.message))
                .chain(data_warnings)
                .collect(),
        })
    }

    fn run_block(&self, start: u64, len: usize) -> BlockOut {
        let mut u: Vec<Vec<f64>> = self
            .sampled
            .iter()
            .map(|s| {
                let mut v = vec![0.0; len];
                s.source.fill(start, &mut v);
                v
            })
            .collect();
        if let Some(c) = &self.correlator {
            c.apply(self.seed, start, &mut u);
        }
        self.evaluate(&u, start, len)
    }

    /// Evaluate the model for one block (trials `start..start + len`) given each sampled
    /// assumption's uniforms. Multi-period models run before / inside / after the period loop.
    pub(crate) fn evaluate(&self, u: &[Vec<f64>], start: u64, len: usize) -> BlockOut {
        let p = &self.program;
        let mut env: Vec<Val> = vec![Val::Const(f64::NAN); p.nodes.len()];
        let mut unconverged = vec![0; p.cycles.len()];
        for (pos, &i) in p.order.iter().enumerate() {
            if p.nodes[i].phase == Phase::Pre {
                match p.cycle_of[i] {
                    // Compile keeps cycles in the Pre phase, members contiguous in `order`.
                    Some(c) if p.cycles[c][0] == i => {
                        unconverged[c] = p.iterate_cycle(c, &mut env, len);
                    }
                    Some(_) => {}
                    None => env[i] = self.eval_node(i, &env, u, start, len, Ctx::default()),
                }
            }
            for &j in self.free_after.get(pos).into_iter().flatten() {
                env[j] = Val::Const(f64::NAN);
            }
        }
        let mut period_outputs: Vec<Option<Vec<f64>>> = vec![None; self.outputs.len()];
        if p.has_periodic() {
            let periods = p.periods;
            let periodic: Vec<usize> = p
                .order
                .iter()
                .copied()
                .filter(|&i| p.nodes[i].phase == Phase::Periodic)
                .collect();
            let mut mats: Vec<Vec<f64>> =
                periodic.iter().map(|_| vec![0.0; len * periods]).collect();
            let mut prev = env.clone();
            // Per-period assumptions draw fresh uniforms each period from their own stream,
            // correlated within the period when the model asks for it.
            let fresh: Vec<usize> = (0..self.sampled.len())
                .filter(|&k| self.sampled[k].per_period)
                .collect();
            let mut cur: Vec<Vec<f64>> = if fresh.is_empty() {
                Vec::new()
            } else {
                u.to_vec()
            };
            for t in 0..periods {
                let ut: &[Vec<f64>] = if fresh.is_empty() {
                    u
                } else {
                    for &k in &fresh {
                        let s = &self.sampled[k];
                        UniformSource {
                            stream: stream_id(&format!("{}@{}", s.name, t)),
                            dimension: s.source.dimension + (t * self.sampled.len()) as u32,
                            ..s.source
                        }
                        .fill(start, &mut cur[k]);
                    }
                    if let Some(c) = &self.period_correlator {
                        // A distinct seed per period, so rank pairings do not repeat.
                        let seed = eightball_stats::rng::mix64(self.seed ^ (t as u64 + 1));
                        c.apply(seed, start, &mut cur);
                    }
                    &cur
                };
                for (slot, &i) in periodic.iter().enumerate() {
                    let ctx = Ctx {
                        period: t,
                        prev: (t > 0).then_some(prev.as_slice()),
                    };
                    let v = self.eval_node(i, &env, ut, start, len, ctx);
                    for (trial, x) in v.to_trials(len).into_iter().enumerate() {
                        mats[slot][trial * periods + t] = x;
                    }
                    env[i] = v;
                }
                for &i in &periodic {
                    prev[i] = env[i].clone();
                }
            }
            for (slot, &i) in periodic.iter().enumerate() {
                env[i] = Val::Matrix {
                    periods,
                    data: std::sync::Arc::new(std::mem::take(&mut mats[slot])),
                };
            }
            for &i in &p.order {
                if p.nodes[i].phase == Phase::Post {
                    env[i] = self.eval_node(i, &env, u, start, len, Ctx::default());
                }
            }
            for (k, (_, i)) in self.outputs.iter().enumerate() {
                if let Val::Matrix { data, .. } = &env[*i] {
                    period_outputs[k] = Some(data.as_ref().clone());
                }
            }
        }
        BlockOut {
            outputs: self
                .outputs
                .iter()
                .map(|(_, i)| env[*i].to_trials(len))
                .collect(),
            period_outputs,
            texts: self
                .outputs
                .iter()
                .map(|(_, i)| matches!(env[*i], Val::Text { .. }).then(|| env[*i].clone()))
                .collect(),
            assumptions: self
                .sampled
                .iter()
                .map(|s| per_trial_mean(&env[s.node], len))
                .collect(),
            unconverged,
        }
    }

    /// Value of node `i` for one block (and period, inside the loop).
    fn eval_node(
        &self,
        i: usize,
        env: &[Val],
        u: &[Vec<f64>],
        start: u64,
        len: usize,
        ctx: Ctx,
    ) -> Val {
        let p = &self.program;
        let node = &p.nodes[i];
        match &node.def {
            Def::Const(v) => v.clone(),
            Def::Decision => Val::Const(self.decisions[&node.name]),
            Def::Formula(e) => p.eval_at(e, env, len, ctx),
            Def::ForecastAssumption => {
                let k = self.by_node[&i];
                let sample = self.sampled[k].empirical.as_ref().expect("forecast sample");
                Val::Trials(
                    u[k].iter()
                        .map(|&x| crate::forecasting::quantile(sample, x))
                        .collect(),
                )
            }
            Def::Assumption { params } => {
                let k = self.by_node[&i];
                let s = &self.sampled[k];
                // Per-period assumptions: `evaluate` supplies this period's uniforms in `u`.
                let uk: &[f64] = &u[k];
                if let Some(proc) = &s.process {
                    return self.process_step(i, k, proc, params, env, uk, start, len, ctx);
                }
                match &s.dist {
                    Some(d) => Val::Trials(uk.iter().map(|&x| d.ppf(x)).collect()),
                    None => {
                        // Parameters are expressions: evaluate them, then build per trial.
                        let model_dist = s.model_dist.as_ref().expect("distribution");
                        let lits = model_dist.params();
                        let vals: Vec<Val> = params
                            .iter()
                            .zip(&lits)
                            .map(|(e, (_, lit))| match e {
                                Some(e) => p.eval_at(e, env, len, ctx),
                                None => Val::Const(lit.as_number().unwrap_or(f64::NAN)),
                            })
                            .collect();
                        // Expressions that are constant for the block (e.g. another input): build once.
                        if vals.iter().all(|v| matches!(v, Val::Const(_))) {
                            let consts: Vec<f64> = vals.iter().map(|v| v.at(0)).collect();
                            return match Dist::with_params(model_dist, &consts, s.truncate.as_ref())
                            {
                                Ok(d) => Val::Trials(uk.iter().map(|&x| d.ppf(x)).collect()),
                                Err(_) => Val::Trials(vec![f64::NAN; len]),
                            };
                        }
                        let mut buf = vec![0.0; vals.len()];
                        Val::Trials(
                            (0..len)
                                .map(|t| {
                                    for (b, v) in buf.iter_mut().zip(&vals) {
                                        *b = v.at(t);
                                    }
                                    Dist::with_params(model_dist, &buf, s.truncate.as_ref())
                                        .map_or(f64::NAN, |d| d.ppf(uk[t]))
                                })
                                .collect(),
                        )
                    }
                }
            }
        }
    }
}

impl Plan<'_> {
    /// One period of a process assumption: step every trial from its previous value (or
    /// `start` in the first period) with the shock `uk`.
    #[allow(clippy::too_many_arguments)]
    fn process_step(
        &self,
        i: usize,
        k: usize,
        proc: &eightball_model::Process,
        params: &[Option<eightball_formula::Expr>],
        env: &[Val],
        uk: &[f64],
        start: u64,
        len: usize,
        ctx: Ctx,
    ) -> Val {
        use crate::correlate::norm_ppf;
        use eightball_model::Process;
        let p = &self.program;
        let vals: Vec<Val> = params
            .iter()
            .zip(proc.params())
            .map(|(e, (_, lit))| match e {
                Some(e) => p.eval_at(e, env, len, ctx),
                None => Val::Const(lit.as_number().unwrap_or(f64::NAN)),
            })
            .collect();
        let prev = ctx.prev.map(|pr| &pr[i]);
        // Jump counts and sizes: independent Monte Carlo streams per period.
        let jumps = matches!(proc, Process::JumpDiffusion { .. }).then(|| {
            let src = UniformSource {
                method: Sampling::MonteCarlo,
                stream: stream_id(&format!("{}@{}/jumps", self.sampled[k].name, ctx.period)),
                ..self.sampled[k].source
            };
            let (mut n, mut size) = (vec![0.0; len], vec![0.0; len]);
            src.fill(start, &mut n);
            UniformSource {
                dimension: src.dimension + 1,
                stream: stream_id(&format!(
                    "{}@{}/jump_sizes",
                    self.sampled[k].name, ctx.period
                )),
                ..src
            }
            .fill(start, &mut size);
            (n, size)
        });
        Val::Trials(
            (0..len)
                .map(|t| {
                    let a = |j: usize| vals[j].at(t);
                    let x = prev.map_or_else(|| a(0), |v| v.at(t));
                    let z = norm_ppf(uk[t]);
                    // Expressions can produce what validation refuses as literals.
                    if prev.is_none() && x <= 0.0 && !matches!(proc, Process::MeanReverting { .. })
                    {
                        return f64::NAN;
                    }
                    match proc {
                        Process::Gbm { .. } => {
                            let s = a(2);
                            if s < 0.0 {
                                return f64::NAN;
                            }
                            x * (a(1) - s * s / 2.0 + s * z).exp()
                        }
                        Process::MeanReverting { .. } => {
                            let (mean, speed, s) = (a(1), a(2), a(3));
                            if !(speed > 0.0) || s < 0.0 {
                                return f64::NAN;
                            }
                            let e = (-speed).exp();
                            mean + (x - mean) * e + s * ((1.0 - e * e) / (2.0 * speed)).sqrt() * z
                        }
                        Process::JumpDiffusion { .. } => {
                            let (mu, s, rate, jm, js) = (a(1), a(2), a(3), a(4), a(5));
                            if s < 0.0 || js < 0.0 {
                                return f64::NAN;
                            }
                            let (un, us) = jumps.as_ref().expect("jump uniforms");
                            let n = poisson_ppf(rate, un[t]);
                            let jump = n * jm + n.sqrt() * js * norm_ppf(us[t]);
                            let comp = rate * ((jm + js * js / 2.0).exp() - 1.0);
                            x * (mu - s * s / 2.0 - comp + s * z + jump).exp()
                        }
                    }
                })
                .collect(),
        )
    }
}

/// Smallest n with P(N ≤ n) ≥ u for N ~ Poisson(rate); NaN for an invalid rate.
fn poisson_ppf(rate: f64, u: f64) -> f64 {
    if !(rate >= 0.0) || !rate.is_finite() {
        return f64::NAN;
    }
    if rate > 50.0 {
        // Summing from 0 underflows (e^−rate) for large rates; use the continuity-corrected
        // normal approximation, accurate at these rates.
        return (rate + rate.sqrt() * crate::correlate::norm_ppf(u) + 0.5)
            .floor()
            .max(0.0);
    }
    let (mut n, mut p) = (0.0, (-rate).exp());
    let mut cdf = p;
    while u > cdf && n < 10_000.0 {
        n += 1.0;
        p *= rate / n;
        cdf += p;
    }
    n
}

/// Per-trial value used for sensitivity: per-period nodes contribute their mean over periods.
fn per_trial_mean(v: &Val, len: usize) -> Vec<f64> {
    match v {
        Val::Matrix { periods, data } => (0..len)
            .map(|t| data[t * periods..(t + 1) * periods].iter().sum::<f64>() / *periods as f64)
            .collect(),
        other => other.to_trials(len),
    }
}

/// Histogram for charts. The range defaults to the 0.5th–99.5th percentiles (Crystal Ball also
/// hides extreme values from the chart); values outside are counted in `below` / `above`.
#[derive(Debug, Clone, Serialize)]
pub struct Histogram {
    pub edges: Vec<f64>,
    pub counts: Vec<u64>,
    pub below: u64,
    pub above: u64,
    pub total: u64,
}

pub fn histogram(values: &[f64], bins: usize, range: Option<(f64, f64)>) -> Histogram {
    let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    sorted.sort_unstable_by(f64::total_cmp);
    let total = sorted.len() as u64;
    let bins = bins.max(1);
    if sorted.is_empty() {
        return Histogram {
            edges: vec![],
            counts: vec![],
            below: 0,
            above: 0,
            total,
        };
    }
    let (mut lo, mut hi) =
        range.unwrap_or_else(|| (percentile(&sorted, 0.005), percentile(&sorted, 0.995)));
    let discrete = sorted.iter().all(|v| v.fract() == 0.0) && hi - lo <= bins as f64;
    if discrete {
        // One bar per integer value.
        lo -= 0.5;
        hi += 0.5;
    }
    if !(hi > lo) {
        lo -= 0.5;
        hi += 0.5;
    }
    let nb = if discrete {
        (hi - lo).round().max(1.0) as usize
    } else {
        bins
    };
    let w = (hi - lo) / nb as f64;
    let mut counts = vec![0u64; nb];
    let (mut below, mut above) = (0, 0);
    for &v in &sorted {
        if v < lo {
            below += 1;
        } else if v > hi {
            above += 1;
        } else {
            counts[(((v - lo) / w) as usize).min(nb - 1)] += 1;
        }
    }
    Histogram {
        edges: (0..=nb).map(|i| lo + w * i as f64).collect(),
        counts,
        below,
        above,
        total,
    }
}

fn period_stats(rows: &[f64], periods: usize, model: &Model) -> Vec<PeriodStats> {
    let n = rows.len() / periods;
    (0..periods)
        .map(|t| {
            let mut col: Vec<f64> = (0..n).map(|r| rows[r * periods + t]).collect();
            sort_finite(&mut col);
            let s = Summary::from_sorted(&col);
            let q = |p: f64| {
                if col.is_empty() {
                    f64::NAN
                } else {
                    percentile(&col, p)
                }
            };
            PeriodStats {
                label: model
                    .timeline
                    .as_ref()
                    .map_or_else(|| (t + 1).to_string(), |tl| tl.label(t)),
                mean: s.as_ref().map_or(f64::NAN, |s| s.mean),
                std: s.as_ref().map_or(f64::NAN, |s| s.std),
                p5: q(0.05),
                p50: q(0.5),
                p95: q(0.95),
            }
        })
        .collect()
}

fn hash_values(v: &[f64]) -> String {
    let mut h = Sha256::new();
    for x in v {
        h.update(x.to_le_bytes());
    }
    hex::encode(h.finalize())
}

/// Run a simulation.
pub fn run(model: &Model, opts: &RunOptions) -> Result<SimResult, SimError> {
    let started = Instant::now();
    let started_at = now_ms();
    let plan = Plan::new(model, opts)?;
    let total = opts.trials.unwrap_or(model.settings.trials);
    if total == 0 {
        return Err(SimError::Unsupported("trials must be >= 1".into()));
    }
    let precision = model.settings.precision.as_ref();
    let block = if precision.is_some() {
        PRECISION_BLOCK
    } else {
        BLOCK
    };
    let z = precision.map(|p| analysis::z_for(p.confidence));

    let mut outputs: Vec<Vec<f64>> = vec![Vec::new(); plan.outputs.len()];
    let mut assumptions: Vec<Vec<f64>> = vec![Vec::new(); plan.sampled.len()];
    let mut period_values: Vec<Option<Vec<f64>>> = vec![None; plan.outputs.len()];
    let mut texts: Vec<Option<TextColumn>> = (0..plan.outputs.len()).map(|_| None).collect();
    let mut unconverged = vec![0usize; plan.program.cycles.len()];
    let mut done: u64 = 0;
    let mut stop = StopReason::TrialsReached;

    let mut round_blocks = 1usize;

    'outer: while done < total {
        if opts.cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            stop = StopReason::Cancelled;
            break;
        }
        let starts: Vec<(u64, usize)> = (0..round_blocks)
            .map(|b| done + (b * block) as u64)
            .take_while(|&s| s < total)
            .map(|s| (s, ((total - s) as usize).min(block)))
            .collect();
        let blocks: Vec<BlockOut> = starts
            .par_iter()
            .map(|&(s, len)| plan.run_block(s, len))
            .collect();
        for (b, (_, len)) in blocks.into_iter().zip(&starts) {
            for (dst, src) in outputs.iter_mut().zip(b.outputs) {
                dst.extend(src);
            }
            for (dst, src) in assumptions.iter_mut().zip(b.assumptions) {
                dst.extend(src);
            }
            for (dst, src) in unconverged.iter_mut().zip(b.unconverged) {
                *dst += src;
            }
            for (dst, src) in period_values.iter_mut().zip(b.period_outputs) {
                if let Some(src) = src {
                    dst.get_or_insert_with(Vec::new).extend(src);
                }
            }
            for (dst, src) in texts.iter_mut().zip(&b.texts) {
                if let Some(src) = src {
                    dst.get_or_insert_with(TextColumn::default)
                        .extend(src, *len);
                }
            }
            done += *len as u64;
            if let (Some(p), Some(z)) = (precision, z)
                && done < total
                && precision_reached(&plan, &outputs, p, z)
            {
                stop = StopReason::PrecisionReached;
                break 'outer;
            }
        }
        if let Some(cb) = opts.progress {
            cb(
                Progress {
                    trials_done: done,
                    trials_total: total,
                },
                &outputs,
            );
        }
        // Start small so live charts update early; results do not depend on round layout.
        round_blocks = (round_blocks * 2).min(ROUND_BLOCKS);
    }

    let mut warnings = plan.snapshot_warnings.clone();
    if [&plan.correlator, &plan.period_correlator]
        .into_iter()
        .flatten()
        .any(|c| c.repaired)
    {
        warnings.push("the correlation matrix was not consistent (not positive definite) and was adjusted to the nearest valid matrix".into());
    }
    let it = &plan.program.iteration;
    for (members, &n) in plan.program.cycles.iter().zip(&unconverged) {
        if n > 0 {
            warnings.push(format!(
                "circular reference among {}: {n} of {done} trial(s) did not converge within {} iterations (max change {}); they keep the last iteration's values",
                plan.program.cycle_names(members),
                it.max_iterations,
                it.max_change
            ));
        }
    }
    let assumption_results: Vec<AssumptionResult> = plan
        .sampled
        .iter()
        .zip(assumptions)
        .map(|(s, values)| {
            let mut sorted = values.clone();
            sort_finite(&mut sorted);
            AssumptionResult {
                name: s.name.clone(),
                summary: Summary::from_sorted(&sorted),
                values,
            }
        })
        .collect();
    let ranked: Vec<analysis::Ranked> = assumption_results
        .par_iter()
        .map(|a| {
            analysis::Ranked::new(
                a.name.clone(),
                &a.values[..a.values.len().min(SENSITIVITY_MAX_TRIALS)],
            )
        })
        .collect();
    let output_results: Vec<(OutputResult, String)> = plan
        .outputs
        .iter()
        .zip(outputs)
        .zip(period_values)
        .zip(texts)
        .map(|((((name, _), values), per_period), text)| {
            let spec = &model.outputs[name];
            if let Some(text) = text {
                let (text, invalid, sha) = text.finish();
                if invalid > 0 {
                    warnings.push(format!("output '{name}': {invalid} trial(s) produced an error and were excluded from the frequencies"));
                }
                return (OutputResult {
                    name: name.clone(),
                    label: spec.label.clone(),
                    summary: None,
                    percentiles: vec![],
                    certainty: None,
                    capability: None,
                    risk: None,
                    sensitivity: vec![],
                    invalid_trials: invalid,
                    periods: None,
                    text: Some(text),
                    values: vec![],
                }, sha);
            }
            let mut sorted = values.clone();
            let invalid = sort_finite(&mut sorted);
            if invalid > 0 {
                warnings.push(format!("output '{name}': {invalid} trial(s) produced NaN and were excluded from statistics"));
            }
            let infinite = sorted.iter().filter(|v| v.is_infinite()).count();
            if infinite > 0 {
                warnings.push(format!("output '{name}': {infinite} trial(s) were infinite; statistics that average over them (mean, CVaR) are infinite"));
            }
            let summary = Summary::from_sorted(&sorted);
            let percentiles = if sorted.is_empty() {
                vec![]
            } else {
                PERCENTILES.iter().copied().map(|p| (p, percentile(&sorted, p))).collect()
            };
            let out = OutputResult {
                name: name.clone(),
                label: spec.label.clone(),
                certainty: spec.certainty.as_ref().map(|b| CertaintyRange {
                    min: b.min,
                    max: b.max,
                    certainty: certainty(&sorted, b.min, b.max),
                }),
                risk: spec.risk.as_ref().map(|r| {
                    let upper = r.tail == eightball_model::Tail::Upper;
                    let (var, cvar) = tail_risk(&sorted, r.confidence, upper);
                    RiskResult {
                        confidence: r.confidence,
                        tail: r.tail,
                        var,
                        cvar,
                        max_drawdown: per_period
                            .as_deref()
                            .and_then(|m| drawdown(m, plan.program.periods)),
                    }
                }),
                capability: match (&spec.spec, &summary) {
                    (Some(sp), Some(s)) => Some(analysis::capability(&sorted, s, sp)),
                    _ => None,
                },
                sensitivity: analysis::sensitivity(&analysis::Ranked::new(name.clone(), &values[..values.len().min(SENSITIVITY_MAX_TRIALS)]), &ranked),
                summary,
                percentiles,
                invalid_trials: invalid,
                periods: per_period.map(|m| period_stats(&m, plan.program.periods, model)),
                text: None,
                values,
            };
            let sha = hash_values(&out.values);
            (out, sha)
        })
        .collect();
    let (output_results, output_hashes): (Vec<OutputResult>, Vec<String>) =
        output_results.into_iter().unzip();

    let receipt = Receipt {
        run_id: {
            let h = Sha256::digest(format!(
                "{}:{}:{started_at}",
                content_hash(plan.model),
                plan.seed
            ));
            hex::encode(&h[..8])
        },
        model_sha256: content_hash(plan.model),
        engine: "8ball",
        engine_version: ENGINE_VERSION,
        platform: format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
        rng: "philox4x32-10",
        seed: plan.seed,
        sampling: opts.sampling.unwrap_or(model.settings.sampling),
        lhs_block: LHS_BLOCK,
        block_size: block,
        sensitivity_trials: done.min(SENSITIVITY_MAX_TRIALS as u64),
        trials_requested: total,
        trials_run: done,
        stop_reason: stop,
        decisions: plan.decisions.clone(),
        started_at_unix_ms: started_at,
        duration_ms: started.elapsed().as_millis(),
        outputs_sha256: output_results
            .iter()
            .zip(output_hashes)
            .map(|(o, h)| (o.name.clone(), h))
            .collect(),
        scenario: None,
    };
    Ok(SimResult {
        receipt,
        outputs: output_results,
        assumptions: assumption_results,
        warnings,
        notes: plan.notes.clone(),
        forecasts: plan.forecasts.clone(),
        attribution: snapshot::attributions(model, opts.base_dir.as_deref()),
    })
}

/// Run scenario `name` of the model: its model (returned) is the base model with the scenario's
/// overrides written in, and the receipt names the scenario.
pub fn run_scenario(
    model: &Model,
    name: &str,
    opts: &RunOptions,
) -> Result<(Model, SimResult), SimError> {
    let m = eightball_model::scenario::apply(model, name).map_err(SimError::Invalid)?;
    let mut r = run(&m, opts)?;
    r.receipt.scenario = Some(name.to_string());
    Ok((m, r))
}

fn precision_reached(
    plan: &Plan,
    outputs: &[Vec<f64>],
    p: &eightball_model::Precision,
    z: f64,
) -> bool {
    p.targets.iter().all(|t| {
        let Some(k) = plan.outputs.iter().position(|(n, _)| *n == t.output) else {
            return true;
        };
        let mut sorted = outputs[k].clone();
        sort_finite(&mut sorted);
        match Summary::from_sorted(&sorted) {
            Some(s) if sorted.len() > 1 => analysis::precision_met(&sorted, &s, t, z),
            _ => false,
        }
    })
}
