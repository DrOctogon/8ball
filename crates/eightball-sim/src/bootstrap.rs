//! Bootstrap tool (Crystal Ball parity): how precise are an output's statistics?
//!
//! - `Resample`: one simulation; its trials are resampled with replacement `samples` times.
//! - `MultiSim`: `samples` independent simulations (different seeds) of `trials` each.
//!
//! For each statistic: the estimate from the base run, the bootstrap standard error, and a
//! percentile confidence interval.

use serde::{Deserialize, Serialize};

use crate::{RunOptions, SimError, run};
use eightball_model::Model;
use eightball_stats::rng::{Stream, stream_id};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    Resample,
    MultiSim,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatInterval {
    pub stat: String,
    pub estimate: f64,
    pub std_error: f64,
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BootstrapResult {
    pub output: String,
    pub method: Method,
    pub samples: usize,
    pub trials: usize,
    pub confidence: f64,
    pub stats: Vec<StatInterval>,
}

const STATS: [&str; 7] = ["mean", "median", "std", "p5", "p95", "min", "max"];

fn stats_of(v: &mut [f64]) -> [f64; 7] {
    v.sort_unstable_by(f64::total_cmp);
    let n = v.len() as f64;
    let mean = v.iter().sum::<f64>() / n;
    let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0)).sqrt();
    let p = |q: f64| eightball_stats::percentile(v, q);
    [mean, p(0.5), sd, p(0.05), p(0.95), v[0], v[v.len() - 1]]
}

pub fn bootstrap(
    model: &Model,
    opts: &RunOptions,
    output: &str,
    method: Method,
    samples: usize,
    confidence: f64,
) -> Result<BootstrapResult, SimError> {
    if !(confidence > 0.0 && confidence < 1.0) || samples < 10 {
        return Err(SimError::Unsupported(
            "need confidence in (0, 1) and at least 10 samples".into(),
        ));
    }
    let base = run(model, opts)?;
    let values: Vec<f64> = base
        .output(output)
        .ok_or_else(|| SimError::Unsupported(format!("unknown output '{output}'")))?
        .values
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .collect();
    if values.len() < 2 {
        return Err(SimError::Unsupported("not enough valid trials".into()));
    }
    let estimate = stats_of(&mut values.clone());
    let n = values.len();
    let reps: Vec<[f64; 7]> = match method {
        Method::Resample => {
            let stream = Stream::new(base.receipt.seed, stream_id("bootstrap"));
            (0..samples)
                .map(|b| {
                    let mut s: Vec<f64> = (0..n)
                        .map(|i| {
                            let u = stream.uniform((b * n + i) as u64, 0);
                            values[((u * n as f64) as usize).min(n - 1)]
                        })
                        .collect();
                    stats_of(&mut s)
                })
                .collect()
        }
        Method::MultiSim => {
            use rayon::prelude::*;
            (0..samples)
                .into_par_iter()
                .map(|b| {
                    let o = RunOptions {
                        seed: Some(eightball_stats::rng::mix64(
                            base.receipt.seed ^ (b as u64 + 1),
                        )),
                        trials: Some(n as u64),
                        decisions: opts.decisions.clone(),
                        base_dir: opts.base_dir.clone(),
                        sampling: opts.sampling,
                        ..Default::default()
                    };
                    let r = run(model, &o)?;
                    let mut v: Vec<f64> = r
                        .output(output)
                        .map(|o| o.values.clone())
                        .unwrap_or_default();
                    v.retain(|x| x.is_finite());
                    Ok(stats_of(&mut v))
                })
                .collect::<Result<_, SimError>>()?
        }
    };
    let alpha = (1.0 - confidence) / 2.0;
    let stats = STATS
        .iter()
        .enumerate()
        .map(|(k, name)| {
            let mut col: Vec<f64> = reps.iter().map(|r| r[k]).collect();
            col.sort_unstable_by(f64::total_cmp);
            let m = col.iter().sum::<f64>() / col.len() as f64;
            let se =
                (col.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (col.len() - 1) as f64).sqrt();
            StatInterval {
                stat: (*name).to_string(),
                estimate: estimate[k],
                std_error: se,
                lower: eightball_stats::percentile(&col, alpha),
                upper: eightball_stats::percentile(&col, 1.0 - alpha),
            }
        })
        .collect();
    Ok(BootstrapResult {
        output: output.to_string(),
        method,
        samples,
        trials: n,
        confidence,
        stats,
    })
}
