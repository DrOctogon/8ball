//! Efficient frontier by the epsilon-constraint method: optimize each objective alone to find
//! the range of the second, then optimize the first under evenly spaced bounds on the second.
//!
//! The second objective is the model's second objective or, with one objective, its first
//! requirement's statistic (`ge`/`gt` → maximize, `le`/`lt` → minimize). That requirement is
//! replaced by the swept bound, and its own value is swept too, so the frontier contains the
//! model's current answer. Other requirements and constraints always apply.

use std::collections::BTreeMap;

use eightball_model::{Algorithm, CompareOp, Model, Objective, Requirement};
use serde::Serialize;

use crate::{OptError, OptOptions, eval, optimize};

/// Candidates per optimization (one per point) when the caller sets none.
pub const DEFAULT_CANDIDATES_PER_POINT: u64 = 100;

/// One optimized point of the frontier.
#[derive(Debug, Clone, Serialize)]
pub struct FrontierPoint {
    pub decisions: BTreeMap<String, f64>,
    /// Values of the first and second objective statistics (as reported, not sign-adjusted).
    pub objectives: [f64; 2],
    /// Bound on the second statistic; `None` for the two ends (each objective alone).
    pub bound: Option<f64>,
    pub feasible: bool,
    /// Seed of this point's optimization (derived from the run seed).
    pub seed: u64,
    pub trials: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Frontier {
    pub seed: u64,
    /// The optimized objective and the swept one.
    pub objectives: [Objective; 2],
    /// Feasible, non-dominated points, from the best first objective to the best second.
    pub points: Vec<FrontierPoint>,
    /// Points dropped because no feasible solution was found under their bound.
    pub infeasible: usize,
    /// Points dropped because another point is at least as good on both objectives.
    pub dominated: usize,
}

const NEEDS: &str =
    "frontier needs two objectives, or one objective and a requirement on another statistic";

/// Sweep `points` (≥ 2) bounds on the second objective; `opts.max_candidates` is per point.
pub fn frontier(model: &Model, points: usize, opts: &OptOptions) -> Result<Frontier, OptError> {
    let opt = model
        .optimize
        .as_ref()
        .ok_or_else(|| OptError::Setup("the model has no 'optimize' section".into()))?;
    if points < 2 {
        return Err(OptError::Setup("a frontier needs at least 2 points".into()));
    }
    let mut others = opt.requirements.clone();
    let (first, second, own_bound) = match opt.objectives.as_slice() {
        [a, b] => (a.clone(), b.clone(), None),
        [a] if !others.is_empty() => {
            let q = others.remove(0);
            let s = q.stat_ref();
            let second = match q.op {
                CompareOp::Ge | CompareOp::Gt => Objective::Maximize(s),
                CompareOp::Le | CompareOp::Lt => Objective::Minimize(s),
            };
            (a.clone(), second, Some(q.value))
        }
        _ => return Err(OptError::Setup(NEEDS.into())),
    };
    let seed = opts
        .seed
        .or(model.settings.seed)
        .unwrap_or_else(|| eightball_stats::rng::mix64(0x8BA11));
    let algorithm = match opts.algorithm.unwrap_or(opt.algorithm) {
        Algorithm::Nsga2 => Algorithm::Auto,
        a => a,
    };
    let budget = opts.max_candidates.unwrap_or(DEFAULT_CANDIDATES_PER_POINT);

    // Optimize `objective` (with the second bounded by `bound`), then read both statistics of the
    // chosen decisions from the same simulation.
    let solve = |k: usize, objective: &Objective, bound: Option<f64>| {
        let point_seed =
            eightball_stats::rng::mix64(seed ^ (k as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut sub = model.clone();
        let o = sub.optimize.as_mut().expect("optimize section");
        o.objectives = vec![objective.clone()];
        o.requirements = others.clone();
        if let Some(value) = bound {
            let s = second.stat().clone();
            o.requirements.push(Requirement {
                output: s.output,
                stat: s.stat,
                p: s.p,
                threshold: s.threshold,
                op: match second {
                    Objective::Maximize(_) => CompareOp::Ge,
                    Objective::Minimize(_) => CompareOp::Le,
                },
                value,
            });
        }
        o.algorithm = algorithm;
        let r = optimize(
            &sub,
            &OptOptions {
                seed: Some(point_seed),
                trials: opts.trials,
                max_candidates: Some(budget),
                algorithm: Some(algorithm),
                islands: opts.islands,
                base_dir: opts.base_dir.clone(),
                cancel: opts.cancel,
                progress: opts.progress,
            },
        )?;
        let Some(best) = r.best_candidate() else {
            return Ok(None);
        };
        sub.optimize.as_mut().expect("optimize section").objectives =
            vec![first.clone(), second.clone()];
        let program = eightball_formula::Program::compile(&sub).map_err(OptError::Invalid)?;
        let constraints = eval::compile_constraints(&sub, &program).map_err(OptError::Setup)?;
        let ev = eval::Evaluator {
            model: &sub,
            program,
            constraints,
            seed: point_seed,
            base_dir: opts.base_dir.clone(),
        };
        let c = ev.evaluate(best.decisions.clone(), best.trials);
        Ok::<_, OptError>(Some(FrontierPoint {
            objectives: [c.objectives[0], c.objectives[1]],
            decisions: c.decisions,
            bound,
            feasible: c.feasible,
            seed: point_seed,
            trials: c.trials,
        }))
    };

    let ends = (solve(0, &first, None)?, solve(points - 1, &second, None)?);
    let (Some(best_first), Some(best_second)) = ends else {
        return Err(OptError::Setup(
            "no feasible solution for one of the objectives alone; relax the constraints or requirements, or raise max_candidates".into(),
        ));
    };
    let (lo, hi) = (best_first.objectives[1], best_second.objectives[1]);
    let mut bounds: Vec<f64> = (1..points - 1)
        .map(|k| lo + (hi - lo) * k as f64 / (points - 1) as f64)
        .collect();
    if let Some(b) = own_bound.filter(|b| (lo.min(hi) < *b) && (*b < lo.max(hi))) {
        bounds.push(b);
    }
    let mut all = vec![Some(best_first)];
    for (i, &b) in bounds.iter().enumerate() {
        // Seeds 0 and points − 1 belong to the ends.
        let k = if i + 1 < points - 1 { i + 1 } else { points };
        all.push(solve(k, &first, Some(b))?);
    }
    all.push(Some(best_second));

    let total = all.len();
    let feasible: Vec<FrontierPoint> = all
        .into_iter()
        .flatten()
        .filter(|p| p.feasible && p.objectives.iter().all(|v| v.is_finite()))
        .collect();
    let infeasible = total - feasible.len();
    let sign = |o: &Objective| match o {
        Objective::Maximize(_) => -1.0,
        Objective::Minimize(_) => 1.0,
    };
    let (s1, s2) = (sign(&first), sign(&second));
    let m: Vec<[f64; 2]> = feasible
        .iter()
        .map(|p| [s1 * p.objectives[0], s2 * p.objectives[1]])
        .collect();
    // j dominates i when no worse on both and better on one; of equal points the first is kept.
    let dominated_by = |i: usize, j: usize| {
        j != i && m[j][0] <= m[i][0] && m[j][1] <= m[i][1] && (m[j] != m[i] || j < i)
    };
    let mut kept: Vec<(FrontierPoint, [f64; 2])> = feasible
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !(0..m.len()).any(|j| dominated_by(*i, j)))
        .map(|(i, p)| (p, m[i]))
        .collect();
    let dominated = total - infeasible - kept.len();
    kept.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    Ok(Frontier {
        seed,
        objectives: [first, second],
        points: kept.into_iter().map(|(p, _)| p).collect(),
        infeasible,
        dominated,
    })
}
