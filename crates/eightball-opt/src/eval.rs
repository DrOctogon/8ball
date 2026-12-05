//! Evaluating a candidate: simulate with common random numbers, read objective and requirement
//! statistics, and measure constraint violations.

use std::collections::BTreeMap;

use eightball_formula::Program;
use eightball_formula::ast::{BinOp, Expr};
use eightball_formula::program::{Def, Val};
use eightball_model::{CompareOp, Model, Objective, StatKind, StatRef};
use eightball_sim::{OutputResult, RunOptions, SimError};
use serde::Serialize;

/// A decision-only constraint `lhs op rhs`, compiled against the model.
pub struct Constraint {
    pub text: String,
    lhs: Expr,
    op: BinOp,
    rhs: Expr,
}

/// Compiles constraints; each must be a comparison over decisions, inputs and formulas of them.
pub fn compile_constraints(model: &Model, program: &Program) -> Result<Vec<Constraint>, String> {
    let opt = model.optimize.as_ref();
    opt.map(|o| o.constraints.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|text| {
            let e = program
                .compile_expr(text)
                .map_err(|e| format!("constraint '{text}': {}", e.message))?;
            match e {
                Expr::Bin(
                    op @ (BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Eq),
                    l,
                    r,
                ) => Ok(Constraint {
                    text: text.clone(),
                    lhs: *l,
                    op,
                    rhs: *r,
                }),
                _ => Err(format!(
                    "constraint '{text}' must be a comparison (<=, >=, <, >, =)"
                )),
            }
        })
        .collect()
}

/// Deterministic values of every node for these decisions (assumptions are NaN).
fn deterministic_env(program: &Program, decisions: &BTreeMap<String, f64>) -> Vec<Val> {
    let mut env = vec![Val::Const(f64::NAN); program.nodes.len()];
    for &i in &program.order {
        match program.cycle_of[i] {
            Some(c) if program.cycles[c][0] == i => {
                program.iterate_cycle(c, &mut env, 1);
                continue;
            }
            Some(_) => continue,
            None => {}
        }
        let node = &program.nodes[i];
        env[i] = match &node.def {
            Def::Const(v) => v.clone(),
            Def::Decision => Val::Const(decisions.get(&node.name).copied().unwrap_or(f64::NAN)),
            Def::Formula(e) => match program.eval(e, &env, 1) {
                v @ (Val::Const(_) | Val::RefTable { .. }) => v,
                Val::Trials(t) => Val::Const(t.first().copied().unwrap_or(f64::NAN)),
                _ => Val::Const(f64::NAN),
            },
            _ => Val::Const(f64::NAN),
        };
    }
    env
}

/// Total violation of the constraints (0 = satisfied), and per-constraint amounts.
pub fn violations(
    program: &Program,
    constraints: &[Constraint],
    decisions: &BTreeMap<String, f64>,
) -> Result<Vec<f64>, String> {
    if constraints.is_empty() {
        return Ok(vec![]);
    }
    let env = deterministic_env(program, decisions);
    constraints
        .iter()
        .map(|c| {
            let l = program.eval(&c.lhs, &env, 1).at(0);
            let r = program.eval(&c.rhs, &env, 1).at(0);
            if !l.is_finite() || !r.is_finite() {
                return Err(format!(
                    "constraint '{}' must use only decisions, inputs and formulas of them",
                    c.text
                ));
            }
            // Strict inequalities are treated as non-strict (continuous optimum on the boundary).
            Ok(match c.op {
                BinOp::Lt | BinOp::Le => (l - r).max(0.0),
                BinOp::Gt | BinOp::Ge => (r - l).max(0.0),
                _ => (l - r).abs(),
            })
        })
        .collect()
}

/// A statistic of an output's trial values.
/// `decl` is the output's declaration: capability statistics read its `spec`, `cvar` its `risk`.
pub fn stat(o: &OutputResult, s: &StatRef, decl: Option<&eightball_model::Output>) -> f64 {
    // Same rule as the run's statistics: NaN trials are excluded, infinite ones count, so an
    // optimized number is the reported one and a candidate that sometimes blows up loses.
    let mut v: Vec<f64> = o.values.iter().copied().filter(|x| !x.is_nan()).collect();
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_unstable_by(f64::total_cmp);
    let n = v.len() as f64;
    let mean = v.iter().sum::<f64>() / n;
    let var = if v.len() > 1 {
        v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)
    } else {
        0.0
    };
    let frac = |pred: &dyn Fn(f64) -> bool| v.iter().filter(|&&x| pred(x)).count() as f64 / n;
    let norm = statrs::distribution::Normal::standard();
    use statrs::distribution::ContinuousCDF;
    let sd = var.sqrt();
    match s.stat {
        StatKind::Mean => mean,
        StatKind::Median => eightball_stats::percentile(&v, 0.5),
        StatKind::Std => sd,
        StatKind::Variance => var,
        StatKind::Min => v[0],
        StatKind::Max => v[v.len() - 1],
        StatKind::Percentile => eightball_stats::percentile(&v, s.p.unwrap_or(0.5)),
        StatKind::ProbAbove => {
            let t = s.threshold.unwrap_or(0.0);
            frac(&|x| x > t)
        }
        StatKind::ProbBelow => {
            let t = s.threshold.unwrap_or(0.0);
            frac(&|x| x < t)
        }
        StatKind::Cvar => decl.and_then(|d| d.risk.as_ref()).map_or(f64::NAN, |r| {
            let upper = r.tail == eightball_model::Tail::Upper;
            eightball_stats::tail_risk(&v, r.confidence, upper).1
        }),
        StatKind::Cpk | StatKind::ZTotal | StatKind::DefectsPpm => {
            let (lsl, usl) = decl
                .and_then(|d| d.spec.as_ref())
                .map_or((None, None), |sp| (sp.lsl, sp.usl));
            match s.stat {
                StatKind::DefectsPpm => {
                    1e6 * frac(&|x| lsl.is_some_and(|l| x < l) || usl.is_some_and(|u| x > u))
                }
                StatKind::Cpk => {
                    let lo = lsl.map(|l| (mean - l) / (3.0 * sd));
                    let hi = usl.map(|u| (u - mean) / (3.0 * sd));
                    match (lo, hi) {
                        (Some(a), Some(b)) => a.min(b),
                        (Some(a), None) | (None, Some(a)) => a,
                        _ => f64::NAN,
                    }
                }
                _ => {
                    if !(sd > 0.0) {
                        return f64::INFINITY;
                    }
                    let p = lsl.map_or(0.0, |l| norm.cdf((l - mean) / sd))
                        + usl.map_or(0.0, |u| norm.sf((u - mean) / sd));
                    norm.inverse_cdf((1.0 - p).clamp(1e-300, 1.0 - 1e-16))
                }
            }
        }
    }
}

/// One evaluated candidate (a row of the solution log).
#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    /// 1-based order of evaluation.
    pub id: usize,
    pub decisions: BTreeMap<String, f64>,
    /// Objective statistic values (as reported, not sign-adjusted).
    pub objectives: Vec<f64>,
    /// Requirement statistic values.
    pub requirements: Vec<f64>,
    /// Violation per constraint, then per requirement (0 = satisfied).
    pub violations: Vec<f64>,
    pub feasible: bool,
    pub trials: u64,
    /// Re-evaluated with more trials in the refinement stage.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub refined: bool,
    /// Error from the simulation (e.g. invalid parameters for these decisions).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Candidate {
    pub fn total_violation(&self) -> f64 {
        self.violations.iter().sum()
    }
}

pub struct Evaluator<'m> {
    pub model: &'m Model,
    pub program: Program,
    pub constraints: Vec<Constraint>,
    pub seed: u64,
    pub base_dir: Option<std::path::PathBuf>,
    /// Forecast fits for `seed`, shared by every candidate.
    pub forecasts: eightball_sim::forecasting::ForecastCache,
}

/// Violation of a requirement `stat op value`, scaled by the target's magnitude.
pub fn requirement_violation(stat: f64, op: CompareOp, value: f64) -> f64 {
    if !stat.is_finite() {
        return f64::INFINITY;
    }
    let scale = 1.0 + value.abs();
    let d = match op {
        CompareOp::Lt | CompareOp::Le => stat - value,
        CompareOp::Gt | CompareOp::Ge => value - stat,
    };
    d.max(0.0) / scale
}

impl Evaluator<'_> {
    pub fn evaluate(&self, decisions: BTreeMap<String, f64>, trials: u64) -> Candidate {
        let opt = self.model.optimize.as_ref().expect("optimize section");
        let mut cand = Candidate {
            id: 0,
            decisions,
            objectives: vec![f64::NAN; opt.objectives.len()],
            requirements: vec![f64::NAN; opt.requirements.len()],
            violations: vec![],
            feasible: false,
            trials,
            refined: false,
            error: None,
        };
        let cv = match violations(&self.program, &self.constraints, &cand.decisions) {
            Ok(v) => v,
            Err(e) => {
                cand.error = Some(e);
                return cand;
            }
        };
        // Skip the simulation when deterministic constraints already fail.
        if cv.iter().any(|v| *v > 0.0) {
            cand.violations = cv;
            cand.violations
                .extend(std::iter::repeat_n(f64::INFINITY, opt.requirements.len()));
            return cand;
        }
        let ro = RunOptions {
            trials: Some(trials),
            // Common random numbers: every candidate sees the same draws.
            seed: Some(self.seed),
            decisions: cand.decisions.clone(),
            base_dir: self.base_dir.clone(),
            forecasts: Some(&self.forecasts),
            ..Default::default()
        };
        match eightball_sim::run(self.model, &ro) {
            Err(SimError::Invalid(d)) => {
                cand.error = Some(
                    d.iter()
                        .map(|d| format!("{} {}", d.code, d.message))
                        .collect::<Vec<_>>()
                        .join("; "),
                );
            }
            Err(e) => cand.error = Some(e.to_string()),
            Ok(r) => {
                let get = |s: &StatRef| {
                    r.output(&s.output)
                        .map_or(f64::NAN, |o| stat(o, s, self.model.outputs.get(&s.output)))
                };
                cand.objectives = opt.objectives.iter().map(|o| get(o.stat())).collect();
                cand.requirements = opt
                    .requirements
                    .iter()
                    .map(|q| get(&q.stat_ref()))
                    .collect();
                cand.violations = cv;
                cand.violations.extend(
                    opt.requirements
                        .iter()
                        .zip(&cand.requirements)
                        .map(|(q, v)| requirement_violation(*v, q.op, q.value)),
                );
                cand.feasible = cand.objectives.iter().all(|v| v.is_finite())
                    && cand.violations.iter().all(|v| *v == 0.0);
            }
        }
        cand
    }

    /// Objective values as quantities to minimize.
    pub fn minimized(&self, c: &Candidate) -> Vec<f64> {
        let opt = self.model.optimize.as_ref().expect("optimize section");
        opt.objectives
            .iter()
            .zip(&c.objectives)
            .map(|(o, v)| {
                let m = match o {
                    Objective::Maximize(_) => -v,
                    Objective::Minimize(_) => *v,
                };
                if m.is_finite() { m } else { f64::INFINITY }
            })
            .collect()
    }
}
