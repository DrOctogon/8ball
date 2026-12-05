//! Decision trees (`decision_tree:`): rollback to the optimal policy under expected value, a
//! certainty equivalent (exponential utility) or CVaR.
//!
//! Payoffs and probabilities are numbers or expressions over model nodes. Expressions are
//! simulated with the model; one that is the same in every trial is a constant. A probability
//! enters as its simulated mean. A payoff enters as its trials, so the criterion is taken over
//! the simulated distribution; expected value only needs the payoff means. The Monte Carlo
//! standard error of the root value comes from the per-trial contributions under the optimal
//! policy (delta method for the certainty equivalent, the Rockafellar–Uryasev form for CVaR).
//!
//! Sensitivity sweeps each branch probability from 0 to 1, rescaling its siblings
//! proportionally, and reports where the optimal policy (the best options at the decisions it
//! reaches) changes. EVPI of a chance node is the value with its outcome known before the first
//! decision minus the optimal value; overall EVPI reveals every chance node, taken as
//! independent of the others.

use eightball_model::{Diagnostic, Model, Param, Severity, TreeCriterion, TreeNode};
use eightball_sim::{RunOptions, SimError, run};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeType {
    Decision,
    Chance,
    End,
}

#[derive(Debug, Clone, Serialize)]
pub struct OptionValue {
    pub label: String,
    pub child: String,
    /// Criterion value of the child.
    pub value: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BranchValue {
    pub child: String,
    pub p: f64,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct NodeResult {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: NodeType,
    /// Criterion value of the subtree, with its best option at every decision.
    pub value: f64,
    /// Expected payoff of the subtree under the same choices.
    pub expected_value: f64,
    /// Probability of reaching the node under the optimal policy (summed over paths).
    pub probability: f64,
    /// Reached under the optimal policy: from the root through chosen options and every branch.
    pub optimal_path: bool,
    /// Decision nodes: the best option.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub best: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<OptionValue>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub branches: Vec<BranchValue>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PolicyChoice {
    pub node: String,
    pub option: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TreeResult {
    pub root: String,
    pub criterion: TreeCriterion,
    /// Criterion value of the root under the optimal policy.
    pub value: f64,
    pub expected_value: f64,
    /// Monte Carlo standard error of `value` (simulated trees only). It covers payoff sampling;
    /// a simulated probability enters at its mean, whose own error is listed in `simulation`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub std_error: Option<f64>,
    /// Best option at every decision node (on and off the optimal path), in node order.
    pub policy: Vec<PolicyChoice>,
    /// Every node in model order.
    pub nodes: Vec<NodeResult>,
    /// Present when an expression varies across trials.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub simulation: Option<TreeSimulation>,
    /// One-way sensitivity of the policy to each branch probability (the first branch only
    /// of a two-branch node, whose other branch is its complement).
    pub sensitivity: Vec<ProbabilitySensitivity>,
    pub evpi: Evpi,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PolicyChange {
    pub node: String,
    /// Option before and after the break-even point; `None` where the node is not reached.
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BreakEven {
    pub p: f64,
    /// Root value at the break-even point.
    pub value: f64,
    pub changes: Vec<PolicyChange>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProbabilitySensitivity {
    pub node: String,
    pub branch: usize,
    pub child: String,
    pub p: f64,
    /// Range of this probability over which the optimal policy stays the same.
    pub stable_from: f64,
    pub stable_to: f64,
    /// Where the policy changes, ascending (located to 1e-12 from a 0.01 grid, so two changes
    /// closer than 0.01 can show as one).
    pub break_even: Vec<BreakEven>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NodeEvpi {
    pub node: String,
    /// Criterion value with this node's outcome known before the first decision.
    pub value_with_information: f64,
    pub evpi: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Evpi {
    /// Every chance node revealed (`None` past 1,024 outcome combinations).
    pub overall: Option<f64>,
    pub value_with_information: Option<f64>,
    pub nodes: Vec<NodeEvpi>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TreeSimulation {
    pub trials: u64,
    pub seed: u64,
    pub expressions: Vec<SimulatedExpression>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SimulatedExpression {
    pub path: String,
    pub expression: String,
    pub mean: f64,
    /// Standard error of the mean (0 for an expression that does not vary).
    pub std_error: f64,
}

enum Kind {
    Decision(Vec<(String, usize)>),
    Chance(Vec<usize>),
    /// Index into `leaves`.
    End(usize),
}

/// Outcome combinations enumerated for EVPI.
const MAX_SCENARIOS: usize = 1024;
/// Grid steps of a probability sweep before break-even points are bisected.
const SWEEP_GRID: usize = 100;

/// Branch probabilities of every node (empty for decision and end nodes).
type Probs = Vec<Vec<f64>>;

struct Tree {
    names: Vec<String>,
    kinds: Vec<Kind>,
    root: usize,
    /// Every node after its children.
    order: Vec<usize>,
    /// Payoff samples of each end node (one value when it is a constant).
    leaves: Vec<Vec<f64>>,
    means: Vec<f64>,
    /// Every sample of every end node, ascending, with its end node.
    sorted: Vec<(f64, usize)>,
    criterion: TreeCriterion,
}

struct Rollback {
    value: Vec<f64>,
    /// Per node, the probability of ending at each end node under the node's best choices.
    dist: Vec<Vec<f64>>,
    best: Vec<Option<usize>>,
}

impl Tree {
    fn expected(&self, q: &[f64]) -> f64 {
        q.iter().zip(&self.means).map(|(q, m)| q * m).sum()
    }

    /// The criterion over the mixture of end-node payoff distributions with weights `q`.
    fn score(&self, q: &[f64]) -> f64 {
        match self.criterion {
            TreeCriterion::ExpectedValue => self.expected(q),
            TreeCriterion::CertaintyEquivalent { risk_tolerance: r } => {
                // Shift by the smallest payoff so the exponentials cannot overflow.
                let m = self.lowest(q);
                let s: f64 = self.atoms(q).map(|(x, w)| w * (-(x - m) / r).exp()).sum();
                m - r * s.ln()
            }
            TreeCriterion::Cvar { alpha } => self.tail(q, alpha).1,
        }
    }

    /// Smallest payoff with positive weight.
    fn lowest(&self, q: &[f64]) -> f64 {
        self.sorted
            .iter()
            .find(|(_, e)| q[*e] > 0.0)
            .map_or(f64::NAN, |(x, _)| *x)
    }

    /// Lower-tail VaR and CVaR at `alpha` of the mixture `q`: CVaR is the mean of the worst
    /// `alpha` probability mass, splitting the sample at the boundary.
    fn tail(&self, q: &[f64], alpha: f64) -> (f64, f64) {
        let (mut mass, mut sum, mut var) = (0.0, 0.0, f64::NAN);
        for &(x, e) in &self.sorted {
            let take = (q[e] / self.leaves[e].len() as f64).min(alpha - mass);
            if take <= 0.0 {
                if mass >= alpha {
                    break;
                }
                continue;
            }
            sum += take * x;
            mass += take;
            var = x;
        }
        (var, sum / mass)
    }

    /// (payoff, probability) of every sample of every end node with positive weight.
    fn atoms<'a>(&'a self, q: &'a [f64]) -> impl Iterator<Item = (f64, f64)> + 'a {
        q.iter()
            .zip(&self.leaves)
            .filter(|(w, _)| **w > 0.0)
            .flat_map(|(w, xs)| {
                let each = w / xs.len() as f64;
                xs.iter().map(move |&x| (x, each))
            })
    }

    fn rollback(&self, probs: &Probs) -> Rollback {
        let n = self.names.len();
        let ends = self.leaves.len();
        let mut r = Rollback {
            value: vec![f64::NAN; n],
            dist: vec![vec![]; n],
            best: vec![None; n],
        };
        for &i in &self.order {
            match &self.kinds[i] {
                Kind::End(e) => {
                    let mut d = vec![0.0; ends];
                    d[*e] = 1.0;
                    r.value[i] = self.score(&d);
                    r.dist[i] = d;
                }
                Kind::Chance(children) => {
                    let mut d = vec![0.0; ends];
                    for (&c, &p) in children.iter().zip(&probs[i]) {
                        for (x, y) in d.iter_mut().zip(&r.dist[c]) {
                            *x += p * y;
                        }
                    }
                    r.value[i] = self.score(&d);
                    r.dist[i] = d;
                }
                Kind::Decision(options) => {
                    // The first of equally good options wins (relative tolerance 1e-12).
                    let mut best = 0;
                    for (k, (_, c)) in options.iter().enumerate().skip(1) {
                        let (v, b) = (r.value[*c], r.value[options[best].1]);
                        if v > b + 1e-12 * b.abs().max(1.0) {
                            best = k;
                        }
                    }
                    let c = options[best].1;
                    r.value[i] = r.value[c];
                    r.dist[i] = r.dist[c].clone();
                    r.best[i] = Some(best);
                }
            }
        }
        r
    }

    /// Monte Carlo standard error of the criterion over the end-node mixture `q`, from the
    /// per-trial terms whose mean the criterion is a smooth function of.
    fn std_error(&self, q: &[f64], trials: usize) -> f64 {
        let at = |e: usize, t: usize| {
            let xs = &self.leaves[e];
            xs[if xs.len() == 1 { 0 } else { t }]
        };
        let per_trial = |f: &dyn Fn(f64) -> f64| -> Vec<f64> {
            (0..trials)
                .map(|t| {
                    q.iter()
                        .enumerate()
                        .filter(|(_, w)| **w > 0.0)
                        .map(|(e, w)| w * f(at(e, t)))
                        .sum()
                })
                .collect()
        };
        let root_n = (trials as f64).sqrt();
        match self.criterion {
            TreeCriterion::ExpectedValue => mean_sd(&per_trial(&|x| x)).1 / root_n,
            TreeCriterion::CertaintyEquivalent { risk_tolerance: r } => {
                let m = self.lowest(q);
                let (mean, sd) = mean_sd(&per_trial(&|x| (-(x - m) / r).exp()));
                r * sd / (root_n * mean)
            }
            TreeCriterion::Cvar { alpha } => {
                let var = self.tail(q, alpha).0;
                mean_sd(&per_trial(&|x| (var - x).max(0.0))).1 / (alpha * root_n)
            }
        }
    }

    /// Criterion value when the outcomes of `resolved` chance nodes are known before the first
    /// decision: the mixture over their outcome combinations of each combination's optimal
    /// end-node distribution. `None` past `MAX_SCENARIOS` combinations.
    fn with_information(&self, probs: &Probs, resolved: &[usize]) -> Option<f64> {
        let counts: Vec<usize> = resolved.iter().map(|&c| probs[c].len()).collect();
        let total = counts
            .iter()
            .try_fold(1usize, |a, &n| a.checked_mul(n))
            .filter(|&t| t <= MAX_SCENARIOS)?;
        let mut mix = vec![0.0; self.leaves.len()];
        for k in 0..total {
            let (mut p, mut w, mut rest) = (probs.clone(), 1.0, k);
            for (&c, &n) in resolved.iter().zip(&counts) {
                let b = rest % n;
                rest /= n;
                w *= probs[c][b];
                p[c] = (0..n).map(|j| f64::from(u8::from(j == b))).collect();
            }
            if w > 0.0 {
                let r = self.rollback(&p);
                for (m, d) in mix.iter_mut().zip(&r.dist[self.root]) {
                    *m += w * d;
                }
            }
        }
        Some(self.score(&mix))
    }

    /// Best option of every decision node the policy reaches (`None` elsewhere).
    fn signature(&self, probs: &Probs) -> (Vec<Option<usize>>, f64) {
        let r = self.rollback(probs);
        let (_, on) = self.reach(probs, &r);
        let sig = (0..self.names.len())
            .map(|i| r.best[i].filter(|_| on[i]))
            .collect();
        (sig, r.value[self.root])
    }

    /// Sweep branch `b` of chance node `c` over [0, 1] with its siblings rescaled.
    fn sweep(&self, probs: &Probs, c: usize, b: usize) -> ProbabilitySensitivity {
        let at = |x: f64| {
            let mut p = probs.clone();
            let others: f64 = (0..probs[c].len())
                .filter(|&j| j != b)
                .map(|j| probs[c][j])
                .sum();
            let k = (probs[c].len() - 1) as f64;
            for (j, v) in p[c].iter_mut().enumerate() {
                *v = if j == b {
                    x
                } else if others > 0.0 {
                    probs[c][j] / others * (1.0 - x)
                } else {
                    (1.0 - x) / k
                };
            }
            self.signature(&p)
        };
        let p0 = probs[c][b];
        let mut xs: Vec<f64> = (0..=SWEEP_GRID)
            .map(|g| g as f64 / SWEEP_GRID as f64)
            .chain([p0])
            .collect();
        xs.sort_by(f64::total_cmp);
        xs.dedup();
        let sigs: Vec<Vec<Option<usize>>> = xs.iter().map(|&x| at(x).0).collect();
        let name = |i: usize, o: Option<usize>| match (&self.kinds[i], o) {
            (Kind::Decision(opts), Some(o)) => Some(opts[o].0.clone()),
            _ => None,
        };
        let mut break_even = Vec::new();
        for j in 0..xs.len() - 1 {
            if sigs[j] == sigs[j + 1] {
                continue;
            }
            let (mut lo, mut hi) = (xs[j], xs[j + 1]);
            for _ in 0..60 {
                let mid = (lo + hi) / 2.0;
                if at(mid).0 == sigs[j] {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let after = at(hi).0;
            let x = (lo + hi) / 2.0;
            break_even.push(BreakEven {
                p: x,
                value: at(x).1,
                changes: (0..self.names.len())
                    .filter(|&i| sigs[j][i] != after[i])
                    .map(|i| PolicyChange {
                        node: self.names[i].clone(),
                        from: name(i, sigs[j][i]),
                        to: name(i, after[i]),
                    })
                    .collect(),
            });
        }
        let Kind::Chance(children) = &self.kinds[c] else {
            unreachable!("sweeps chance nodes")
        };
        ProbabilitySensitivity {
            node: self.names[c].clone(),
            branch: b,
            child: self.names[children[b]].clone(),
            p: p0,
            stable_from: break_even
                .iter()
                .map(|e| e.p)
                .filter(|&x| x <= p0)
                .fold(0.0, f64::max),
            stable_to: break_even
                .iter()
                .map(|e| e.p)
                .filter(|&x| x >= p0)
                .fold(1.0, f64::min),
            break_even,
        }
    }

    /// Reach probability and structural reach of every node under the rolled-back choices.
    fn reach(&self, probs: &Probs, r: &Rollback) -> (Vec<f64>, Vec<bool>) {
        let n = self.names.len();
        let (mut p, mut on) = (vec![0.0; n], vec![false; n]);
        p[self.root] = 1.0;
        on[self.root] = true;
        for &i in self.order.iter().rev() {
            match &self.kinds[i] {
                Kind::Decision(options) => {
                    let c = options[r.best[i].expect("decision rolled back")].1;
                    p[c] += p[i];
                    on[c] |= on[i];
                }
                Kind::Chance(children) => {
                    for (&c, &b) in children.iter().zip(&probs[i]) {
                        p[c] += p[i] * b;
                        on[c] |= on[i];
                    }
                }
                Kind::End(_) => {}
            }
        }
        (p, on)
    }
}

fn mean_sd(v: &[f64]) -> (f64, f64) {
    let n = v.len() as f64;
    let mean = v.iter().sum::<f64>() / n;
    let ss: f64 = v.iter().map(|x| (x - mean).powi(2)).sum();
    (mean, (ss / (n - 1.0).max(1.0)).sqrt())
}

fn invalid(code: &'static str, path: String, message: String) -> SimError {
    SimError::Invalid(vec![Diagnostic {
        severity: Severity::Error,
        code,
        path,
        message,
    }])
}

/// Trial values of every tree expression, by path, with the run's trial count and seed.
struct Simulated {
    values: Vec<(String, Vec<f64>)>,
    trials: u64,
    seed: u64,
}

fn simulate(model: &Model, opts: &RunOptions) -> Result<Simulated, SimError> {
    let tree = model.decision_tree.as_ref().expect("checked by caller");
    let exprs = tree.expressions();
    if exprs.is_empty() {
        return Ok(Simulated {
            values: vec![],
            trials: 0,
            seed: 0,
        });
    }
    let mut m = model.clone();
    for (k, (_, src)) in exprs.iter().enumerate() {
        let name = format!("__tree_{k}");
        if m.formulas.contains_key(&name) || m.outputs.contains_key(&name) {
            return Err(SimError::Unsupported(format!(
                "'{name}' is reserved for decision tree expressions"
            )));
        }
        m.formulas.insert(name.clone(), (*src).to_string());
        m.outputs.insert(name, Default::default());
    }
    let r = run(
        &m,
        &RunOptions {
            trials: opts.trials,
            seed: opts.seed,
            sampling: opts.sampling,
            decisions: opts.decisions.clone(),
            base_dir: opts.base_dir.clone(),
            ..Default::default()
        },
    )?;
    let mut out = Vec::new();
    for (k, (path, _)) in exprs.into_iter().enumerate() {
        let o = r.output(&format!("__tree_{k}")).expect("tree output");
        if o.invalid_trials > 0 {
            return Err(SimError::Unsupported(format!(
                "{path} is not a number in {} of {} trials",
                o.invalid_trials,
                o.values.len()
            )));
        }
        out.push((path, o.values.clone()));
    }
    Ok(Simulated {
        values: out,
        trials: r.receipt.trials_run,
        seed: r.receipt.seed,
    })
}

/// Build the tree from the model and the simulated expression values.
fn build(model: &Model, values: &[(String, Vec<f64>)]) -> Result<(Tree, Probs), SimError> {
    let tree = model.decision_tree.as_ref().expect("checked by caller");
    let index = |n: &str| tree.nodes.get_index_of(n).expect("validated child");
    let value = |path: &str, p: &Param| -> Vec<f64> {
        match p {
            Param::Number(x) => vec![*x],
            Param::Expr(_) => {
                let v = &values.iter().find(|(k, _)| k == path).expect("simulated").1;
                if v.iter().all(|x| x.to_bits() == v[0].to_bits()) {
                    vec![v[0]]
                } else {
                    v.clone()
                }
            }
        }
    };
    let (mut kinds, mut probs, mut leaves) = (vec![], vec![], vec![]);
    for (name, node) in &tree.nodes {
        let base = format!("decision_tree.nodes.{name}");
        match node {
            TreeNode::Decision { options } => {
                kinds.push(Kind::Decision(
                    options.iter().map(|(l, c)| (l.clone(), index(c))).collect(),
                ));
                probs.push(vec![]);
            }
            TreeNode::Chance { branches } => {
                let mut ps = Vec::new();
                for (i, b) in branches.iter().enumerate() {
                    let path = format!("{base}.chance.branches.{i}.p");
                    let v = value(&path, &b.p);
                    let p = v.iter().sum::<f64>() / v.len() as f64;
                    if !(-1e-12..=1.0 + 1e-12).contains(&p) {
                        return Err(invalid(
                            "E018",
                            path,
                            format!("probability {p} is not between 0 and 1"),
                        ));
                    }
                    ps.push(p.clamp(0.0, 1.0));
                }
                let s: f64 = ps.iter().sum();
                if (s - 1.0).abs() > 1e-9 {
                    return Err(invalid(
                        "E018",
                        format!("{base}.chance.branches"),
                        format!("branch probabilities sum to {s}, not 1"),
                    ));
                }
                kinds.push(Kind::Chance(
                    branches.iter().map(|b| index(&b.child)).collect(),
                ));
                probs.push(ps);
            }
            TreeNode::End { payoff } => {
                kinds.push(Kind::End(leaves.len()));
                leaves.push(value(&format!("{base}.end.payoff"), payoff));
                probs.push(vec![]);
            }
        }
    }
    // Post-order from the root (validated acyclic and fully reachable).
    let root = index(&tree.root);
    let children = |i: usize| -> Vec<usize> {
        match &kinds[i] {
            Kind::Decision(o) => o.iter().map(|(_, c)| *c).collect(),
            Kind::Chance(c) => c.clone(),
            Kind::End(_) => vec![],
        }
    };
    let mut order = Vec::new();
    let mut done = vec![false; kinds.len()];
    let mut stack = vec![(root, 0usize)];
    while let Some((i, next)) = stack.pop() {
        match children(i).get(next) {
            Some(&c) => {
                stack.push((i, next + 1));
                if !done[c] {
                    stack.push((c, 0));
                }
            }
            None if !done[i] => {
                done[i] = true;
                order.push(i);
            }
            None => {}
        }
    }
    let mut sorted: Vec<(f64, usize)> = leaves
        .iter()
        .enumerate()
        .flat_map(|(e, xs)| xs.iter().map(move |&x| (x, e)))
        .collect();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let means = leaves
        .iter()
        .map(|v| v.iter().sum::<f64>() / v.len() as f64)
        .collect();
    Ok((
        Tree {
            names: tree.nodes.keys().cloned().collect(),
            kinds,
            root,
            order,
            leaves,
            means,
            sorted,
            criterion: tree.criterion.clone(),
        },
        probs,
    ))
}

/// Roll back the model's decision tree.
pub fn decision_tree(model: &Model, opts: &RunOptions) -> Result<TreeResult, SimError> {
    if model.decision_tree.is_none() {
        return Err(SimError::Unsupported(
            "the model has no decision_tree section".into(),
        ));
    }
    let errors: Vec<Diagnostic> = eightball_model::validate(model)
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    if !errors.is_empty() {
        return Err(SimError::Invalid(errors));
    }
    eightball_formula::Program::compile(model).map_err(SimError::Invalid)?;
    let sim = simulate(model, opts)?;
    let (tree, probs) = build(model, &sim.values)?;
    let r = tree.rollback(&probs);
    let (reach, on) = tree.reach(&probs, &r);
    let varies = tree.leaves.iter().any(|l| l.len() > 1)
        || sim
            .values
            .iter()
            .any(|(_, v)| v.iter().any(|x| x.to_bits() != v[0].to_bits()));
    let simulation = varies.then(|| TreeSimulation {
        trials: sim.trials,
        seed: sim.seed,
        expressions: sim
            .values
            .iter()
            .zip(model.decision_tree.as_ref().expect("checked").expressions())
            .map(|((path, v), (_, src))| {
                let (mean, sd) = mean_sd(v);
                SimulatedExpression {
                    path: path.clone(),
                    expression: src.to_string(),
                    mean,
                    std_error: sd / (v.len() as f64).sqrt(),
                }
            })
            .collect(),
    });
    let std_error = varies.then(|| tree.std_error(&r.dist[tree.root], sim.trials as usize));
    let chance: Vec<usize> = (0..tree.names.len())
        .filter(|&i| matches!(&tree.kinds[i], Kind::Chance(c) if c.len() > 1))
        .collect();
    let sensitivity = chance
        .iter()
        .flat_map(|&c| {
            let n = probs[c].len();
            let tree = &tree;
            let probs = &probs;
            (0..if n == 2 { 1 } else { n }).map(move |b| tree.sweep(probs, c, b))
        })
        .collect();
    let value = r.value[tree.root];
    let mut warnings = vec![];
    let overall = tree.with_information(&probs, &chance);
    if overall.is_none() {
        warnings.push(format!(
            "overall EVPI skipped: more than {MAX_SCENARIOS} combinations of chance outcomes"
        ));
    }
    let evpi = Evpi {
        overall: overall.map(|v| v - value),
        value_with_information: overall,
        nodes: chance
            .iter()
            .filter_map(|&c| {
                let v = tree.with_information(&probs, &[c])?;
                Some(NodeEvpi {
                    node: tree.names[c].clone(),
                    value_with_information: v,
                    evpi: v - value,
                })
            })
            .collect(),
    };
    let nodes: Vec<NodeResult> = (0..tree.names.len())
        .map(|i| {
            let (kind, best, options, branches) = match &tree.kinds[i] {
                Kind::Decision(o) => (
                    NodeType::Decision,
                    r.best[i].map(|b| o[b].0.clone()),
                    o.iter()
                        .map(|(l, c)| OptionValue {
                            label: l.clone(),
                            child: tree.names[*c].clone(),
                            value: r.value[*c],
                        })
                        .collect(),
                    vec![],
                ),
                Kind::Chance(c) => (
                    NodeType::Chance,
                    None,
                    vec![],
                    c.iter()
                        .zip(&probs[i])
                        .map(|(&c, &p)| BranchValue {
                            child: tree.names[c].clone(),
                            p,
                            value: r.value[c],
                        })
                        .collect(),
                ),
                Kind::End(_) => (NodeType::End, None, vec![], vec![]),
            };
            NodeResult {
                name: tree.names[i].clone(),
                kind,
                value: r.value[i],
                expected_value: tree.expected(&r.dist[i]),
                probability: reach[i],
                optimal_path: on[i],
                best,
                options,
                branches,
            }
        })
        .collect();
    let policy = nodes
        .iter()
        .filter_map(|n| {
            n.best.as_ref().map(|b| PolicyChoice {
                node: n.name.clone(),
                option: b.clone(),
            })
        })
        .collect();
    Ok(TreeResult {
        root: tree.names[tree.root].clone(),
        criterion: tree.criterion.clone(),
        value,
        expected_value: tree.expected(&r.dist[tree.root]),
        std_error,
        policy,
        nodes,
        simulation,
        sensitivity,
        evpi,
        warnings,
    })
}
