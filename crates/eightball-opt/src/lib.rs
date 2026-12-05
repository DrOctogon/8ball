//! # eightball-opt
//!
//! Optimization under uncertainty (Crystal Ball OptQuest parity): pick decision values that
//! optimize statistics of simulated outputs, subject to deterministic constraints and chance
//! constraints ("requirements"). Every candidate is simulated with the same random numbers
//! (common random numbers), so differences between candidates come from the decisions, not
//! sampling noise.
//!
//! Algorithms: CMA-ES (single objective; optionally several islands in lockstep), NSGA-II (several objectives → Pareto front), Bayesian
//! optimization (Gaussian process + expected improvement, for expensive models), and full
//! enumeration when every decision is discrete and the grid fits the budget. [`frontier`] sweeps
//! the trade-off between two objectives (epsilon-constraint).

pub mod algo;
pub mod eval;
pub mod frontier;
pub mod space;
pub mod tools;
pub mod tree;
pub mod voi;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use eightball_model::{Algorithm, Model};
use rayon::prelude::*;
use serde::Serialize;

pub use eval::Candidate;
pub use frontier::{
    Frontier, FrontierPoint, FrontierProgress, FrontierProgressFn, frontier, frontier_with_progress,
};
pub use space::Space;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    CmaEs,
    Nsga2,
    Bayes,
    /// Every combination of discrete decisions.
    Grid,
}

pub type ProgressFn<'a> = dyn Fn(&Candidate, usize, usize) + Sync + 'a;

#[derive(Default)]
pub struct OptOptions<'a> {
    pub seed: Option<u64>,
    /// Trials per candidate (default: the optimize section, else adaptive).
    pub trials: Option<u64>,
    /// Total simulated candidates (shared by all islands).
    pub max_candidates: Option<u64>,
    pub algorithm: Option<Algorithm>,
    /// CMA-ES islands (default: the optimize section, else 1).
    pub islands: Option<u64>,
    pub base_dir: Option<std::path::PathBuf>,
    pub cancel: Option<&'a AtomicBool>,
    /// Called after every evaluated candidate with (candidate, evaluated, budget).
    pub progress: Option<&'a ProgressFn<'a>>,
}

#[derive(Debug, thiserror::Error)]
pub enum OptError {
    #[error("model has errors")]
    Invalid(Vec<eightball_model::Diagnostic>),
    #[error("{0}")]
    Setup(String),
}

#[derive(Debug, Clone, Serialize)]
pub struct OptResult {
    pub method: Method,
    pub seed: u64,
    pub trials_per_candidate: u64,
    /// Candidates simulated during the search (re-evaluations are extra rows).
    pub evaluations: usize,
    pub budget: usize,
    /// Every simulated candidate, in evaluation order.
    pub candidates: Vec<Candidate>,
    /// Index of the best feasible candidate (single objective).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub best: Option<usize>,
    /// Indices of the Pareto-optimal feasible candidates (several objectives).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pareto: Vec<usize>,
    pub cancelled: bool,
    pub warnings: Vec<String>,
}

impl OptResult {
    pub fn best_candidate(&self) -> Option<&Candidate> {
        self.best.map(|i| &self.candidates[i])
    }
}

struct Driver<'e, 'm> {
    ev: &'e eval::Evaluator<'m>,
    space: &'e Space,
    trials: u64,
    budget: usize,
    proposals: usize,
    log: Vec<Candidate>,
    fits: Vec<algo::Fit>,
    cache: HashMap<String, usize>,
    cancel: Option<&'e AtomicBool>,
    progress: Option<&'e ProgressFn<'e>>,
    cancelled: bool,
    n_obj: usize,
}

fn key(d: &std::collections::BTreeMap<String, f64>) -> String {
    d.values()
        .map(|v| format!("{v:.12e}"))
        .collect::<Vec<_>>()
        .join(",")
}

impl Driver<'_, '_> {
    fn fit_of(&self, c: &Candidate) -> algo::Fit {
        let viol = if c.error.is_some() || c.objectives.iter().any(|v| !v.is_finite()) {
            f64::INFINITY
        } else {
            c.total_violation()
        };
        algo::Fit {
            obj: self.ev.minimized(c),
            viol,
        }
    }
}

impl algo::Oracle for Driver<'_, '_> {
    fn eval(&mut self, points: &[Vec<f64>]) -> Option<Vec<algo::Fit>> {
        if self.cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            self.cancelled = true;
            return None;
        }
        self.proposals += points.len();
        if self.log.len() >= self.budget || self.proposals > 50 * self.budget.max(1) {
            return None;
        }
        let decoded: Vec<_> = points.iter().map(|p| self.space.decode(p)).collect();
        // New, distinct points within the budget.
        let mut fresh: Vec<usize> = vec![];
        let mut seen = std::collections::HashSet::new();
        for (i, d) in decoded.iter().enumerate() {
            let k = key(d);
            if !self.cache.contains_key(&k)
                && seen.insert(k)
                && self.log.len() + fresh.len() < self.budget
            {
                fresh.push(i);
            }
        }
        let new: Vec<Candidate> = fresh
            .par_iter()
            .map(|&i| self.ev.evaluate(decoded[i].clone(), self.trials))
            .collect();
        for mut c in new {
            c.id = self.log.len() + 1;
            self.cache.insert(key(&c.decisions), self.log.len());
            self.fits.push(self.fit_of(&c));
            if let Some(p) = self.progress {
                p(&c, self.log.len() + 1, self.budget);
            }
            self.log.push(c);
        }
        // Points that fell outside the budget are reported as infeasible.
        Some(
            decoded
                .iter()
                .map(|d| match self.cache.get(&key(d)) {
                    Some(&i) => self.fits[i].clone(),
                    None => algo::Fit {
                        obj: vec![f64::INFINITY; self.n_obj],
                        viol: f64::INFINITY,
                    },
                })
                .collect(),
        )
    }
}

/// Optimize the model's decisions.
pub fn optimize(model: &Model, opts: &OptOptions) -> Result<OptResult, OptError> {
    let diags = eightball_model::validate(model);
    if diags
        .iter()
        .any(|d| d.severity == eightball_model::Severity::Error)
    {
        return Err(OptError::Invalid(diags));
    }
    let opt = model
        .optimize
        .as_ref()
        .ok_or_else(|| OptError::Setup("the model has no 'optimize' section".into()))?;
    let program = eightball_formula::Program::compile(model).map_err(OptError::Invalid)?;
    let constraints = eval::compile_constraints(model, &program).map_err(OptError::Setup)?;
    let space = Space::new(model);
    let seed = opts
        .seed
        .or(model.settings.seed)
        .unwrap_or_else(|| eightball_stats::rng::mix64(0x8BA11));
    let adaptive = opts.trials.or(opt.trials_per_candidate).is_none();
    let trials = opts
        .trials
        .or(opt.trials_per_candidate)
        .unwrap_or_else(|| model.settings.trials.clamp(100, 1000));
    let algorithm = opts.algorithm.unwrap_or(opt.algorithm);
    let n_obj = opt.objectives.len();
    let method = match algorithm {
        Algorithm::CmaEs => Method::CmaEs,
        Algorithm::Nsga2 => Method::Nsga2,
        Algorithm::Bayes => Method::Bayes,
        Algorithm::Auto => {
            let default_budget = if n_obj > 1 { 1000 } else { 300 };
            let budget = opts
                .max_candidates
                .or(opt.max_candidates)
                .unwrap_or(default_budget);
            match space.grid_size() {
                Some(g) if g <= budget => Method::Grid,
                _ if n_obj > 1 => Method::Nsga2,
                _ => Method::CmaEs,
            }
        }
    };
    let budget = opts
        .max_candidates
        .or(opt.max_candidates)
        .unwrap_or(match method {
            Method::Bayes => 60,
            Method::Nsga2 => 1000,
            Method::Grid => space.grid_size().unwrap_or(1000),
            Method::CmaEs => 300,
        }) as usize;
    let islands = opts.islands.or(opt.islands).unwrap_or(1);
    if islands == 0 {
        return Err(OptError::Setup("islands must be >= 1".into()));
    }
    let mut warnings = vec![];
    if islands > 1 && method != Method::CmaEs {
        warnings.push(format!(
            "islands apply to CMA-ES only; ignored by {}",
            match method {
                Method::Nsga2 => "nsga2",
                Method::Bayes => "bayes",
                _ => "grid search",
            }
        ));
    }
    if n_obj > 1 && method != Method::Nsga2 && method != Method::Grid {
        warnings.push(format!(
            "{} objectives with a single-objective method: only the first is optimized",
            n_obj
        ));
    }
    let ev = eval::Evaluator {
        model,
        program,
        constraints,
        seed,
        base_dir: opts.base_dir.clone(),
        forecasts: eightball_sim::forecasting::ForecastCache::new(seed),
    };
    let mut driver = Driver {
        ev: &ev,
        space: &space,
        trials,
        budget: budget.max(1),
        proposals: 0,
        log: vec![],
        fits: vec![],
        cache: HashMap::new(),
        cancel: opts.cancel,
        progress: opts.progress,
        cancelled: false,
        n_obj,
    };
    let mut rng = algo::Rng::new(seed, "optimize");
    let x0 = space.initial();
    match method {
        Method::Grid => {
            let g = space.grid_size().unwrap_or(0).min(budget as u64);
            let pts: Vec<Vec<f64>> = (0..g).map(|k| space.grid_point(k)).collect();
            for chunk in pts.chunks(64) {
                if algo::Oracle::eval(&mut driver, chunk).is_none() {
                    break;
                }
            }
        }
        Method::CmaEs if islands > 1 => algo::cma_islands(&mut driver, &x0, seed, islands as usize),
        Method::CmaEs => algo::cma_es(&mut driver, &x0, &mut rng),
        Method::Nsga2 => algo::nsga2(&mut driver, &x0, &mut rng),
        Method::Bayes => algo::bayes(&mut driver, &x0, &mut rng),
    }
    if driver.log.is_empty() {
        return Err(OptError::Setup("no candidate could be evaluated".into()));
    }
    let evaluations = driver.log.len();
    let cancelled = driver.cancelled;
    let Driver {
        mut log, mut fits, ..
    } = driver;
    if let Some(e) = log.iter().find_map(|c| c.error.clone()) {
        if log.iter().all(|c| c.error.is_some()) {
            return Err(OptError::Setup(e));
        }
        warnings.push(format!("some candidates failed to simulate, e.g.: {e}"));
    }

    // Adaptive refinement: re-simulate the leading candidates with more trials and choose among
    // them, so the winner is not an artifact of sampling noise.
    let leaders: Vec<usize> = if n_obj > 1 {
        algo::pareto(&fits)
    } else {
        let mut idx: Vec<usize> = (0..fits.len()).filter(|&i| fits[i].feasible()).collect();
        idx.sort_by(|&a, &b| fits[a].obj[0].total_cmp(&fits[b].obj[0]));
        idx.truncate(5);
        idx
    };
    if adaptive && !cancelled && !leaders.is_empty() {
        let more = (trials * 5).min(20_000);
        let refined: Vec<Candidate> = leaders
            .iter()
            .take(20)
            .collect::<Vec<_>>()
            .par_iter()
            .map(|&&i| {
                let mut c = ev.evaluate(log[i].decisions.clone(), more);
                c.refined = true;
                c
            })
            .collect();
        for mut c in refined {
            c.id = log.len() + 1;
            let fit = {
                let viol = if c.error.is_some() {
                    f64::INFINITY
                } else {
                    c.total_violation()
                };
                algo::Fit {
                    obj: ev.minimized(&c),
                    viol,
                }
            };
            fits.push(fit);
            log.push(c);
        }
    }
    // Final choice among the most precise evaluations available.
    let pool: Vec<usize> = if log.iter().any(|c| c.refined) {
        (0..log.len()).filter(|&i| log[i].refined).collect()
    } else {
        (0..log.len()).collect()
    };
    let (best, pareto) = if n_obj > 1 {
        let sub: Vec<algo::Fit> = pool.iter().map(|&i| fits[i].clone()).collect();
        (
            None,
            algo::pareto(&sub).into_iter().map(|k| pool[k]).collect(),
        )
    } else {
        let b = pool
            .iter()
            .copied()
            .filter(|&i| fits[i].feasible() && fits[i].obj[0].is_finite())
            .min_by(|&a, &b| fits[a].obj[0].total_cmp(&fits[b].obj[0]));
        (b, vec![])
    };
    if best.is_none() && pareto.is_empty() {
        warnings.push("no feasible solution found; relax the constraints or requirements, or raise max_candidates".into());
    }
    Ok(OptResult {
        method,
        seed,
        trials_per_candidate: trials,
        evaluations,
        budget,
        candidates: log,
        best,
        pareto,
        cancelled,
        warnings,
    })
}

/// The model with the decisions' `initial` values set to `values` (apply a solution).
pub fn apply(model: &Model, values: &std::collections::BTreeMap<String, f64>) -> Model {
    use eightball_model::Decision;
    let mut m = model.clone();
    for (name, d) in m.decisions.iter_mut() {
        let Some(&v) = values.get(name) else { continue };
        match d {
            Decision::Continuous { initial, .. } => *initial = Some(v),
            Decision::Integer { initial, .. } => *initial = Some(v.round() as i64),
            // Discrete/categorical decisions have no `initial`; reorder so the chosen value is first.
            Decision::Discrete { values } => {
                if let Some(k) = values.iter().position(|x| *x == v) {
                    let x = values.remove(k);
                    values.insert(0, x);
                }
            }
            Decision::Categorical { .. } => {}
        }
    }
    m
}
