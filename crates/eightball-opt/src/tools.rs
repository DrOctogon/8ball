//! Crystal Ball-style tools built on repeated simulation: the decision table (sweep one or two
//! decisions) and two-dimensional simulation (uncertainty outside, variability inside).
//! Every simulation uses the same seed, so differences come from the swept values, not noise.

use std::collections::BTreeMap;

use eightball_model::{Decision, InputValue, Model, StatRef};
use eightball_sim::{RunOptions, run};
use serde::Serialize;

use crate::eval::stat;

/// `RunOptions` holds references, so it is rebuilt rather than cloned.
fn with<'a>(
    o: &RunOptions<'a>,
    trials: Option<u64>,
    decisions: BTreeMap<String, f64>,
) -> RunOptions<'a> {
    RunOptions {
        trials,
        seed: o.seed,
        sampling: o.sampling,
        decisions,
        cancel: o.cancel,
        progress: None,
        base_dir: o.base_dir.clone(),
        forecasts: None,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DecisionTable {
    pub output: String,
    pub stat: StatRef,
    pub variables: Vec<String>,
    /// Values tried for each variable.
    pub values: Vec<Vec<f64>>,
    /// `cells[i][j]`: the statistic at values[0][i] and values[1][j] (one column for one variable).
    pub cells: Vec<Vec<f64>>,
    /// Best cell for the statistic's natural direction (`maximize`), as decision values.
    pub best: BTreeMap<String, f64>,
    pub best_value: f64,
    pub trials: u64,
}

/// Values for one decision: every allowed value if there are at most `points`, else `points`
/// evenly spaced values snapped to the step.
pub fn sweep_values(d: &Decision, points: usize) -> Vec<f64> {
    let points = points.max(2);
    let spaced = |lo: f64, hi: f64, step: Option<f64>| -> Vec<f64> {
        if let Some(s) = step.filter(|s| *s > 0.0) {
            let count = ((hi - lo) / s).floor() as usize + 1;
            if count <= points {
                return (0..count).map(|i| lo + i as f64 * s).collect();
            }
            let mut v: Vec<f64> = (0..points)
                .map(|i| lo + (((hi - lo) * i as f64 / (points - 1) as f64) / s).round() * s)
                .collect();
            v.dedup();
            return v;
        }
        (0..points)
            .map(|i| lo + (hi - lo) * i as f64 / (points - 1) as f64)
            .collect()
    };
    match d {
        Decision::Continuous { min, max, step, .. } => spaced(*min, *max, *step),
        Decision::Integer { min, max, step, .. } => {
            spaced(*min as f64, *max as f64, Some(step.unwrap_or(1) as f64))
        }
        Decision::Discrete { values } => values.clone(),
        // Categorical decisions are 1-based indices in formulas.
        Decision::Categorical { values } => (1..=values.len()).map(|i| i as f64).collect(),
    }
}

pub fn decision_table(
    model: &Model,
    variables: &[String],
    s: &StatRef,
    points: usize,
    maximize: bool,
    opts: &RunOptions,
) -> Result<DecisionTable, String> {
    if variables.is_empty() || variables.len() > 2 {
        return Err("a decision table sweeps one or two decision variables".into());
    }
    let mut values = Vec::new();
    for v in variables {
        let d = model
            .decisions
            .get(v)
            .ok_or_else(|| format!("'{v}' is not a decision variable"))?;
        values.push(sweep_values(d, points));
    }
    if values.iter().map(Vec::len).product::<usize>() > 400 {
        return Err("decision table is limited to 400 cells; lower `points`".into());
    }
    let output = model
        .outputs
        .get(&s.output)
        .ok_or_else(|| format!("'{}' is not an output", s.output))?;
    if s.stat == eightball_model::StatKind::Cvar && output.risk.is_none() {
        return Err(format!(
            "cvar needs `risk` on output '{}' (for example `risk: {{ confidence: 0.95 }}`)",
            s.output
        ));
    }
    // The statistic would otherwise fall back silently (median, or a threshold of 0) and a
    // percent such as 5 would read as the maximum.
    match s.stat {
        eightball_model::StatKind::Percentile if !s.p.is_some_and(|p| p > 0.0 && p < 1.0) => {
            return Err(match s.p {
                Some(p) => format!(
                    "percentile needs p between 0 and 1, for example 0.05 for the 5th percentile (got {p})"
                ),
                None => {
                    "percentile needs p between 0 and 1, for example 0.05 for the 5th percentile"
                        .into()
                }
            });
        }
        eightball_model::StatKind::ProbAbove | eightball_model::StatKind::ProbBelow
            if s.threshold.is_none() =>
        {
            return Err("prob_above and prob_below need a threshold".into());
        }
        _ => {}
    }
    let cols = values.get(1).cloned().unwrap_or_else(|| vec![f64::NAN]);
    let mut cells = Vec::new();
    let (mut best, mut best_value) = (BTreeMap::new(), f64::NAN);
    let trials = opts.trials.unwrap_or(model.settings.trials);
    // Without a seed each cell draws its own, and fits its own forecasts.
    let forecasts = opts
        .seed
        .or(model.settings.seed)
        .map(eightball_sim::forecasting::ForecastCache::new);
    for &a in &values[0] {
        let mut row = Vec::new();
        for &b in &cols {
            let mut decisions = opts.decisions.clone();
            decisions.insert(variables[0].clone(), a);
            if variables.len() == 2 {
                decisions.insert(variables[1].clone(), b);
            }
            let r = run(
                model,
                &RunOptions {
                    forecasts: forecasts.as_ref(),
                    ..with(opts, opts.trials, decisions.clone())
                },
            )
            .map_err(|e| e.to_string())?;
            let o = r
                .outputs
                .iter()
                .find(|o| o.name == s.output)
                .ok_or("output missing from results")?;
            let x = stat(o, s, Some(output));
            let better = if maximize {
                x > best_value
            } else {
                x < best_value
            };
            if x.is_finite() && (best_value.is_nan() || better) {
                best_value = x;
                best = variables
                    .iter()
                    .map(|v| (v.clone(), decisions[v]))
                    .collect();
            }
            row.push(x);
        }
        cells.push(row);
    }
    Ok(DecisionTable {
        output: s.output.clone(),
        stat: s.clone(),
        variables: variables.to_vec(),
        values,
        cells,
        best,
        best_value,
        trials,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct OuterSample {
    /// Values of the uncertainty assumptions held fixed for this inner simulation.
    pub uncertain: BTreeMap<String, f64>,
    pub mean: f64,
    pub p05: f64,
    pub p50: f64,
    pub p95: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Band {
    pub p05: f64,
    pub p50: f64,
    pub p95: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TwoDOutput {
    pub output: String,
    pub samples: Vec<OuterSample>,
    /// Spread across outer samples of each inner statistic: how much the answer moves because
    /// of what we do not know, separate from the trial-to-trial variability inside each run.
    pub mean: Band,
    pub inner_p05: Band,
    pub inner_p95: Band,
}

#[derive(Debug, Clone, Serialize)]
pub struct TwoD {
    pub uncertain: Vec<String>,
    pub outer: usize,
    pub inner: u64,
    pub outputs: Vec<TwoDOutput>,
    pub notes: Vec<String>,
}

/// Two-dimensional simulation: draw the `uncertain` assumptions `outer` times; for each draw,
/// fix them as inputs and simulate the rest (`inner` trials, same seed throughout).
pub fn two_dimensional(
    model: &Model,
    uncertain: &[String],
    outer: usize,
    inner: u64,
    opts: &RunOptions,
) -> Result<TwoD, String> {
    if uncertain.is_empty() || outer < 2 || inner < 2 {
        return Err("2D simulation needs uncertainty assumptions, at least 2 outer samples and 2 inner trials".into());
    }
    for u in uncertain {
        let a = model
            .assumptions
            .get(u)
            .ok_or_else(|| format!("'{u}' is not an assumption"))?;
        if a.is_per_period() {
            return Err(format!(
                "'{u}' is per-period; only one-draw assumptions can be uncertainty assumptions"
            ));
        }
    }
    if uncertain.len() == model.assumptions.len() {
        return Err("leave at least one assumption as variability for the inner simulation".into());
    }
    let first = run(
        model,
        &with(opts, Some(outer as u64), opts.decisions.clone()),
    )
    .map_err(|e| e.to_string())?;
    let draws: Vec<&Vec<f64>> = uncertain
        .iter()
        .map(|u| {
            first
                .assumptions
                .iter()
                .find(|a| &a.name == u)
                .map(|a| &a.values)
                .ok_or("assumption missing")
        })
        .collect::<Result<_, _>>()?;
    let mut notes = vec![];
    let mut fixed = model.clone();
    if let Some(c) = &mut fixed.correlations {
        let before = c.pairs.len();
        c.pairs
            .retain(|(a, b, _)| !uncertain.contains(a) && !uncertain.contains(b));
        if c.pairs.len() < before {
            notes.push(
                "correlations involving uncertainty assumptions were dropped for the inner runs"
                    .into(),
            );
        }
    }
    let mut per_output: Vec<Vec<OuterSample>> = vec![Vec::new(); model.outputs.len()];
    for i in 0..outer {
        let mut m = fixed.clone();
        let mut values = BTreeMap::new();
        for (u, d) in uncertain.iter().zip(&draws) {
            m.assumptions.shift_remove(u);
            m.inputs.insert(u.clone(), InputValue::Number(d[i]));
            values.insert(u.clone(), d[i]);
        }
        let r =
            run(&m, &with(opts, Some(inner), opts.decisions.clone())).map_err(|e| e.to_string())?;
        for (slot, o) in per_output.iter_mut().zip(&r.outputs) {
            let mut v: Vec<f64> = o.values.iter().copied().filter(|x| x.is_finite()).collect();
            v.sort_unstable_by(f64::total_cmp);
            let q = |p: f64| eightball_stats::percentile(&v, p);
            slot.push(OuterSample {
                uncertain: values.clone(),
                mean: v.iter().sum::<f64>() / v.len().max(1) as f64,
                p05: q(0.05),
                p50: q(0.5),
                p95: q(0.95),
            });
        }
    }
    let band = |xs: Vec<f64>| {
        let mut xs: Vec<f64> = xs.into_iter().filter(|x| x.is_finite()).collect();
        xs.sort_unstable_by(f64::total_cmp);
        Band {
            p05: eightball_stats::percentile(&xs, 0.05),
            p50: eightball_stats::percentile(&xs, 0.5),
            p95: eightball_stats::percentile(&xs, 0.95),
        }
    };
    let outputs = model
        .outputs
        .keys()
        .zip(per_output)
        .map(|(name, samples)| TwoDOutput {
            output: name.clone(),
            mean: band(samples.iter().map(|s| s.mean).collect()),
            inner_p05: band(samples.iter().map(|s| s.p05).collect()),
            inner_p95: band(samples.iter().map(|s| s.p95).collect()),
            samples,
        })
        .collect();
    Ok(TwoD {
        uncertain: uncertain.to_vec(),
        outer,
        inner,
        outputs,
        notes,
    })
}
