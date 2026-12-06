//! Model diffs, result diffs, and attribution of a result change to individual model changes.

use std::collections::BTreeMap;

use eightball_model::{Model, io::presentable_value};
use eightball_sim::{RunOptions, SimError, run};
use serde::Serialize;
use serde_json::Value;

use crate::history::{OutputSummary, RunRecord};

/// Sections whose entries (named model nodes, settings fields) are diffed one by one.
const NAMED: [&str; 10] = [
    "inputs",
    "assumptions",
    "formulas",
    "outputs",
    "decisions",
    "data",
    "forecasts",
    "estimates",
    "scenarios",
    "settings",
];
/// Top-level fields that never change simulation results.
const COSMETIC: [&str; 6] = ["schema", "name", "description", "units", "grid", "meta"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    /// `section.name` for named entries (e.g. `assumptions.churn`), else the top-level field.
    pub path: String,
    pub kind: ChangeKind,
    /// Top-level field of the model, e.g. `assumptions` or `timeline`.
    pub section: String,
    /// Entry within a named section (`churn`), `None` for other fields.
    pub name: Option<String>,
    /// The change in a sentence, e.g. `Assumption churn (normal): sd 0.02 → 0.04`.
    pub summary: String,
    /// Leaf-level detail, e.g. `dist.sd: 0.02 → 0.04`.
    pub detail: String,
    #[serde(skip)]
    old: Option<Value>,
    #[serde(skip)]
    new: Option<Value>,
}

fn to_json(m: &Model) -> serde_json::Map<String, Value> {
    match presentable_value(serde_json::to_value(m).expect("model serializes")) {
        Value::Object(o) => o,
        _ => unreachable!("model serializes to an object"),
    }
}

fn short(v: &Value) -> String {
    let s = match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    if s.chars().count() > 60 {
        format!("{}…", s.chars().take(59).collect::<String>())
    } else {
        s
    }
}

/// Leaf-level differences between two JSON values, as `path: old → new` strings.
fn leaf_diffs(prefix: &str, a: &Value, b: &Value, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let keys: std::collections::BTreeSet<&String> = x.keys().chain(y.keys()).collect();
            for k in keys {
                let p = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                match (x.get(k), y.get(k)) {
                    (Some(va), Some(vb)) => leaf_diffs(&p, va, vb, out),
                    (Some(va), None) => out.push(format!("{p}: {} → (removed)", short(va))),
                    (None, Some(vb)) => out.push(format!("{p}: (added) {}", short(vb))),
                    (None, None) => {}
                }
            }
        }
        // Lists (prepare steps, correlation pairs, vectors) element by element.
        (Value::Array(x), Value::Array(y)) => {
            for i in 0..x.len().max(y.len()) {
                let p = if prefix.is_empty() {
                    i.to_string()
                } else {
                    format!("{prefix}.{i}")
                };
                match (x.get(i), y.get(i)) {
                    (Some(va), Some(vb)) => leaf_diffs(&p, va, vb, out),
                    (Some(va), None) => out.push(format!("{p}: {} → (removed)", short(va))),
                    (None, Some(vb)) => out.push(format!("{p}: (added) {}", short(vb))),
                    (None, None) => {}
                }
            }
        }
        _ if a != b => out.push(format!(
            "{}{} → {}",
            if prefix.is_empty() {
                String::new()
            } else {
                format!("{prefix}: ")
            },
            short(a),
            short(b)
        )),
        _ => {}
    }
}

/// What a section's entry or a top-level field is called in a sentence.
fn noun(section: &str) -> &str {
    match section {
        "inputs" => "input",
        "assumptions" => "assumption",
        "formulas" => "formula",
        "outputs" => "output",
        "decisions" => "decision",
        "data" => "data entry",
        "forecasts" => "forecast",
        "estimates" => "estimate",
        "scenarios" => "scenario",
        "settings" => "setting",
        "name" => "model name",
        "units" => "units",
        "timeline" => "timeline",
        "correlations" => "correlations",
        "optimize" => "optimization",
        "decision_tree" => "decision tree",
        "grid" => "spreadsheet grid",
        "meta" => "metadata",
        other => other,
    }
}

fn capitalized(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

fn dist_text(v: &Value) -> String {
    serde_json::from_value::<eightball_model::Distribution>(v.clone())
        .map_or_else(|_| short(v), |d| d.describe())
}

/// The change in a sentence: `New input vacancy = 0.05`, `Input price: 500 → 550`,
/// `Assumption churn (beta pert): max 0.15 → 0.2`, `Setting trials: 1000 → 5000`.
fn summary(section: &str, name: Option<&str>, old: Option<&Value>, new: Option<&Value>) -> String {
    let what = noun(section);
    let subject = match name {
        Some(n) => format!("{what} {n}"),
        None => what.to_string(),
    };
    let text = |v: &Value| match section {
        "assumptions" => serde_json::from_value::<eightball_model::Assumption>(v.clone())
            .map_or_else(|_| short(v), |a| a.describe()),
        "scenarios" => {
            let count = |k: &str| v.get(k).and_then(Value::as_object).map_or(0, |o| o.len());
            let n = count("inputs") + count("assumptions");
            format!("{n} override{}", if n == 1 { "" } else { "s" })
        }
        _ => short(v),
    };
    match (old, new) {
        (None, Some(y)) if section == "scenarios" => format!("New {subject} ({})", text(y)),
        (None, Some(y)) if name.is_some() => {
            let sep = if matches!(section, "inputs" | "formulas") {
                " ="
            } else {
                ":"
            };
            format!("New {subject}{sep} {}", text(y))
        }
        (None, Some(y)) => format!("{} added: {}", capitalized(&subject), text(y)),
        (Some(x), None) => format!("Removed {subject} (was {})", text(x)),
        (Some(x), Some(y)) => {
            let mut parts = Vec::new();
            let mut subject = capitalized(&subject);
            match (section, x, y) {
                ("assumptions", Value::Object(a), Value::Object(b)) => {
                    match (a.get("dist"), b.get("dist")) {
                        (Some(da), Some(db)) if da.get("type") == db.get("type") => {
                            if da != db {
                                subject = format!(
                                    "{subject} ({})",
                                    dist_text(da).split('(').next().unwrap_or_default()
                                );
                                let mut d = Vec::new();
                                leaf_diffs("", da, db, &mut d);
                                parts.push(d.join(", ").replace(": ", " "));
                            }
                        }
                        (da, db) if da.is_some() || db.is_some() => parts.push(format!(
                            "{} → {}",
                            da.map_or_else(|| "no distribution".into(), dist_text),
                            db.map_or_else(|| "no distribution".into(), dist_text)
                        )),
                        _ => {}
                    }
                    let rest = |o: &serde_json::Map<String, Value>| {
                        let mut o = o.clone();
                        o.remove("dist");
                        Value::Object(o)
                    };
                    let mut d = Vec::new();
                    leaf_diffs("", &rest(a), &rest(b), &mut d);
                    parts.extend(d);
                }
                _ => {
                    let mut d = Vec::new();
                    leaf_diffs("", x, y, &mut d);
                    parts.extend(d);
                }
            }
            format!("{subject}: {}", parts.join("; "))
        }
        (None, None) => String::new(),
    }
}

/// Keys of both maps in model order: the old map's, then those only the new one has.
fn in_order<'a>(
    a: &'a serde_json::Map<String, Value>,
    b: &'a serde_json::Map<String, Value>,
) -> Vec<&'a String> {
    a.keys()
        .chain(b.keys().filter(|k| !a.contains_key(*k)))
        .collect()
}

/// Semantic differences between two models, per entry of the named sections (inputs,
/// assumptions, formulas, outputs, decisions, data, forecasts, estimates, scenarios, settings) and
/// per other top-level field. Formatting, comments and key order do not count.
pub fn model_diff(old: &Model, new: &Model) -> Vec<Change> {
    let (a, b) = (to_json(old), to_json(new));
    let mut out = Vec::new();
    let mut push = |section: &str, name: Option<&str>, va: Option<&Value>, vb: Option<&Value>| {
        let (kind, detail) = match (va, vb) {
            (Some(x), Some(y)) if x == y => return,
            (Some(x), Some(y)) => {
                let mut d = Vec::new();
                leaf_diffs("", x, y, &mut d);
                (ChangeKind::Changed, d.join("; "))
            }
            (None, Some(y)) => (ChangeKind::Added, short(y)),
            (Some(x), None) => (ChangeKind::Removed, short(x)),
            (None, None) => return,
        };
        out.push(Change {
            path: name.map_or_else(|| section.to_string(), |n| format!("{section}.{n}")),
            kind,
            section: section.to_string(),
            name: name.map(String::from),
            summary: summary(section, name, va, vb),
            detail,
            old: va.cloned(),
            new: vb.cloned(),
        });
    };
    for k in in_order(&a, &b) {
        let (va, vb) = (a.get(k), b.get(k));
        if NAMED.contains(&k.as_str()) {
            let empty = serde_json::Map::new();
            let ma = va.and_then(Value::as_object).unwrap_or(&empty);
            let mb = vb.and_then(Value::as_object).unwrap_or(&empty);
            for n in in_order(ma, mb) {
                push(k, Some(n), ma.get(n), mb.get(n));
            }
        } else {
            push(k, None, va, vb);
        }
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct StatDelta {
    pub output: String,
    pub old: Option<OutputSummary>,
    pub new: Option<OutputSummary>,
    pub delta_mean: Option<f64>,
    pub delta_p5: Option<f64>,
    pub delta_p95: Option<f64>,
    pub delta_certainty: Option<f64>,
}

/// Compare the recorded results of two runs, output by output.
pub fn result_diff(old: &RunRecord, new: &RunRecord) -> Vec<StatDelta> {
    let names: std::collections::BTreeSet<&String> =
        old.outputs.keys().chain(new.outputs.keys()).collect();
    names
        .into_iter()
        .map(|n| {
            let (a, b) = (old.outputs.get(n), new.outputs.get(n));
            let d = |f: fn(&OutputSummary) -> f64| a.zip(b).map(|(a, b)| f(b) - f(a));
            StatDelta {
                output: n.clone(),
                old: a.cloned(),
                new: b.cloned(),
                delta_mean: d(|s| s.mean),
                delta_p5: d(|s| s.p5),
                delta_p95: d(|s| s.p95),
                delta_certainty: a
                    .zip(b)
                    .and_then(|(a, b)| Some(b.certainty? - a.certainty?)),
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct Contribution {
    pub change: String,
    pub detail: String,
    /// Shift in each output's mean / P5 / P95 when only this change is applied to the old model.
    pub delta_mean: Option<f64>,
    pub delta_p5: Option<f64>,
    pub delta_p95: Option<f64>,
    /// Why the change could not be evaluated alone (e.g. it depends on another change).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutputExplanation {
    pub output: String,
    pub total: StatDelta,
    pub contributions: Vec<Contribution>,
    /// Part of the mean shift not explained by single changes (interactions, dependent changes).
    pub interaction_mean: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Explanation {
    pub trials: u64,
    pub seed: u64,
    pub changes: Vec<Change>,
    pub outputs: Vec<OutputExplanation>,
}

fn apply(old: &Model, change: &Change) -> Result<Model, String> {
    let mut j = to_json(old);
    match change.path.split_once('.') {
        Some((section, name)) => {
            let sec = j
                .entry(section.to_string())
                .or_insert_with(|| Value::Object(Default::default()));
            let obj = sec.as_object_mut().ok_or("section is not a map")?;
            match &change.new {
                Some(v) => {
                    obj.insert(name.to_string(), v.clone());
                }
                None => {
                    obj.remove(name);
                }
            }
        }
        None => match &change.new {
            Some(v) => {
                j.insert(change.path.clone(), v.clone());
            }
            None => {
                j.remove(&change.path);
            }
        },
    }
    serde_json::from_value(Value::Object(j)).map_err(|e| e.to_string())
}

fn summarize(m: &Model, opts: &RunOptions) -> Result<RunRecord, SimError> {
    Ok(RunRecord::from_result(&run(m, opts)?))
}

/// Attribute the change in results between `old` and `new` to each model change, using the same
/// seed and trial count for every run (common random numbers keep the comparison sharp).
pub fn explain(
    old: &Model,
    new: &Model,
    trials: u64,
    seed: u64,
    base_dir: Option<&std::path::Path>,
) -> Result<Explanation, SimError> {
    let opts = RunOptions {
        trials: Some(trials),
        seed: Some(seed),
        base_dir: base_dir.map(Into::into),
        ..Default::default()
    };
    let changes = model_diff(old, new);
    let base = summarize(old, &opts)?;
    let target = summarize(new, &opts)?;
    let total = result_diff(&base, &target);

    // Run the old model with each single change applied.
    let mut per_change: Vec<(Change, Result<RunRecord, String>)> = Vec::new();
    for c in &changes {
        let top = c.path.split('.').next().unwrap_or_default();
        let res = if COSMETIC.contains(&top) || top == "outputs" {
            Ok(base.clone())
        } else {
            apply(old, c).and_then(|m| {
                summarize(&m, &opts).map_err(|e| match e {
                    SimError::Invalid(d) => format!(
                        "not valid on its own ({})",
                        d.iter().map(|x| x.code).collect::<Vec<_>>().join(", ")
                    ),
                    SimError::Unsupported(m) => m,
                })
            })
        };
        per_change.push((c.clone(), res));
    }

    let outputs = total
        .into_iter()
        .map(|t| {
            let get = |r: &RunRecord| r.outputs.get(&t.output).cloned();
            let b = get(&base);
            let contributions: Vec<Contribution> = per_change
                .iter()
                .map(|(c, r)| {
                    let (dm, d5, d95, note) = match r {
                        Ok(rec) => {
                            let s = get(rec);
                            let d = |f: fn(&OutputSummary) -> f64| {
                                b.as_ref().zip(s.as_ref()).map(|(b, s)| f(s) - f(b))
                            };
                            (d(|s| s.mean), d(|s| s.p5), d(|s| s.p95), None)
                        }
                        Err(e) => (None, None, None, Some(e.clone())),
                    };
                    Contribution {
                        change: c.path.clone(),
                        detail: c.detail.clone(),
                        delta_mean: dm,
                        delta_p5: d5,
                        delta_p95: d95,
                        note,
                    }
                })
                .collect();
            let explained: f64 = contributions.iter().filter_map(|c| c.delta_mean).sum();
            let interaction_mean = t.delta_mean.map(|d| d - explained);
            let mut contributions = contributions;
            contributions.sort_by(|a, b| {
                b.delta_mean
                    .map_or(-1.0, f64::abs)
                    .total_cmp(&a.delta_mean.map_or(-1.0, f64::abs))
            });
            OutputExplanation {
                output: t.output.clone(),
                total: t,
                contributions,
                interaction_mean,
            }
        })
        .collect();
    Ok(Explanation {
        trials,
        seed,
        changes,
        outputs,
    })
}

/// Group changes by kind for display.
pub fn summarize_changes(changes: &[Change]) -> BTreeMap<&'static str, usize> {
    let mut m = BTreeMap::new();
    for c in changes {
        *m.entry(match c.kind {
            ChangeKind::Added => "added",
            ChangeKind::Removed => "removed",
            ChangeKind::Changed => "changed",
        })
        .or_insert(0) += 1;
    }
    m
}
