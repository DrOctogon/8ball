//! Side-by-side comparison of saved runs (history entries or result JSON files), with each
//! difference from the first run tested against Monte Carlo error.
//!
//! The runs are treated as independent samples of `trials` each, and a difference is flagged
//! when it exceeds [`Z_95`] standard errors of the difference, √(SE₁² + SE₂²):
//!
//! - mean: SE = sd / √n;
//! - standard deviation: SE ≈ sd / √(2(n − 1)) (exact for normal outputs);
//! - certainty (a proportion c): SE = √(c(1 − c) / n);
//! - median, P5 and P95 are **not tested** (`beyond_error: null`): a percentile's standard error
//!   depends on the density at that percentile, which saved summaries do not record, and a
//!   normal-density guess can be off several-fold in skewed tails. `8ball bootstrap` measures
//!   percentile standard errors from the trials.
//!
//! Latin hypercube and Sobol runs have less error than √n suggests, and runs sharing a seed are
//! positively correlated (common random numbers), so both make the test conservative: a flagged
//! difference is real; an unflagged one may still be.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use crate::history::{History, OutputSummary, RunRecord};

/// Two-sided 95% normal critical value.
pub const Z_95: f64 = 1.959_963_984_540_054;

#[derive(Debug, Clone, Serialize)]
pub struct ComparedRun {
    pub label: String,
    pub run_id: String,
    pub trials: u64,
    pub seed: u64,
    pub sampling: String,
}

/// One statistic of one output across the runs; every vector has one entry per run, the first
/// run being the baseline (its delta entries are `None`).
#[derive(Debug, Clone, Serialize)]
pub struct StatComparison {
    /// `mean`, `median`, `std`, `p5`, `p95` or `certainty`.
    pub stat: &'static str,
    pub values: Vec<Option<f64>>,
    /// Run minus baseline.
    pub deltas: Vec<Option<f64>>,
    /// Standard error of each delta (`None`: not tested).
    pub delta_std_errors: Vec<Option<f64>>,
    /// `|delta| > Z_95 · SE` (`None`: not tested, or the output or statistic is missing).
    pub beyond_error: Vec<Option<bool>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutputComparison {
    pub output: String,
    pub stats: Vec<StatComparison>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Comparison {
    pub runs: Vec<ComparedRun>,
    pub outputs: Vec<OutputComparison>,
    /// Critical value used for `beyond_error`.
    pub z: f64,
}

type Stat = (&'static str, fn(&OutputSummary) -> Option<f64>);

const STATS: [Stat; 6] = [
    ("mean", |s| Some(s.mean)),
    ("median", |s| Some(s.p50)),
    ("std", |s| Some(s.std)),
    ("p5", |s| Some(s.p5)),
    ("p95", |s| Some(s.p95)),
    ("certainty", |s| s.certainty),
];

/// Monte Carlo standard error of a statistic from one run of `n` trials (`None`: not tested).
fn std_error(stat: &str, s: &OutputSummary, n: u64) -> Option<f64> {
    let n = n as f64;
    match stat {
        "mean" => Some(s.std / n.sqrt()),
        "std" if n > 1.0 => Some(s.std / (2.0 * (n - 1.0)).sqrt()),
        "certainty" => s.certainty.map(|c| (c * (1.0 - c) / n).sqrt()),
        _ => None,
    }
}

/// Compare runs; the first is the baseline. Outputs are those of any run, in name order.
pub fn compare(runs: &[(String, RunRecord)]) -> Comparison {
    let names: BTreeSet<&String> = runs.iter().flat_map(|(_, r)| r.outputs.keys()).collect();
    let outputs = names
        .into_iter()
        .map(|name| {
            let summaries: Vec<Option<&OutputSummary>> =
                runs.iter().map(|(_, r)| r.outputs.get(name)).collect();
            let stats = STATS
                .iter()
                .map(|&(stat, get)| {
                    let values: Vec<Option<f64>> = summaries
                        .iter()
                        .map(|s| s.and_then(get).filter(|v| !v.is_nan()))
                        .collect();
                    let se = |i: usize| std_error(stat, summaries[i]?, runs[i].1.trials);
                    let (mut deltas, mut ses, mut beyond) = (vec![None], vec![None], vec![None]);
                    for i in 1..runs.len() {
                        let d = values[0].zip(values[i]).map(|(a, b)| b - a);
                        let s = d.and(se(0).zip(se(i)).map(|(a, b)| a.hypot(b)));
                        deltas.push(d);
                        ses.push(s);
                        beyond.push(d.zip(s).map(|(d, s)| d.abs() > Z_95 * s));
                    }
                    StatComparison {
                        stat,
                        values,
                        deltas,
                        delta_std_errors: ses,
                        beyond_error: beyond,
                    }
                })
                .collect();
            OutputComparison {
                output: name.clone(),
                stats,
            }
        })
        .collect();
    Comparison {
        runs: runs
            .iter()
            .map(|(label, r)| ComparedRun {
                label: label.clone(),
                run_id: r.run_id.clone(),
                trials: r.trials,
                seed: r.seed,
                sampling: r.sampling.clone(),
            })
            .collect(),
        outputs,
        z: Z_95,
    }
}

/// Key statistics of a simulation result as written by `8ball run --json`, `run --out`
/// (`results.json`) or the `run_simulation` tool.
pub fn record_from_result_json(v: &Value) -> Result<RunRecord, String> {
    let rc = v
        .get("receipt")
        .filter(|r| r.is_object())
        .ok_or("not a simulation result: no `receipt`")?;
    let text = |k: &str| rc[k].as_str().unwrap_or_default().to_string();
    let num = |x: &Value| x.as_f64().unwrap_or(f64::NAN);
    let outputs = v["outputs"]
        .as_array()
        .ok_or("not a simulation result: no `outputs`")?
        .iter()
        .filter_map(|o| {
            let s = o.get("summary").filter(|s| s.is_object())?;
            let pct = |p: f64| {
                o["percentiles"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|x| (num(&x[0]) - p).abs() < 1e-9)
                    .map_or(f64::NAN, |x| num(&x[1]))
            };
            Some((
                o["name"].as_str()?.to_string(),
                OutputSummary {
                    mean: num(&s["mean"]),
                    std: num(&s["std"]),
                    p5: pct(0.05),
                    p50: num(&s["median"]),
                    p95: pct(0.95),
                    certainty: o["certainty"]["certainty"].as_f64(),
                },
            ))
        })
        .collect();
    Ok(RunRecord {
        run_id: text("run_id"),
        seed: rc["seed"].as_u64().unwrap_or_default(),
        trials: rc["trials_run"]
            .as_u64()
            .ok_or("not a simulation result: no `receipt.trials_run`")?,
        sampling: text("sampling"),
        engine_version: text("engine_version"),
        outputs,
    })
}

/// Load a run to compare: a result JSON file (or a directory holding `results.json`), else, with
/// `model`, a history entry id or branch of that model. Returns a label and the run.
pub fn load_run(spec: &str, model: Option<&Path>) -> Result<(String, RunRecord), String> {
    let p = Path::new(spec);
    if p.exists() {
        let file = if p.is_dir() {
            p.join("results.json")
        } else {
            p.to_path_buf()
        };
        let text = std::fs::read_to_string(&file)
            .map_err(|e| format!("cannot read {}: {e}", file.display()))?;
        let v: Value = serde_json::from_str(&text)
            .map_err(|e| format!("{}: not JSON: {e}", file.display()))?;
        let record = record_from_result_json(&v).map_err(|e| format!("{}: {e}", file.display()))?;
        return Ok((spec.to_string(), record));
    }
    let Some(model) = model else {
        return Err(format!(
            "'{spec}' is not a file; to compare history entries, also give the model file"
        ));
    };
    let entry = History::for_model(model)
        .entry(spec)
        .map_err(|e| e.to_string())?;
    let run = entry
        .run
        .ok_or_else(|| format!("history entry {spec} recorded no run"))?;
    Ok((
        format!("{} {}", &entry.id[..7.min(entry.id.len())], entry.message),
        run,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(trials: u64, mean: f64, std: f64, certainty: Option<f64>) -> RunRecord {
        RunRecord {
            run_id: "r".into(),
            seed: 1,
            trials,
            sampling: "monte_carlo".into(),
            engine_version: "0".into(),
            outputs: [(
                "profit".to_string(),
                OutputSummary {
                    mean,
                    std,
                    p5: mean - 1.645 * std,
                    p50: mean,
                    p95: mean + 1.645 * std,
                    certainty,
                },
            )]
            .into(),
        }
    }

    #[test]
    fn flags_a_difference_beyond_monte_carlo_error_and_not_one_within() {
        // SE of each mean = 100 / √10 000 = 1; SE of the difference = √2 ≈ 1.414; 1.96 · √2 ≈ 2.77.
        let c = compare(&[
            ("base".into(), record(10_000, 1000.0, 100.0, Some(0.80))),
            ("within".into(), record(10_000, 1002.0, 100.0, Some(0.805))),
            ("beyond".into(), record(10_000, 1005.0, 100.0, Some(0.83))),
        ]);
        let stats = &c.outputs[0].stats;
        let mean = stats.iter().find(|s| s.stat == "mean").unwrap();
        assert_eq!(mean.deltas, [None, Some(2.0), Some(5.0)]);
        assert!((mean.delta_std_errors[1].unwrap() - 2f64.sqrt()).abs() < 1e-12);
        assert_eq!(mean.beyond_error, [None, Some(false), Some(true)]);
        // Certainty: SE = √(0.8·0.2/10⁴) = 0.004 each; 1.96·√2·0.004 ≈ 0.011.
        let cert = stats.iter().find(|s| s.stat == "certainty").unwrap();
        assert_eq!(cert.beyond_error, [None, Some(false), Some(true)]);
        // Percentiles are reported but not tested.
        let p95 = stats.iter().find(|s| s.stat == "p95").unwrap();
        assert_eq!(p95.beyond_error, [None, None, None]);
        assert!(p95.deltas[2].is_some());
        // Same means, different spread: sd flagged (SE ≈ 0.707 each), mean not.
        let c = compare(&[
            ("a".into(), record(10_000, 0.0, 100.0, None)),
            ("b".into(), record(10_000, 0.0, 110.0, None)),
        ]);
        let get = |s: &str| {
            c.outputs[0]
                .stats
                .iter()
                .find(|x| x.stat == s)
                .unwrap()
                .clone()
        };
        assert_eq!(get("std").beyond_error, [None, Some(true)]);
        assert_eq!(get("mean").beyond_error, [None, Some(false)]);
        assert_eq!(get("certainty").values, [None, None]);
    }

    #[test]
    fn reads_a_result_json_and_marks_missing_outputs() {
        let v = serde_json::json!({
            "receipt": { "run_id": "x", "seed": 7, "trials_run": 500, "sampling": "monte_carlo", "engine_version": "1" },
            "outputs": [
                { "name": "a", "summary": { "mean": 1.0, "std": 2.0, "median": 0.9 },
                  "percentiles": [[0.05, -2.0], [0.95, 4.0]], "certainty": { "certainty": 0.4 } },
                { "name": "empty", "summary": null, "percentiles": [] }
            ]
        });
        let r = record_from_result_json(&v).unwrap();
        assert_eq!(r.trials, 500);
        assert_eq!(r.outputs["a"].p95, 4.0);
        assert_eq!(r.outputs["a"].certainty, Some(0.4));
        assert!(!r.outputs.contains_key("empty"));
        assert!(record_from_result_json(&serde_json::json!({ "outputs": [] })).is_err());
        let mut other = r.clone();
        other.outputs.clear();
        let c = compare(&[("a".into(), r), ("b".into(), other)]);
        let mean = &c.outputs[0].stats[0];
        assert_eq!(mean.values, [Some(1.0), None]);
        assert_eq!(mean.beyond_error, [None, None]);
    }
}
