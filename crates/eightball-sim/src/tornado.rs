//! One-at-a-time sensitivity: tornado and spider charts (Crystal Ball "Tornado Chart" tool).
//!
//! The base case puts every assumption at its median. Each assumption is then moved alone
//! through a set of percentiles while the others stay at the base case. All rows are evaluated
//! together as one vectorized block: row 0 is the base case and each later row is one
//! (assumption, percentile) pair.

use eightball_model::Model;
use serde::Serialize;

use crate::runner::{Plan, RunOptions, SimError};

#[derive(Debug, Clone, Serialize)]
pub struct SweepPoint {
    /// Percentile of the assumption's distribution (0–1).
    pub percentile: f64,
    pub input: f64,
    pub output: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TornadoBar {
    pub assumption: String,
    /// Output range between the lowest and highest swept percentile.
    pub swing: f64,
    pub points: Vec<SweepPoint>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TornadoOutput {
    pub output: String,
    pub base: f64,
    /// Sorted by swing, largest first.
    pub bars: Vec<TornadoBar>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TornadoResult {
    pub percentiles: Vec<f64>,
    pub outputs: Vec<TornadoOutput>,
    pub warnings: Vec<String>,
}

/// Sweep each assumption through `percentiles` (e.g. `[0.1, 0.9]` for a tornado,
/// `[0.1, 0.3, 0.5, 0.7, 0.9]` for a spider chart).
pub fn tornado(
    model: &Model,
    opts: &RunOptions,
    percentiles: &[f64],
) -> Result<TornadoResult, SimError> {
    if percentiles.is_empty() || percentiles.iter().any(|p| !(*p > 0.0 && *p < 1.0)) {
        return Err(SimError::Unsupported(
            "percentiles must lie strictly between 0 and 1".into(),
        ));
    }
    let plan = Plan::new(model, opts)?;
    let k = plan.sampled.len();
    let mut warnings = Vec::new();
    if plan.correlator.is_some() {
        warnings.push("correlations are ignored: each assumption moves on its own".into());
    }
    if model.assumptions.values().any(|a| a.is_per_period()) {
        warnings.push("per-period assumptions and processes are redrawn each period and cannot be held at their median; they add noise to this chart".into());
    }
    let np = percentiles.len();
    let rows = 1 + k * np;
    // u[a][row]: base case 0.5, except assumption a in its own rows.
    let mut u = vec![vec![0.5; rows]; k];
    for (a, col) in u.iter_mut().enumerate() {
        for (j, &p) in percentiles.iter().enumerate() {
            col[1 + a * np + j] = p;
        }
    }
    let block = plan.evaluate(&u, 0, rows);
    let outputs = plan
        .outputs
        .iter()
        .enumerate()
        .map(|(o, (name, _))| {
            let vals = &block.outputs[o];
            let mut bars: Vec<TornadoBar> = (0..k)
                .map(|a| {
                    let points: Vec<SweepPoint> = percentiles
                        .iter()
                        .enumerate()
                        .map(|(j, &p)| {
                            let r = 1 + a * np + j;
                            SweepPoint {
                                percentile: p,
                                input: block.assumptions[a][r],
                                output: vals[r],
                            }
                        })
                        .collect();
                    let (lo, hi) = points
                        .iter()
                        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                            (lo.min(p.output), hi.max(p.output))
                        });
                    TornadoBar {
                        assumption: plan.sampled[a].name.clone(),
                        swing: hi - lo,
                        points,
                    }
                })
                .collect();
            bars.sort_by(|a, b| b.swing.total_cmp(&a.swing));
            TornadoOutput {
                output: name.clone(),
                base: vals[0],
                bars,
            }
        })
        .collect();
    Ok(TornadoResult {
        percentiles: percentiles.to_vec(),
        outputs,
        warnings,
    })
}
