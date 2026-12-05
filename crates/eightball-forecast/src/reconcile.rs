//! Hierarchical reconciliation for strict trees/forests: bottom-up, top-down (forecast
//! proportions), middle-out, and the MinT family (OLS, WLS structural/variance, MinT with
//! shrinkage covariance). Every method first produces coherent leaf values, then sums them up the
//! hierarchy. Joint scenario rows go through the same linear map as point forecasts; marginal
//! interval endpoints are never summed, and no cross-series dependence is invented.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};

// Bound path amplification through deep hierarchies (roughly 128 MB of numeric output).
const MAX_OUTPUT_VALUES: usize = 16_000_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub parent: String,
    pub child: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeafForecast {
    pub id: String,
    pub labels: Vec<String>,
    pub forecast: Vec<f64>,
    /// Row k must be the same joint scenario across every leaf. Optional, but all leaves
    /// must supply the same number of rows; independent marginal quantiles are not paths.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<Vec<f64>>,
    /// In-sample one-step residuals (WLS variance and MinT shrinkage only). For MinT they must
    /// be aligned in time across every node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub residuals: Vec<f64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// Leaf forecasts only; parents are sums.
    #[default]
    BottomUp,
    /// Root forecasts split by forecast proportions (Athanasopoulos et al., 2009).
    TopDown,
    /// Nodes at `level` keep their forecasts; below by forecast proportions, above by sums.
    MiddleOut,
    /// Projection with identity weights.
    Ols,
    /// Weights = number of leaves under each node.
    WlsStruct,
    /// Weights = mean squared in-sample residual of each node.
    WlsVar,
    /// Weights = shrinkage covariance of in-sample residuals (Wickramasuriya et al., 2019).
    MintShrink,
}

impl Method {
    pub fn name(self) -> &'static str {
        match self {
            Method::BottomUp => "bottom_up",
            Method::TopDown => "top_down",
            Method::MiddleOut => "middle_out",
            Method::Ols => "ols",
            Method::WlsStruct => "wls_struct",
            Method::WlsVar => "wls_var",
            Method::MintShrink => "mint_shrink",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReconcileRequest {
    pub hierarchy: Vec<Edge>,
    /// Bottom-up: exactly one forecast per leaf. Every other method: one base forecast for
    /// every node (leaves and parents).
    pub series: Vec<LeafForecast>,
    #[serde(default = "default_interval")]
    pub interval: f64,
    #[serde(default)]
    pub method: Method,
    /// Middle-out anchor depth (0 = roots).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<usize>,
    /// Grouped structures instead of `hierarchy`: each aggregate sums the listed leaves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aggregates: Vec<Aggregate>,
    /// Constrain reconciled leaves (and so every node and scenario row) to be ≥ 0.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub non_negative: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aggregate {
    pub id: String,
    pub leaves: Vec<String>,
}

/// The original bottom-up request shape; `method` defaults to bottom-up.
pub type BottomUpRequest = ReconcileRequest;

/// Largest problems for the projection (MinT-family) methods; they solve a leaves × leaves
/// system per period and scenario row.
pub const MAX_PROJECTION_LEAVES: usize = 500;
pub const MAX_PROJECTION_NODES: usize = 2_000;
pub const MAX_SHRINK_NODES: usize = 1_000;

fn default_interval() -> f64 {
    0.95
}

#[derive(Debug, Clone, Serialize)]
pub struct ReconciledSeries {
    pub id: String,
    /// Child nodes (trees) or the summed leaves (grouped aggregates).
    pub children: Vec<String>,
    /// Sum of descendant reconciled leaf forecasts; not necessarily an aggregate median.
    pub forecast: Vec<f64>,
    /// The supplied base forecast (methods other than bottom-up), to show the adjustment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<Vec<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lower: Option<Vec<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upper: Option<Vec<f64>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Reconciliation {
    pub method: &'static str,
    pub labels: Vec<String>,
    pub interval: Option<f64>,
    /// All leaves and parents, ordered by identifier.
    pub series: Vec<ReconciledSeries>,
    pub notes: Vec<String>,
}

/// Nodes, child lists, single parents (trees only) and a children-first evaluation order.
pub(crate) struct Structure {
    pub(crate) children: BTreeMap<String, Vec<String>>,
    pub(crate) parents: BTreeMap<String, String>,
    pub(crate) nodes: BTreeSet<String>,
    pub(crate) order: Vec<String>,
}

/// A strict tree/forest from parent/child edges.
pub(crate) fn tree(edges: &[Edge]) -> Result<Structure, String> {
    let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut parents = BTreeMap::new();
    let mut nodes = BTreeSet::new();
    for edge in edges {
        if edge.parent.trim().is_empty() || edge.child.trim().is_empty() {
            return Err("hierarchy identifiers must not be empty".into());
        }
        if edge.parent == edge.child {
            return Err(format!(
                "hierarchy contains a self edge at '{}'",
                edge.parent
            ));
        }
        if let Some(previous) = parents.insert(edge.child.clone(), edge.parent.clone()) {
            return Err(if previous == edge.parent {
                format!(
                    "duplicate hierarchy edge '{} -> {}'",
                    edge.parent, edge.child
                )
            } else {
                format!("'{}' has more than one parent", edge.child)
            });
        }
        children
            .entry(edge.parent.clone())
            .or_default()
            .push(edge.child.clone());
        nodes.extend([edge.parent.clone(), edge.child.clone()]);
    }
    for list in children.values_mut() {
        list.sort();
    }
    let mut remaining: BTreeMap<String, usize> = nodes
        .iter()
        .map(|n| (n.clone(), children.get(n).map_or(0, Vec::len)))
        .collect();
    let mut ready: BTreeSet<String> = remaining
        .iter()
        .filter(|(_, n)| **n == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut order = Vec::with_capacity(nodes.len());
    while let Some(id) = ready.pop_first() {
        if let Some(parent) = parents.get(&id) {
            let count = remaining.get_mut(parent).expect("parent is a graph node");
            *count -= 1;
            if *count == 0 {
                ready.insert(parent.clone());
            }
        }
        order.push(id);
    }
    if order.len() != nodes.len() {
        return Err("hierarchy contains a cycle".into());
    }
    Ok(Structure {
        children,
        parents,
        nodes,
        order,
    })
}

/// Grouped (cross-classified) structures: every aggregate is the sum of a set of leaves, so a
/// leaf may belong to several aggregates (region totals and product totals, say).
fn groups(aggregates: &[Aggregate]) -> Result<Structure, String> {
    let mut children = BTreeMap::new();
    let mut seen_sets = BTreeMap::new();
    for a in aggregates {
        if a.id.trim().is_empty() || a.leaves.iter().any(|l| l.trim().is_empty()) {
            return Err("aggregate and leaf identifiers must not be empty".into());
        }
        let mut leaves = a.leaves.clone();
        leaves.sort();
        leaves.dedup();
        if leaves.is_empty() || leaves.len() != a.leaves.len() {
            return Err(format!(
                "aggregate '{}' needs distinct, non-empty leaves",
                a.id
            ));
        }
        if let Some(other) = seen_sets.insert(leaves.clone(), a.id.clone()) {
            return Err(format!(
                "aggregates '{other}' and '{}' sum the same leaves",
                a.id
            ));
        }
        if children.insert(a.id.clone(), leaves).is_some() {
            return Err(format!("duplicate aggregate '{}'", a.id));
        }
    }
    let leaves: BTreeSet<String> = children.values().flatten().cloned().collect();
    if let Some(both) = leaves.iter().find(|l| children.contains_key(*l)) {
        return Err(format!(
            "'{both}' is both a leaf and an aggregate; aggregates sum leaves only"
        ));
    }
    let order: Vec<String> = leaves.iter().chain(children.keys()).cloned().collect();
    Ok(Structure {
        nodes: order.iter().cloned().collect(),
        children,
        parents: BTreeMap::new(),
        order,
    })
}

/// Kept for callers of the first slice: identical to [`reconcile`].
pub fn bottom_up(request: &ReconcileRequest) -> Result<Reconciliation, String> {
    reconcile(request)
}

/// Reconcile forecasts through a closed, non-overlapping hierarchy. Multiple roots are allowed;
/// cycles, duplicate edges, multiple parents, missing/extra series, unaligned axes, inconsistent
/// path shapes, nonfinite values and overflowing sums fail without partial totals.
pub fn reconcile(request: &ReconcileRequest) -> Result<Reconciliation, String> {
    if !(request.interval > 0.0 && request.interval < 1.0) {
        return Err("interval must be strictly between 0 and 1".into());
    }
    let grouped = !request.aggregates.is_empty();
    let Structure {
        children,
        parents,
        nodes,
        order,
    } = match (request.hierarchy.is_empty(), grouped) {
        (false, false) => tree(&request.hierarchy)?,
        (true, true) => {
            if matches!(request.method, Method::TopDown | Method::MiddleOut) {
                return Err(format!(
                    "{} needs a tree (parent/child edges); grouped structures support bottom_up and the projection methods",
                    request.method.name()
                ));
            }
            groups(&request.aggregates)?
        }
        (true, false) => {
            return Err(
                "reconciliation needs parent/child `hierarchy` edges or grouped `aggregates`"
                    .into(),
            );
        }
        (false, true) => return Err("give either `hierarchy` or `aggregates`, not both".into()),
    };
    let bottom_up = request.method == Method::BottomUp;
    let mut inputs = BTreeMap::new();
    for leaf in &request.series {
        if inputs.insert(leaf.id.as_str(), leaf).is_some() {
            return Err(format!("duplicate forecast '{}'", leaf.id));
        }
        if !nodes.contains(&leaf.id) {
            return Err(format!("forecast '{}' is not in the hierarchy", leaf.id));
        }
        if bottom_up && children.contains_key(&leaf.id) {
            return Err(format!("forecast '{}' is not a hierarchy leaf", leaf.id));
        }
    }
    for id in nodes
        .iter()
        .filter(|n| !bottom_up || !children.contains_key(*n))
    {
        if !inputs.contains_key(id.as_str()) {
            return Err(if bottom_up {
                format!("missing leaf forecast '{id}'")
            } else {
                format!(
                    "missing base forecast '{id}' ({} needs every node)",
                    request.method.name()
                )
            });
        }
    }
    let first = request.series.first().ok_or("missing leaf forecasts")?;
    let horizon = first.labels.len();
    let samples = first.paths.len();
    let mut labels = HashSet::new();
    if horizon == 0
        || first
            .labels
            .iter()
            .any(|l| l.trim().is_empty() || !labels.insert(l))
    {
        return Err("forecast labels must be non-empty and unique".into());
    }
    let values_per_period = samples.checked_add(if samples > 0 { 3 } else { 1 });
    let output_values = nodes
        .len()
        .checked_mul(horizon)
        .and_then(|n| values_per_period.and_then(|m| n.checked_mul(m)));
    if output_values.is_none_or(|n| n > MAX_OUTPUT_VALUES) {
        return Err("reconciled output exceeds the 16000000-value memory budget".into());
    }
    for leaf in &request.series {
        if leaf.labels != first.labels || leaf.forecast.len() != horizon {
            return Err(format!(
                "forecast '{}' has an unaligned time axis or horizon",
                leaf.id
            ));
        }
        if leaf.paths.len() != samples || leaf.paths.iter().any(|p| p.len() != horizon) {
            return Err(format!(
                "forecast '{}' has inconsistent joint path dimensions",
                leaf.id
            ));
        }
        if leaf
            .forecast
            .iter()
            .chain(leaf.paths.iter().flatten())
            .any(|v| !v.is_finite())
        {
            return Err(format!("forecast '{}' contains a nonfinite value", leaf.id));
        }
    }
    let leaf_ids: Vec<&String> = nodes
        .iter()
        .filter(|n| !children.contains_key(*n))
        .collect();
    let mut leaves: BTreeMap<&str, (Vec<f64>, Vec<Vec<f64>>)> = match request.method {
        Method::BottomUp => leaf_ids
            .iter()
            .map(|id| {
                let leaf = inputs[id.as_str()];
                (id.as_str(), (leaf.forecast.clone(), leaf.paths.clone()))
            })
            .collect(),
        Method::TopDown | Method::MiddleOut => {
            let level = match request.method {
                Method::TopDown => 0,
                _ => request
                    .level
                    .ok_or("middle_out needs `level` (0 = roots)")?,
            };
            proportions(&leaf_ids, &parents, &children, &inputs, level, horizon)?
        }
        method => project(
            method,
            &nodes,
            &leaf_ids,
            &children,
            &order,
            &inputs,
            horizon,
            samples,
            request.non_negative,
        )?,
    };
    if request.non_negative && !is_projection(request.method) {
        // Set negative leaf values to zero; parents are sums of leaves, so stay coherent.
        for v in leaves
            .values_mut()
            .flat_map(|(points, rows)| points.iter_mut().chain(rows.iter_mut().flatten()))
        {
            if *v < 0.0 {
                *v = 0.0;
            }
        }
    }
    let mut totals: BTreeMap<String, ReconciledSeries> = BTreeMap::new();
    for id in order {
        let descendants = children.get(&id).cloned().unwrap_or_default();
        let (forecast, paths) = match leaves.get(id.as_str()) {
            Some((points, rows)) => {
                if points
                    .iter()
                    .chain(rows.iter().flatten())
                    .any(|v| !v.is_finite())
                {
                    return Err(format!("reconciliation is not finite at '{id}'"));
                }
                (points.clone(), rows.clone())
            }
            None => {
                let mut forecast = vec![0.0; horizon];
                let mut paths = vec![vec![0.0; horizon]; samples];
                for child in &descendants {
                    let child = &totals[child];
                    for (total, value) in forecast.iter_mut().zip(&child.forecast) {
                        *total += value;
                    }
                    for (total, row) in paths.iter_mut().zip(&child.paths) {
                        for (total, value) in total.iter_mut().zip(row) {
                            *total += value;
                        }
                    }
                }
                if forecast
                    .iter()
                    .chain(paths.iter().flatten())
                    .any(|v| !v.is_finite())
                {
                    return Err(format!("bottom-up sum overflows at '{id}'"));
                }
                (forecast, paths)
            }
        };
        let (lower, upper) = if samples == 0 {
            (None, None)
        } else {
            let lo = (1.0 - request.interval) / 2.0;
            let mut lower = Vec::with_capacity(horizon);
            let mut upper = Vec::with_capacity(horizon);
            for k in 0..horizon {
                let mut values: Vec<f64> = paths.iter().map(|p| p[k]).collect();
                values.sort_by(f64::total_cmp);
                let low = eightball_stats::percentile(&values, lo);
                let high = eightball_stats::percentile(&values, 1.0 - lo);
                if !low.is_finite() || !high.is_finite() {
                    return Err(format!("interval calculation overflows at '{id}'"));
                }
                lower.push(low);
                upper.push(high);
            }
            (Some(lower), Some(upper))
        };
        let base = (!bottom_up).then(|| inputs[id.as_str()].forecast.clone());
        totals.insert(
            id.clone(),
            ReconciledSeries {
                id,
                children: descendants,
                base,
                forecast,
                paths,
                lower,
                upper,
            },
        );
    }
    let mut notes = vec![if samples == 0 {
        "Point totals only: joint paths were not supplied, so no aggregate intervals are inferred."
            .to_string()
    } else {
        "Intervals are empirical quantiles of caller-supplied joint scenario rows, mapped through the same reconciliation; cross-series dependence is not estimated.".to_string()
    }];
    match request.method {
        Method::TopDown | Method::MiddleOut => notes.push(
            "Forecast proportions come from the base point forecasts at each period; scenario rows of each anchor are split with the same proportions.".into(),
        ),
        Method::Ols | Method::WlsStruct | Method::WlsVar | Method::MintShrink => notes.push(
            "Projection reconciliation: leaf values minimise the weighted adjustment to every node's base forecast, then parents are sums.".into(),
        ),
        Method::BottomUp => {}
    }
    if request.non_negative {
        notes.push(if is_projection(request.method) {
            "Non-negative: leaves solve the same weighted adjustment subject to leaves ≥ 0 (Wickramasuriya, Turlach & Hyndman, 2020), so every node and scenario row is ≥ 0 and coherent."
        } else {
            "Non-negative: negative leaf values are set to zero before parents are summed, so every node and scenario row is ≥ 0 and coherent."
        }
        .into());
    }
    Ok(Reconciliation {
        method: request.method.name(),
        labels: first.labels.clone(),
        interval: (samples > 0).then_some(request.interval),
        series: totals.into_values().collect(),
        notes,
    })
}

type LeafValues<'a> = BTreeMap<&'a str, (Vec<f64>, Vec<Vec<f64>>)>;

fn is_projection(method: Method) -> bool {
    matches!(
        method,
        Method::Ols | Method::WlsStruct | Method::WlsVar | Method::MintShrink
    )
}

/// Top-down / middle-out by forecast proportions. Leaves at or above `level` keep their base.
fn proportions<'a>(
    leaves: &[&'a String],
    parents: &BTreeMap<String, String>,
    children: &BTreeMap<String, Vec<String>>,
    inputs: &BTreeMap<&str, &LeafForecast>,
    level: usize,
    horizon: usize,
) -> Result<LeafValues<'a>, String> {
    let max_depth = leaves
        .iter()
        .map(|l| ancestry(l, parents).len() - 1)
        .max()
        .unwrap_or(0);
    if level > max_depth {
        return Err(format!(
            "level {level} is deeper than the hierarchy (deepest leaf: {max_depth})"
        ));
    }
    let mut out = BTreeMap::new();
    for leaf in leaves {
        // Root first … leaf last.
        let chain = ancestry(leaf, parents);
        if chain.len() - 1 <= level {
            let base = inputs[leaf.as_str()];
            out.insert(leaf.as_str(), (base.forecast.clone(), base.paths.clone()));
            continue;
        }
        let mut share = vec![1.0; horizon];
        for pair in chain[level..].windows(2) {
            let (parent, node) = (pair[0], pair[1]);
            for (k, s) in share.iter_mut().enumerate() {
                let mut total = 0.0;
                for sibling in &children[parent] {
                    let v = inputs[sibling.as_str()].forecast[k];
                    if v < 0.0 {
                        return Err(format!(
                            "forecast proportions need non-negative base forecasts ('{sibling}' is negative)"
                        ));
                    }
                    total += v;
                }
                if total <= 0.0 {
                    return Err(format!(
                        "children of '{parent}' sum to zero at period {}; proportions are undefined",
                        k + 1
                    ));
                }
                *s *= inputs[node].forecast[k] / total;
            }
        }
        let anchor = inputs[chain[level]];
        let points = anchor
            .forecast
            .iter()
            .zip(&share)
            .map(|(v, s)| v * s)
            .collect();
        let rows = anchor
            .paths
            .iter()
            .map(|row| row.iter().zip(&share).map(|(v, s)| v * s).collect())
            .collect();
        out.insert(leaf.as_str(), (points, rows));
    }
    Ok(out)
}

fn ancestry<'a>(node: &'a str, parents: &'a BTreeMap<String, String>) -> Vec<&'a str> {
    let mut chain = vec![node];
    while let Some(p) = parents.get(*chain.last().expect("non-empty")) {
        chain.push(p.as_str());
    }
    chain.reverse();
    chain
}

/// Lower-triangular Cholesky factor of a symmetric positive-definite matrix.
fn cholesky(mut a: Vec<Vec<f64>>) -> Result<Vec<Vec<f64>>, String> {
    let n = a.len();
    for j in 0..n {
        let d = a[j][j] - (0..j).map(|k| a[j][k] * a[j][k]).sum::<f64>();
        if !(d > 0.0) || !d.is_finite() {
            return Err("weight matrix is not positive definite".into());
        }
        let d = d.sqrt();
        a[j][j] = d;
        for i in j + 1..n {
            let v = (a[i][j] - (0..j).map(|k| a[i][k] * a[j][k]).sum::<f64>()) / d;
            a[i][j] = v;
        }
        for v in a[j].iter_mut().skip(j + 1) {
            *v = 0.0;
        }
    }
    Ok(a)
}

/// Solve L Lᵀ x = b.
fn solve(l: &[Vec<f64>], b: &[f64]) -> Vec<f64> {
    let n = b.len();
    let mut y = b.to_vec();
    for i in 0..n {
        y[i] = (y[i] - (0..i).map(|k| l[i][k] * y[k]).sum::<f64>()) / l[i][i];
    }
    for i in (0..n).rev() {
        y[i] = (y[i] - (i + 1..n).map(|k| l[k][i] * y[k]).sum::<f64>()) / l[i][i];
    }
    y
}

/// min ½ xᵀAx − cᵀx subject to x ≥ 0, for symmetric positive-definite A. With A = SᵀW⁻¹S and
/// c = SᵀW⁻¹ŷ this is non-negative reconciliation as posed by Wickramasuriya, Turlach &
/// Hyndman (2020). Solved exactly with the Lawson & Hanson (1974) active-set NNLS iteration on
/// these normal equations, started from the positive part of the unconstrained solution.
fn nonnegative_qp(a: &[Vec<f64>], c: &[f64], unconstrained: &[f64]) -> Result<Vec<f64>, String> {
    let m = c.len();
    let face = |passive: &[bool]| -> Result<Vec<f64>, String> {
        let idx: Vec<usize> = (0..m).filter(|&j| passive[j]).collect();
        let sub = idx
            .iter()
            .map(|&i| idx.iter().map(|&j| a[i][j]).collect())
            .collect();
        let rhs: Vec<f64> = idx.iter().map(|&i| c[i]).collect();
        let mut z = vec![0.0; m];
        for (&i, v) in idx.iter().zip(solve(&cholesky(sub)?, &rhs)) {
            z[i] = v;
        }
        Ok(z)
    };
    let tol = 1e-10 * c.iter().fold(1.0_f64, |s, v| s.max(v.abs()));
    let mut x: Vec<f64> = unconstrained
        .iter()
        .map(|v| if *v > 0.0 { *v } else { 0.0 })
        .collect();
    let mut passive: Vec<bool> = x.iter().map(|v| *v > 0.0).collect();
    for _ in 0..3 * m + 30 {
        let z = face(&passive)?;
        // Step from x toward the face optimum until the first passive leaf reaches zero.
        let blocked = (0..m)
            .filter(|&j| passive[j] && z[j] <= 0.0)
            .map(|j| {
                (
                    if x[j] > 0.0 {
                        x[j] / (x[j] - z[j])
                    } else {
                        0.0
                    },
                    j,
                )
            })
            .min_by(|p, q| p.0.total_cmp(&q.0));
        if let Some((alpha, first)) = blocked {
            for j in (0..m).filter(|&j| passive[j]) {
                x[j] += alpha * (z[j] - x[j]);
            }
            x[first] = 0.0;
            for j in 0..m {
                if passive[j] && x[j] <= 0.0 {
                    x[j] = 0.0;
                    passive[j] = false;
                }
            }
            continue;
        }
        x = z;
        // KKT: stop when no bound leaf has a positive gradient c − Ax.
        let enter = (0..m)
            .filter(|&j| !passive[j])
            .map(|j| {
                (
                    c[j] - a[j].iter().zip(&x).map(|(p, q)| p * q).sum::<f64>(),
                    j,
                )
            })
            .max_by(|p, q| p.0.total_cmp(&q.0));
        match enter {
            Some((w, j)) if w > tol => passive[j] = true,
            _ => return Ok(x),
        }
    }
    Err("non-negative reconciliation did not converge".into())
}

/// Shrinkage covariance of residuals toward its diagonal, as in R `hts::shrink.estim`
/// (Schäfer & Strimmer, 2005): uncentred covariance, λ from correlation-estimate variances.
pub fn shrink_covariance(residuals: &[Vec<f64>]) -> (Vec<Vec<f64>>, f64) {
    let p = residuals.len();
    let n = residuals[0].len() as f64;
    let cov: Vec<Vec<f64>> = (0..p)
        .map(|i| {
            (0..p)
                .map(|j| {
                    residuals[i]
                        .iter()
                        .zip(&residuals[j])
                        .map(|(a, b)| a * b)
                        .sum::<f64>()
                        / n
                })
                .collect()
        })
        .collect();
    let sd: Vec<f64> = (0..p).map(|i| cov[i][i].sqrt()).collect();
    let xs: Vec<Vec<f64>> = (0..p)
        .map(|i| residuals[i].iter().map(|v| v / sd[i]).collect())
        .collect();
    let (mut v_sum, mut d_sum) = (0.0, 0.0);
    for i in 0..p {
        for j in 0..p {
            if i == j {
                continue;
            }
            let s1: f64 = xs[i].iter().zip(&xs[j]).map(|(a, b)| (a * b).powi(2)).sum();
            let s2: f64 = xs[i].iter().zip(&xs[j]).map(|(a, b)| a * b).sum();
            v_sum += (s1 - s2 * s2 / n) / (n * (n - 1.0));
            d_sum += (cov[i][j] / (sd[i] * sd[j])).powi(2);
        }
    }
    let lambda = if d_sum > 0.0 {
        (v_sum / d_sum).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let w = (0..p)
        .map(|i| {
            (0..p)
                .map(|j| {
                    if i == j {
                        cov[i][j]
                    } else {
                        (1.0 - lambda) * cov[i][j]
                    }
                })
                .collect()
        })
        .collect();
    (w, lambda)
}

/// MinT-family projection: leaves = (Sᵀ W⁻¹ S)⁻¹ Sᵀ W⁻¹ ŷ for every period and scenario row.
#[allow(clippy::too_many_arguments, clippy::needless_range_loop)] // index form mirrors the matrix math
fn project<'a>(
    method: Method,
    nodes: &BTreeSet<String>,
    leaves: &[&'a String],
    children: &BTreeMap<String, Vec<String>>,
    order: &[String],
    inputs: &BTreeMap<&str, &LeafForecast>,
    horizon: usize,
    samples: usize,
    non_negative: bool,
) -> Result<LeafValues<'a>, String> {
    let (n, m) = (nodes.len(), leaves.len());
    if m > MAX_PROJECTION_LEAVES || n > MAX_PROJECTION_NODES {
        return Err(format!(
            "{} supports up to {MAX_PROJECTION_LEAVES} leaves and {MAX_PROJECTION_NODES} nodes (got {m} and {n}); use bottom-up or top-down",
            method.name()
        ));
    }
    let node_list: Vec<&String> = nodes.iter().collect();
    let leaf_index: BTreeMap<&str, usize> = leaves
        .iter()
        .enumerate()
        .map(|(i, l)| (l.as_str(), i))
        .collect();
    // Leaves under each node (leaf-first order guarantees children are done first).
    let mut under: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for id in order {
        let list = match children.get(id) {
            None => vec![leaf_index[id.as_str()]],
            Some(kids) => kids
                .iter()
                .flat_map(|k| under[k.as_str()].clone())
                .collect(),
        };
        under.insert(id.as_str(), list);
    }
    let rows: Vec<&Vec<usize>> = node_list.iter().map(|id| &under[id.as_str()]).collect();
    // P = W⁻¹ S as dense rows (n × m).
    let p: Vec<Vec<f64>> = match method {
        Method::MintShrink => {
            if n > MAX_SHRINK_NODES {
                return Err(format!(
                    "mint_shrink supports up to {MAX_SHRINK_NODES} nodes"
                ));
            }
            let res: Vec<Vec<f64>> = node_list
                .iter()
                .map(|id| inputs[id.as_str()].residuals.clone())
                .collect();
            let t = res[0].len();
            if t < 3
                || res
                    .iter()
                    .any(|r| r.len() != t || r.iter().any(|v| !v.is_finite()))
            {
                return Err(
                    "mint_shrink needs at least 3 finite residuals per node, aligned across nodes"
                        .into(),
                );
            }
            if res.iter().any(|r| r.iter().all(|v| *v == 0.0)) {
                return Err("mint_shrink needs non-zero residuals for every node".into());
            }
            let (w, _) = shrink_covariance(&res);
            let l = cholesky(w)?;
            let mut p = vec![vec![0.0; m]; n];
            for j in 0..m {
                let col: Vec<f64> = rows
                    .iter()
                    .map(|r| if r.contains(&j) { 1.0 } else { 0.0 })
                    .collect();
                for (i, v) in solve(&l, &col).into_iter().enumerate() {
                    p[i][j] = v;
                }
            }
            p
        }
        _ => {
            let weights: Vec<f64> = node_list
                .iter()
                .zip(&rows)
                .map(|(id, r)| match method {
                    Method::Ols => Ok(1.0),
                    Method::WlsStruct => Ok(r.len() as f64),
                    _ => {
                        let res = &inputs[id.as_str()].residuals;
                        let ms = res.iter().map(|v| v * v).sum::<f64>() / res.len() as f64;
                        if res.len() < 2 || !(ms > 0.0) || !ms.is_finite() {
                            Err(format!(
                                "wls_var needs at least 2 finite, non-zero residuals for '{id}'"
                            ))
                        } else {
                            Ok(ms)
                        }
                    }
                })
                .collect::<Result<_, String>>()?;
            rows.iter()
                .zip(&weights)
                .map(|(r, w)| {
                    let mut row = vec![0.0; m];
                    for &j in r.iter() {
                        row[j] = 1.0 / w;
                    }
                    row
                })
                .collect()
        }
    };
    // A = Sᵀ P (m × m), using S's sparsity.
    let mut a = vec![vec![0.0; m]; m];
    for (r, prow) in rows.iter().zip(&p) {
        for &i in r.iter() {
            for (aij, pv) in a[i].iter_mut().zip(prow) {
                *aij += pv;
            }
        }
    }
    let gram = non_negative.then(|| a.clone());
    let l = cholesky(a)?;
    let dense = method == Method::MintShrink;
    let map = |y: &dyn Fn(&str) -> f64| -> Result<Vec<f64>, String> {
        // b = Pᵀ ŷ; diagonal weights only touch each node's own leaves.
        let mut b = vec![0.0; m];
        for ((id, prow), r) in node_list.iter().zip(&p).zip(&rows) {
            let v = y(id.as_str());
            if dense {
                b.iter_mut().zip(prow).for_each(|(bj, pj)| *bj += pj * v);
            } else {
                r.iter().for_each(|&j| b[j] += prow[j] * v);
            }
        }
        let x = solve(&l, &b);
        match &gram {
            Some(a) if x.iter().any(|v| *v < 0.0) => nonnegative_qp(a, &b, &x),
            _ => Ok(x),
        }
    };
    let mut points = vec![vec![0.0; horizon]; m];
    let mut paths = vec![vec![vec![0.0; horizon]; samples]; m];
    for k in 0..horizon {
        for (j, v) in map(&|id| inputs[id].forecast[k])?.into_iter().enumerate() {
            points[j][k] = v;
        }
        for s in 0..samples {
            for (j, v) in map(&|id| inputs[id].paths[s][k])?.into_iter().enumerate() {
                paths[j][s][k] = v;
            }
        }
    }
    Ok(leaves
        .iter()
        .zip(points.into_iter().zip(paths))
        .map(|(id, v)| (id.as_str(), v))
        .collect())
}

/// Hierarchy edges from a JSON array of `{parent, child}` or a two-column CSV.
pub fn read_edges(path: &std::path::Path) -> Result<Vec<Edge>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if text.trim_start().starts_with('[') {
        return serde_json::from_str(&text).map_err(|e| format!("hierarchy JSON: {e}"));
    }
    let mut edges = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with('#')
            || (i == 0 && line.eq_ignore_ascii_case("parent,child"))
        {
            continue;
        }
        let (p, c) = line
            .split_once(',')
            .ok_or_else(|| format!("hierarchy line {}: expected parent,child", i + 1))?;
        edges.push(Edge {
            parent: p.trim().into(),
            child: c.trim().into(),
        });
    }
    Ok(edges)
}
