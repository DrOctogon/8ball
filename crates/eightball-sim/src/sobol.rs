//! Variance-based (Sobol) sensitivity indices.
//!
//! Saltelli design: two independent sample matrices A and B (dimensions 0..k and k..2k of one
//! scrambled Sobol sequence) plus k mixed matrices AB_i (A with column i taken from B), i.e.
//! (k + 2)·N model evaluations. Estimators:
//! - first order  S_i  = mean(f_B · (f_AB_i − f_A)) / V           (Saltelli et al. 2010)
//! - total effect ST_i = mean((f_A − f_AB_i)²) / (2V)               (Jansen 1999)
//!
//! Indices assume independent inputs; correlations in the model are ignored here (with a warning).

use eightball_model::{Model, Sampling};
use eightball_stats::UniformSource;
use rayon::prelude::*;
use serde::Serialize;

use crate::runner::{Plan, RunOptions, SimError};

#[derive(Debug, Clone, Serialize)]
pub struct SobolIndex {
    pub assumption: String,
    pub first_order: f64,
    pub total: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SobolOutput {
    pub output: String,
    pub variance: f64,
    /// Sorted by total effect, largest first.
    pub indices: Vec<SobolIndex>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SobolResult {
    /// Base sample size N.
    pub samples: u64,
    pub evaluations: u64,
    pub seed: u64,
    pub outputs: Vec<SobolOutput>,
    pub warnings: Vec<String>,
}

const BLOCK: usize = 4096;

/// Compute Sobol indices with base sample size `n` (total cost (k + 2)·n evaluations).
pub fn sobol(model: &Model, opts: &RunOptions, n: u64) -> Result<SobolResult, SimError> {
    if n < 64 {
        return Err(SimError::Unsupported(
            "Sobol analysis needs at least 64 samples".into(),
        ));
    }
    let plan = Plan::new(model, opts)?;
    let k = plan.sampled.len();
    if k == 0 {
        return Err(SimError::Unsupported(
            "the model has no assumptions to analyse".into(),
        ));
    }
    let mut warnings = Vec::new();
    if model.assumptions.values().any(|a| a.is_per_period()) {
        warnings.push("per-period assumptions and processes are redrawn identically across the Sobol design and are not attributed; their effect shows up as unexplained variance".into());
    }
    if plan.correlator.is_some() {
        warnings
            .push("Sobol indices assume independent assumptions; correlations were ignored".into());
    }
    let source = |i: usize, dim: usize| UniformSource {
        method: Sampling::Sobol,
        seed: plan.seed,
        stream: plan.sampled[i].source.stream,
        dimension: dim as u32,
        total: n,
    };
    // f[m][o] = values of output o under matrix m (0 = A, 1 = B, 2 + i = AB_i).
    let starts: Vec<u64> = (0..n).step_by(BLOCK).collect();
    let blocks: Vec<Vec<Vec<Vec<f64>>>> = starts
        .par_iter()
        .map(|&start| {
            let len = (n - start).min(BLOCK as u64) as usize;
            let draw = |dim_offset: usize| -> Vec<Vec<f64>> {
                (0..k)
                    .map(|i| {
                        let mut v = vec![0.0; len];
                        source(i, i + dim_offset).fill(start, &mut v);
                        v
                    })
                    .collect()
            };
            let (a, b) = (draw(0), draw(k));
            let mut per_matrix = vec![
                plan.evaluate(&a, start, len).outputs,
                plan.evaluate(&b, start, len).outputs,
            ];
            for i in 0..k {
                let mut ab = a.clone();
                ab[i] = b[i].clone();
                per_matrix.push(plan.evaluate(&ab, start, len).outputs);
            }
            per_matrix
        })
        .collect();
    // Concatenate blocks: f[m][o] → Vec<f64> of length n.
    let n_out = plan.outputs.len();
    let mut f: Vec<Vec<Vec<f64>>> = vec![vec![Vec::with_capacity(n as usize); n_out]; k + 2];
    for b in blocks {
        for (m, outs) in b.into_iter().enumerate() {
            for (o, vals) in outs.into_iter().enumerate() {
                f[m][o].extend(vals);
            }
        }
    }

    let mut outputs = Vec::new();
    for (o, (name, _)) in plan.outputs.iter().enumerate() {
        let (fa, fb) = (&f[0][o], &f[1][o]);
        let valid: Vec<usize> = (0..n as usize)
            .filter(|&t| {
                fa[t].is_finite() && fb[t].is_finite() && (0..k).all(|i| f[2 + i][o][t].is_finite())
            })
            .collect();
        if valid.len() < (n as usize) {
            warnings.push(format!(
                "output '{name}': {} sample rows with non-finite values were dropped",
                n as usize - valid.len()
            ));
        }
        let m = valid.len() as f64;
        let mean = valid.iter().map(|&t| fa[t] + fb[t]).sum::<f64>() / (2.0 * m);
        let variance = valid
            .iter()
            .map(|&t| (fa[t] - mean).powi(2) + (fb[t] - mean).powi(2))
            .sum::<f64>()
            / (2.0 * m - 1.0);
        let mut indices: Vec<SobolIndex> = (0..k)
            .map(|i| {
                let fab = &f[2 + i][o];
                let (s1, st) = if variance > 0.0 {
                    let first =
                        valid.iter().map(|&t| fb[t] * (fab[t] - fa[t])).sum::<f64>() / m / variance;
                    let total = valid.iter().map(|&t| (fa[t] - fab[t]).powi(2)).sum::<f64>()
                        / (2.0 * m)
                        / variance;
                    (first, total)
                } else {
                    (0.0, 0.0)
                };
                SobolIndex {
                    assumption: plan.sampled[i].name.clone(),
                    first_order: s1,
                    total: st,
                }
            })
            .collect();
        indices.sort_by(|a, b| b.total.total_cmp(&a.total));
        outputs.push(SobolOutput {
            output: name.clone(),
            variance,
            indices,
        });
    }
    Ok(SobolResult {
        samples: n,
        evaluations: n * (k as u64 + 2),
        seed: plan.seed,
        outputs,
        warnings,
    })
}
