//! Hierarchical forecasting from data: build every aggregate from the leaf histories, forecast
//! every node, simulate *joint* sample paths, and reconcile.
//!
//! Joint paths use a block bootstrap of one-step in-sample residuals drawn at the **same
//! historical dates** for every node (Panagiotelis et al., 2023). This keeps the cross-series
//! and serial dependence that the residuals show, without assuming a dependence model. The
//! same time-aligned residuals feed MinT's covariance, and every scenario row is reconciled
//! with the same map as the point forecasts, so aggregate intervals are coherent.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::panel::{PanelInput, forecast_panel};
use crate::reconcile::{self, Aggregate, Edge, LeafForecast, ReconcileRequest, Reconciliation};
use crate::{Forecast, Method, Options, methods};

/// How leaves combine into aggregates.
#[derive(Debug, Clone)]
pub enum Structure {
    /// Parent/child edges over the leaf ids (a strict tree or forest).
    Tree(Vec<Edge>),
    /// Leaves identified by key values. `nested` keys form a tree (total → k1 → k1/k2 …);
    /// crossed keys aggregate every subset of keys (total, each key alone, combinations).
    Keys {
        keys: Vec<String>,
        values: BTreeMap<String, BTreeMap<String, String>>,
        crossed: bool,
    },
}

pub struct Request<'a> {
    /// Leaf histories on one common time grid.
    pub leaves: Vec<PanelInput<'a>>,
    pub structure: Structure,
    /// Future period labels (length = horizon).
    pub labels: Vec<String>,
    pub method: reconcile::Method,
    pub level: Option<usize>,
    pub options: Options,
    /// Joint sample paths (0 = point forecasts only).
    pub paths: usize,
    /// Constrain reconciled forecasts and paths to be ≥ 0.
    pub non_negative: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct NodeForecast {
    pub id: String,
    /// Leaves this node sums (a leaf lists itself).
    pub leaves: usize,
    pub method: String,
    pub validation: crate::Metrics,
}

#[derive(Debug, Clone, Serialize)]
pub struct Joint {
    pub paths: usize,
    /// Residual block length (the horizon when enough common dates exist).
    pub block: usize,
    /// Number of historical dates where every node has a residual.
    pub dates: usize,
    pub first_date: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct HierarchyForecast {
    pub nodes: Vec<NodeForecast>,
    pub reconciliation: Reconciliation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joint: Option<Joint>,
    pub notes: Vec<String>,
}

/// Aggregate definitions: (aggregate id, its leaves) plus the edges/aggregates to reconcile.
type Built = (Vec<(String, Vec<String>)>, Vec<Edge>, Vec<Aggregate>);

fn build(structure: &Structure, leaf_ids: &BTreeSet<String>) -> Result<Built, String> {
    match structure {
        Structure::Tree(edges) => {
            let t = reconcile::tree(edges)?;
            let tree_leaves: BTreeSet<String> = t
                .nodes
                .iter()
                .filter(|n| !t.children.contains_key(*n))
                .cloned()
                .collect();
            if let Some(missing) = tree_leaves.difference(leaf_ids).next() {
                return Err(format!("hierarchy leaf '{missing}' has no data"));
            }
            if let Some(extra) = leaf_ids.difference(&tree_leaves).next() {
                return Err(format!("series '{extra}' is not a leaf of the hierarchy"));
            }
            let mut under: BTreeMap<String, Vec<String>> = BTreeMap::new();
            let mut aggs = Vec::new();
            for id in &t.order {
                let list = match t.children.get(id) {
                    None => vec![id.clone()],
                    Some(kids) => {
                        let l: Vec<String> = kids.iter().flat_map(|k| under[k].clone()).collect();
                        aggs.push((id.clone(), l.clone()));
                        l
                    }
                };
                under.insert(id.clone(), list);
            }
            Ok((aggs, edges.clone(), vec![]))
        }
        Structure::Keys {
            keys,
            values,
            crossed,
        } => {
            if keys.is_empty() {
                return Err("give at least one key".into());
            }
            let name = |subset: &[usize], vals: &BTreeMap<String, String>| -> String {
                if subset.is_empty() {
                    return "total".into();
                }
                subset
                    .iter()
                    .map(|&i| format!("{}={}", keys[i], vals[&keys[i]]))
                    .collect::<Vec<_>>()
                    .join("/")
            };
            // Key subsets that define aggregates (proper prefixes when nested; every proper
            // subset when crossed), shortest first.
            let n = keys.len();
            let subsets: Vec<Vec<usize>> = if *crossed {
                let mut v: Vec<Vec<usize>> = (0..(1usize << n) - 1)
                    .map(|mask| (0..n).filter(|i| mask & (1 << i) != 0).collect())
                    .collect();
                v.sort_by_key(Vec::len);
                v
            } else {
                (0..n).map(|len| (0..len).collect()).collect()
            };
            let mut groups: BTreeMap<String, (usize, Vec<String>)> = BTreeMap::new();
            for leaf in leaf_ids {
                let vals = values
                    .get(leaf)
                    .ok_or_else(|| format!("series '{leaf}' has no key values"))?;
                if keys.iter().any(|k| !vals.contains_key(k)) {
                    return Err(format!("series '{leaf}' is missing a key value"));
                }
                for s in &subsets {
                    groups
                        .entry(name(s, vals))
                        .or_insert((s.len(), vec![]))
                        .1
                        .push(leaf.clone());
                }
            }
            if let Some(clash) = groups.keys().find(|g| leaf_ids.contains(*g)) {
                return Err(format!(
                    "aggregate name '{clash}' collides with a series id"
                ));
            }
            if *crossed {
                let aggs: Vec<(String, Vec<String>)> =
                    groups.into_iter().map(|(k, (_, l))| (k, l)).collect();
                let aggregates = aggs
                    .iter()
                    .map(|(id, l)| Aggregate {
                        id: id.clone(),
                        leaves: l.clone(),
                    })
                    .collect();
                Ok((aggs, vec![], aggregates))
            } else {
                // Nested: each node's parent is the node one key shorter.
                let mut edges = Vec::new();
                for leaf in leaf_ids {
                    let vals = &values[leaf];
                    let chain: Vec<String> = (0..n)
                        .map(|len| name(&(0..len).collect::<Vec<_>>(), vals))
                        .chain([leaf.clone()])
                        .collect();
                    for w in chain.windows(2) {
                        let e = Edge {
                            parent: w[0].clone(),
                            child: w[1].clone(),
                        };
                        if !edges
                            .iter()
                            .any(|x: &Edge| x.parent == e.parent && x.child == e.child)
                        {
                            edges.push(e);
                        }
                    }
                }
                let aggs = groups.into_iter().map(|(k, (_, l))| (k, l)).collect();
                Ok((aggs, edges, vec![]))
            }
        }
    }
}

/// One-step residuals aligned with history: history − fitted (NaN where undefined).
fn residuals(f: &Forecast) -> Vec<f64> {
    f.history
        .iter()
        .zip(&f.fitted)
        .map(|(a, p)| if p.is_finite() { a - p } else { f64::NAN })
        .collect()
}

/// Paths of a node's chosen model, driven by the shared residual draws.
fn node_paths(
    f: &Forecast,
    h: usize,
    n: usize,
    shock: &dyn Fn(usize, usize) -> f64,
) -> Result<Vec<Vec<f64>>, String> {
    if f.best.method == Method::LearnedEnsemble {
        let l = f
            .ensemble
            .as_ref()
            .ok_or("learned ensemble details missing")?;
        let members: Vec<Vec<Vec<f64>>> = l
            .members
            .iter()
            .map(|m| {
                let spec = &f
                    .ranking
                    .iter()
                    .find(|r| r.method == *m)
                    .ok_or("ensemble member missing")?
                    .spec;
                Ok(methods::paths_with(spec, &f.history, h, n, shock))
            })
            .collect::<Result<_, String>>()?;
        return Ok((0..n)
            .map(|p| {
                (0..h)
                    .map(|k| {
                        l.weights[k]
                            .iter()
                            .zip(&members)
                            .map(|(w, m)| w * m[p][k])
                            .sum()
                    })
                    .collect()
            })
            .collect());
    }
    if matches!(
        f.best.method,
        Method::Regression | Method::ChronosBolt | Method::Ensemble
    ) {
        return Err(format!(
            "{} cannot be simulated jointly; choose classical methods",
            f.best.label
        ));
    }
    Ok(methods::paths_with(&f.best.spec, &f.history, h, n, shock))
}

pub fn forecast(req: &Request) -> Result<HierarchyForecast, String> {
    let h = req.options.horizon;
    if req.labels.len() != h {
        return Err("future labels must match the horizon".into());
    }
    // Data rows for a tree's internal nodes are ignored: aggregates are sums of leaves.
    let mut notes = vec![];
    let internal: BTreeSet<String> = match &req.structure {
        Structure::Tree(edges) => edges.iter().map(|e| e.parent.clone()).collect(),
        Structure::Keys { .. } => BTreeSet::new(),
    };
    let leaves: Vec<&PanelInput> = req
        .leaves
        .iter()
        .filter(|l| !internal.contains(l.id))
        .collect();
    let ignored: Vec<&str> = req
        .leaves
        .iter()
        .filter(|l| internal.contains(l.id))
        .map(|l| l.id)
        .collect();
    if !ignored.is_empty() {
        notes.push(format!(
            "data for aggregate node(s) {} ignored; aggregates are sums of their leaves",
            ignored.join(", ")
        ));
    }
    let n = leaves
        .first()
        .map(|l| l.values.len())
        .ok_or("no leaf series")?;
    if leaves.iter().any(|l| l.values.len() != n) {
        return Err("every leaf needs the same time grid; fill or resample first".into());
    }
    let leaf_ids: BTreeSet<String> = leaves.iter().map(|l| l.id.to_string()).collect();
    if leaf_ids.len() != leaves.len() {
        return Err("duplicate leaf ids".into());
    }
    let (aggs, edges, aggregates) = build(&req.structure, &leaf_ids)?;
    let leaf_values: BTreeMap<&str, &[Option<f64>]> =
        leaves.iter().map(|l| (l.id, l.values)).collect();
    let sums: Vec<Vec<Option<f64>>> = aggs
        .iter()
        .map(|(_, members)| {
            (0..n)
                .map(|t| {
                    members
                        .iter()
                        .map(|m| leaf_values[m.as_str()][t])
                        .sum::<Option<f64>>()
                })
                .collect()
        })
        .collect();
    let bottom_up = req.method == reconcile::Method::BottomUp;
    let hint = leaves[0].period_hint;
    let mut inputs: Vec<PanelInput> = leaves
        .iter()
        .map(|l| PanelInput {
            id: l.id,
            values: l.values,
            period_hint: l.period_hint,
        })
        .collect();
    if !bottom_up {
        inputs.extend(aggs.iter().zip(&sums).map(|((id, _), v)| PanelInput {
            id,
            values: v,
            period_hint: hint,
        }));
    }
    let opts = Options {
        paths: 10,
        ..req.options.clone()
    };
    let panel = forecast_panel(&inputs, &opts)?;
    let mut fcs: Vec<(&str, &Forecast)> = Vec::new();
    for e in &panel.entries {
        match &e.forecast {
            Some(f) => fcs.push((&e.id, f)),
            None => {
                return Err(format!(
                    "cannot forecast '{}': {}",
                    e.id,
                    e.error.as_deref().unwrap_or("unknown error")
                ));
            }
        }
    }
    // Common residual dates: the longest run at the end where every node has a residual.
    let res: Vec<Vec<f64>> = fcs.iter().map(|(_, f)| residuals(f)).collect();
    let first = (0..n)
        .rev()
        .take_while(|&t| res.iter().all(|r| r[t].is_finite()))
        .last();
    let mut joint = None;
    let (window, start) = match first {
        Some(t0) => (n - t0, t0),
        None => (0, n),
    };
    let shared: Vec<Vec<Vec<f64>>> = if req.paths > 0 {
        if window < 2 {
            return Err(
                "joint paths need at least 2 historical dates where every node has a residual"
                    .into(),
            );
        }
        let block = h.min(window);
        let stream = eightball_stats::rng::Stream::new(
            req.options.seed,
            eightball_stats::rng::stream_id("forecast/joint"),
        );
        let blocks = h.div_ceil(block);
        // Block starts per path, shared by every node.
        let starts: Vec<Vec<usize>> = (0..req.paths)
            .map(|p| {
                (0..blocks)
                    .map(|b| {
                        let u = stream.uniform((p * blocks + b) as u64, 0);
                        start + ((u * (window - block + 1) as f64) as usize).min(window - block)
                    })
                    .collect()
            })
            .collect();
        joint = Some(Joint {
            paths: req.paths,
            block,
            dates: window,
            first_date: start,
        });
        notes.push(format!(
            "joint paths: residual blocks of {block} consecutive periods drawn at the same dates for every node ({window} common dates)"
        ));
        fcs.iter()
            .zip(&res)
            .map(|((_, f), r)| {
                // Centred over the common dates the blocks are drawn from.
                let r = methods::centred(r[start..].to_vec());
                node_paths(f, h, req.paths, &|p, k| {
                    r[starts[p][k / block] + k % block - start]
                })
            })
            .collect::<Result<_, _>>()?
    } else {
        vec![vec![]; fcs.len()]
    };
    let with_residuals = matches!(
        req.method,
        reconcile::Method::WlsVar | reconcile::Method::MintShrink
    );
    if with_residuals && window < 3 {
        return Err(format!(
            "{} needs at least 3 common residual dates",
            req.method.name()
        ));
    }
    let series = fcs
        .iter()
        .zip(shared)
        .zip(&res)
        .map(|(((id, f), paths), r)| LeafForecast {
            id: id.to_string(),
            labels: req.labels.clone(),
            forecast: f.forecast.clone(),
            paths,
            residuals: if with_residuals {
                r[start..].to_vec()
            } else {
                vec![]
            },
        })
        .collect();
    let mut reconciliation = reconcile::reconcile(&ReconcileRequest {
        hierarchy: edges,
        aggregates,
        series,
        interval: req.options.interval,
        method: req.method,
        level: req.level,
        non_negative: req.non_negative,
    })?;
    // The reconciler's generic note assumes caller-supplied paths; here dependence comes from
    // the shared-date bootstrap.
    reconciliation
        .notes
        .retain(|n| !n.starts_with("Intervals are empirical quantiles"));
    if req.paths > 0 {
        reconciliation.notes.insert(
            0,
            "Intervals are empirical quantiles of the reconciled joint paths (shared-date residual bootstrap).".into(),
        );
    }
    let size: BTreeMap<&str, usize> = aggs.iter().map(|(id, l)| (id.as_str(), l.len())).collect();
    let nodes = fcs
        .iter()
        .map(|(id, f)| NodeForecast {
            id: id.to_string(),
            leaves: size.get(id).copied().unwrap_or(1),
            method: f.best.label.clone(),
            validation: f.best.validation,
        })
        .collect();
    if !bottom_up {
        notes.push("base forecasts of aggregates come from the summed leaf histories".into());
    }
    Ok(HierarchyForecast {
        nodes,
        reconciliation,
        joint,
        notes,
    })
}
