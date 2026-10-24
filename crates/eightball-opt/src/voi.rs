//! Value of information: how much better could we decide if we knew an uncertain quantity
//! before choosing? EVPI (all assumptions) and EVPPI (one assumption at a time, estimated by
//! binning that assumption — Strong & Oakley's single-parameter regression approach).
//!
//! The alternatives are the model's decision combinations (a grid over the decisions; continuous
//! decisions get `levels` points). Every alternative is simulated with the same random numbers,
//! so trial t is the same "state of the world" for every alternative.

use std::collections::BTreeMap;

use eightball_model::Model;
use eightball_sim::{RunOptions, SimError};
use rayon::prelude::*;
use serde::Serialize;

use crate::Space;

#[derive(Debug, Clone, Serialize)]
pub struct Alternative {
    pub decisions: BTreeMap<String, f64>,
    /// Expected value of the output under this alternative.
    pub expected: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Evppi {
    pub assumption: String,
    pub value: f64,
    /// EVPPI as a share of EVPI.
    pub share_of_evpi: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiResult {
    pub output: String,
    pub maximize: bool,
    pub trials: u64,
    pub alternatives: Vec<Alternative>,
    /// Index of the best alternative without further information.
    pub best: usize,
    /// Expected value of perfect information (in the output's units).
    pub evpi: f64,
    /// Per assumption, largest first.
    pub evppi: Vec<Evppi>,
    pub warnings: Vec<String>,
}

/// Value of information for `output` (its mean is maximized, or minimized when `maximize` is false).
pub fn voi(
    model: &Model,
    output: &str,
    maximize: bool,
    trials: u64,
    seed: u64,
    levels: u64,
    base_dir: Option<std::path::PathBuf>,
) -> Result<VoiResult, SimError> {
    if model.decisions.is_empty() {
        return Err(SimError::Unsupported(
            "value of information compares decision alternatives; the model has no decisions"
                .into(),
        ));
    }
    let space = Space::new(model);
    let dims: Vec<u64> = (0..space.dim())
        .map(|i| space.levels(i).unwrap_or(levels).min(levels.max(2)))
        .collect();
    let combos: u64 = dims.iter().product();
    let mut warnings = vec![];
    if combos > 200 {
        return Err(SimError::Unsupported(format!(
            "{combos} decision combinations; value of information supports up to 200 (fewer levels or decisions)"
        )));
    }
    let points: Vec<Vec<f64>> = (0..combos)
        .map(|mut k| {
            dims.iter()
                .map(|&n| {
                    let j = k % n;
                    k /= n;
                    if n == 1 {
                        0.5
                    } else {
                        j as f64 / (n - 1) as f64
                    }
                })
                .collect()
        })
        .collect();
    let mut seen = std::collections::HashSet::new();
    let alts: Vec<BTreeMap<String, f64>> = points
        .iter()
        .map(|p| space.decode(p))
        .filter(|d| seen.insert(format!("{d:?}")))
        .collect();
    let runs: Vec<Result<eightball_sim::SimResult, SimError>> = alts
        .par_iter()
        .map(|d| {
            eightball_sim::run(
                model,
                &RunOptions {
                    trials: Some(trials),
                    seed: Some(seed),
                    decisions: d.clone(),
                    base_dir: base_dir.clone(),
                    ..Default::default()
                },
            )
        })
        .collect();
    let mut values: Vec<Vec<f64>> = vec![];
    let mut assumptions: Vec<(String, Vec<f64>)> = vec![];
    for r in runs {
        let r = r?;
        let o = r
            .output(output)
            .ok_or_else(|| SimError::Unsupported(format!("unknown output '{output}'")))?;
        let sign = if maximize { 1.0 } else { -1.0 };
        values.push(o.values.iter().map(|v| sign * v).collect());
        if assumptions.is_empty() {
            assumptions = r
                .assumptions
                .iter()
                .filter(|a| a.values.len() == o.values.len())
                .map(|a| (a.name.clone(), a.values.clone()))
                .collect();
        }
    }
    let n = values[0].len();
    if values.iter().any(|v| v.iter().any(|x| !x.is_finite())) {
        warnings.push("some trials gave non-finite values; they are treated as 0".into());
    }
    let val = |a: usize, t: usize| {
        if values[a][t].is_finite() {
            values[a][t]
        } else {
            0.0
        }
    };
    let means: Vec<f64> = (0..values.len())
        .map(|a| (0..n).map(|t| val(a, t)).sum::<f64>() / n as f64)
        .collect();
    let best = (0..means.len())
        .max_by(|&a, &b| means[a].total_cmp(&means[b]))
        .unwrap_or(0);
    let with_perfect = (0..n)
        .map(|t| {
            (0..values.len())
                .map(|a| val(a, t))
                .fold(f64::NEG_INFINITY, f64::max)
        })
        .sum::<f64>()
        / n as f64;
    let evpi = (with_perfect - means[best]).max(0.0);
    // EVPPI: group trials into bins of the assumption, choose the best alternative per bin.
    let bins = ((n as f64).sqrt() as usize).clamp(2, 100);
    let evppi = assumptions
        .iter()
        .map(|(name, x)| {
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
            let mut total = 0.0;
            for chunk in order.chunks(n.div_ceil(bins)) {
                let best_in_bin = (0..values.len())
                    .map(|a| chunk.iter().map(|&t| val(a, t)).sum::<f64>())
                    .fold(f64::NEG_INFINITY, f64::max);
                total += best_in_bin;
            }
            // Binning overfits slightly upward; never report more than EVPI or less than 0.
            let v = (total / n as f64 - means[best]).clamp(0.0, evpi);
            Evppi {
                assumption: name.clone(),
                value: v,
                share_of_evpi: if evpi > 0.0 { v / evpi } else { 0.0 },
            }
        })
        .collect::<Vec<_>>();
    let mut evppi = evppi;
    evppi.sort_by(|a, b| b.value.total_cmp(&a.value));
    let sign = if maximize { 1.0 } else { -1.0 };
    Ok(VoiResult {
        output: output.to_string(),
        maximize,
        trials,
        alternatives: alts
            .into_iter()
            .zip(&means)
            .map(|(d, m)| Alternative {
                decisions: d,
                expected: sign * m,
            })
            .collect(),
        best,
        evpi,
        evppi,
        warnings,
    })
}
