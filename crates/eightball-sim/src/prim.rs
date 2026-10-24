//! Scenario discovery with PRIM (Friedman & Fisher 1999): find simple boxes in assumption space
//! (ranges on a few assumptions) where an outcome of interest — e.g. a loss — is concentrated.
//!
//! Peeling repeatedly removes the `alpha` share of the remaining trials from the low or high end
//! of whichever assumption raises the share of interesting trials the most, giving a trajectory
//! of boxes from "everything" (coverage 1, low density) to small, dense boxes.

use serde::Serialize;

use crate::{RunOptions, SimError, run};
use eightball_model::Model;

#[derive(Debug, Clone, Serialize)]
pub struct Limit {
    pub assumption: String,
    /// `None` = unrestricted on that side.
    pub min: Option<f64>,
    pub max: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PrimBox {
    /// Share of all interesting trials that fall in the box.
    pub coverage: f64,
    /// Share of the box's trials that are interesting.
    pub density: f64,
    /// Share of all trials in the box.
    pub support: f64,
    /// Only the restricted assumptions.
    pub limits: Vec<Limit>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PrimResult {
    pub output: String,
    /// Description of the outcome of interest, e.g. "profit < 0".
    pub condition: String,
    pub trials: usize,
    /// Share of trials with the outcome (density of the whole space).
    pub base_rate: f64,
    pub trajectory: Vec<PrimBox>,
    /// Suggested box: the densest with coverage ≥ `min_coverage` and at most 3 restrictions.
    pub suggested: Option<usize>,
}

/// PRIM on raw data: `x[j][t]` is assumption j in trial t; `y[t]` marks interesting trials.
pub fn peel(
    names: &[String],
    x: &[Vec<f64>],
    y: &[bool],
    alpha: f64,
    min_support: f64,
) -> Vec<PrimBox> {
    let n = y.len();
    let total_hits = y.iter().filter(|b| **b).count().max(1);
    let mut inside: Vec<usize> = (0..n).collect();
    let mut lo: Vec<Option<f64>> = vec![None; names.len()];
    let mut hi: Vec<Option<f64>> = vec![None; names.len()];
    let snapshot = |inside: &[usize], lo: &[Option<f64>], hi: &[Option<f64>]| {
        let hits = inside.iter().filter(|&&t| y[t]).count();
        PrimBox {
            coverage: hits as f64 / total_hits as f64,
            density: if inside.is_empty() {
                0.0
            } else {
                hits as f64 / inside.len() as f64
            },
            support: inside.len() as f64 / n as f64,
            limits: (0..names.len())
                .filter(|&j| lo[j].is_some() || hi[j].is_some())
                .map(|j| Limit {
                    assumption: names[j].clone(),
                    min: lo[j],
                    max: hi[j],
                })
                .collect(),
        }
    };
    let mut out = vec![snapshot(&inside, &lo, &hi)];
    while (inside.len() as f64) > min_support * n as f64 {
        let k = ((alpha * inside.len() as f64).ceil() as usize).max(1);
        // (density, hits kept, dim, upper side, cut); ties keep more of the interesting trials.
        let mut best: Option<(f64, usize, usize, bool, f64)> = None;
        for (j, col) in x.iter().enumerate() {
            let mut vals: Vec<f64> = inside.iter().map(|&t| col[t]).collect();
            vals.sort_by(f64::total_cmp);
            if vals.first() == vals.last() {
                continue;
            }
            for upper in [false, true] {
                // Remove the k lowest (or highest) values: keep strictly inside the cut.
                let cut = if upper {
                    vals[vals.len() - k]
                } else {
                    vals[k - 1]
                };
                let keep: Vec<usize> = inside
                    .iter()
                    .copied()
                    .filter(|&t| if upper { col[t] < cut } else { col[t] > cut })
                    .collect();
                if keep.is_empty() || keep.len() == inside.len() {
                    continue;
                }
                let hits = keep.iter().filter(|&&t| y[t]).count();
                let d = hits as f64 / keep.len() as f64;
                if best.is_none_or(|b| d > b.0 + 1e-12 || ((d - b.0).abs() <= 1e-12 && hits > b.1))
                {
                    best = Some((d, hits, j, upper, cut));
                }
            }
        }
        let Some((_, _, j, upper, cut)) = best else {
            break;
        };
        inside.retain(|&t| if upper { x[j][t] < cut } else { x[j][t] > cut });
        if upper {
            hi[j] = Some(cut);
        } else {
            lo[j] = Some(cut);
        }
        out.push(snapshot(&inside, &lo, &hi));
    }
    out
}

/// Simulate the model and run PRIM for trials where `output` is below `below` / above `above`.
pub fn discover(
    model: &Model,
    opts: &RunOptions,
    output: &str,
    below: Option<f64>,
    above: Option<f64>,
    min_coverage: f64,
) -> Result<PrimResult, SimError> {
    if below.is_none() == above.is_none() {
        return Err(SimError::Unsupported(
            "give exactly one of `below` or `above`".into(),
        ));
    }
    let r = run(model, opts)?;
    let out = r
        .output(output)
        .ok_or_else(|| SimError::Unsupported(format!("unknown output '{output}'")))?;
    let y: Vec<bool> = out
        .values
        .iter()
        .map(|v| below.is_some_and(|b| *v < b) || above.is_some_and(|a| *v > a))
        .collect();
    let used: Vec<&crate::AssumptionResult> = r
        .assumptions
        .iter()
        .filter(|a| a.values.len() == y.len())
        .collect();
    let names: Vec<String> = used.iter().map(|a| a.name.clone()).collect();
    let x: Vec<Vec<f64>> = used.iter().map(|a| a.values.clone()).collect();
    let base_rate = y.iter().filter(|b| **b).count() as f64 / y.len().max(1) as f64;
    let trajectory = if base_rate > 0.0 {
        peel(&names, &x, &y, 0.05, 0.05)
    } else {
        vec![]
    };
    let suggested = (0..trajectory.len())
        .filter(|&i| trajectory[i].coverage >= min_coverage && trajectory[i].limits.len() <= 3)
        .max_by(|&a, &b| {
            let (x, y) = (&trajectory[a], &trajectory[b]);
            // Equal density (within a percent point): prefer the box that keeps more coverage.
            if (x.density - y.density).abs() < 0.01 {
                x.coverage.total_cmp(&y.coverage)
            } else {
                x.density.total_cmp(&y.density)
            }
        });
    Ok(PrimResult {
        output: output.to_string(),
        condition: match (below, above) {
            (Some(b), _) => format!("{output} < {b}"),
            (_, Some(a)) => format!("{output} > {a}"),
            _ => unreachable!(),
        },
        trials: y.len(),
        base_rate,
        trajectory,
        suggested,
    })
}
