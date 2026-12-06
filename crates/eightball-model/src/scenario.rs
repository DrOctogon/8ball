//! Named scenarios: overrides of input values and assumption distributions, applied to the base
//! model.
//!
//! Applying a scenario is a pure edit of the model, so a scenario runs exactly like the model
//! edited by hand. Overrides never add, remove or reorder assumptions, and every assumption's
//! random stream is keyed by its name (its Sobol dimension by its position), so the base and its
//! scenarios run with common random numbers for the same seed, trials and sampling.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::dist::Distribution;
use crate::types::*;
use crate::validate::{Diagnostic, NodeKind, Severity, nodes};

/// Label of the base model in scenario comparisons; not allowed as a scenario name.
pub const BASE: &str = "base";

fn error(code: &'static str, path: String, message: String) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code,
        path,
        message,
    }
}

/// Parameters an override may set by name: those of the distribution, else of the process.
/// Mixtures and distributions given by data, quantiles or entries have none.
fn param_names(dist: Option<&Distribution>, process: Option<&Process>) -> Vec<&'static str> {
    match (dist, process) {
        (Some(Distribution::Mixture { .. }), _) => vec![],
        (Some(d), _) => d.params().into_iter().map(|p| p.0).collect(),
        (None, Some(p)) => p.params().into_iter().map(|p| p.0).collect(),
        (None, None) => vec![],
    }
}

fn kind_name(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Input => "an input",
        NodeKind::Assumption => "an assumption",
        NodeKind::Formula => "a formula",
        NodeKind::Decision => "a decision",
    }
}

/// Problems with a scenario's name and overrides (`E026` names, `E027` overrides that do not fit).
pub(crate) fn check(model: &Model, name: &str, s: &Scenario) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let at = format!("scenarios.{name}");
    if name.trim().is_empty() {
        out.push(error(
            "E026",
            at.clone(),
            "scenario names must not be empty".into(),
        ));
    } else if name.eq_ignore_ascii_case(BASE) {
        out.push(error(
            "E026",
            at.clone(),
            format!("'{name}' names the base model in comparisons; choose another scenario name"),
        ));
    }
    let all = nodes(model);
    let unknown = |k: &str, want: &str| {
        let is = all
            .iter()
            .find(|(n, _)| *n == k)
            .map_or(String::new(), |(_, kind)| {
                format!(" (it is {})", kind_name(*kind))
            });
        format!("'{k}' is not {want} of the model{is}")
    };
    for k in s.inputs.keys() {
        if !model.inputs.contains_key(k) {
            out.push(error(
                "E026",
                format!("{at}.inputs.{k}"),
                unknown(k, "an input"),
            ));
        }
    }
    for (k, o) in &s.assumptions {
        let path = format!("{at}.assumptions.{k}");
        let Some(a) = model.assumptions.get(k) else {
            out.push(error("E026", path, unknown(k, "an assumption")));
            continue;
        };
        if o.dist.is_none() && o.params.is_empty() {
            out.push(error(
                "E027",
                path,
                "give a replacement `dist` or `params` to change".into(),
            ));
            continue;
        }
        let (dist, process) = match &o.dist {
            Some(d) => (Some(d), None),
            None => (a.dist.as_ref(), a.process.as_ref()),
        };
        let allowed = param_names(dist, process);
        let what = match (dist, process) {
            (Some(d), _) => d.kind().replace('_', " "),
            (None, Some(p)) => format!("the {} process", p.kind().replace('_', " ")),
            _ if a.from_forecast.is_some() => "a forecast-backed assumption".into(),
            _ => "an estimate-backed assumption".into(),
        };
        for p in o.params.keys() {
            if !allowed.contains(&p.as_str()) {
                let hint = if allowed.is_empty() {
                    format!("{what} has no parameters to set by name; give a replacement `dist`")
                } else {
                    format!(
                        "'{p}' is not a parameter of {what} (parameters: {})",
                        allowed.join(", ")
                    )
                };
                out.push(error("E027", format!("{path}.params.{p}"), hint));
            }
        }
    }
    out
}

fn with_params<T: Serialize + DeserializeOwned>(x: &T, params: &NamedMap<Param>) -> T {
    let mut v = serde_json::to_value(x).expect("model values serialize");
    let o = v
        .as_object_mut()
        .expect("distributions and processes are maps");
    for (k, p) in params {
        o.insert(
            k.clone(),
            serde_json::to_value(p).expect("params serialize"),
        );
    }
    serde_json::from_value(v).expect("checked parameter names")
}

/// The base model with a checked scenario's overrides written in and no `scenarios`.
pub(crate) fn apply_checked(model: &Model, s: &Scenario) -> Model {
    let mut m = model.clone();
    m.scenarios.clear();
    for (k, v) in &s.inputs {
        m.inputs[k] = v.clone();
    }
    for (k, o) in &s.assumptions {
        let a = &mut m.assumptions[k];
        if let Some(d) = &o.dist {
            a.dist = Some(d.clone());
            a.from_forecast = None;
            a.from_estimate = None;
            a.process = None;
        }
        if !o.params.is_empty() {
            if let Some(d) = &mut a.dist {
                *d = with_params(d, &o.params);
            } else if let Some(p) = &mut a.process {
                *p = with_params(p, &o.params);
            }
        }
    }
    m
}

/// The model of scenario `name`: the base model with its overrides written in and no `scenarios`
/// section. An unknown scenario is `E026`; overrides that do not fit are `E026`/`E027`.
pub fn apply(model: &Model, name: &str) -> Result<Model, Vec<Diagnostic>> {
    let Some(s) = model.scenarios.get(name) else {
        let known: Vec<&str> = model.scenarios.keys().map(String::as_str).collect();
        let hint = if known.is_empty() {
            "the model has no scenarios".to_string()
        } else {
            format!("scenarios: {}", known.join(", "))
        };
        return Err(vec![error(
            "E026",
            "scenarios".into(),
            format!("unknown scenario '{name}' ({hint})"),
        )]);
    };
    let problems = check(model, name, s);
    if problems.is_empty() {
        Ok(apply_checked(model, s))
    } else {
        Err(problems)
    }
}

fn short(v: serde_json::Value) -> String {
    let v = crate::io::presentable_value(v);
    let s = v.as_str().map_or_else(|| v.to_string(), String::from);
    if s.chars().count() > 60 {
        format!("{}…", s.chars().take(59).collect::<String>())
    } else {
        s
    }
}

fn sampling_text(a: &Assumption) -> String {
    match (&a.dist, &a.process, &a.from_forecast, &a.from_estimate) {
        (Some(d), ..) => d.describe(),
        (None, Some(p), ..) => p.describe(),
        (None, None, Some(f), _) => format!("forecast {}", f.forecast),
        (None, None, None, Some(e)) => format!("estimate {}.{}", e.estimate, e.parameter),
        _ => "?".into(),
    }
}

/// A scenario's overrides in words, one line each: `input price: 500 → 480`,
/// `assumption cost (normal): mean 15000 → 16000`,
/// `assumption units: uniform discrete(min 30, max 40) → uniform discrete(min 25, max 35)`.
pub fn describe(model: &Model, s: &Scenario) -> Vec<String> {
    let mut out = Vec::new();
    for (k, v) in &s.inputs {
        let new = short(serde_json::to_value(v).expect("inputs serialize"));
        match model.inputs.get(k) {
            Some(old) => out.push(format!(
                "input {k}: {} → {new}",
                short(serde_json::to_value(old).expect("inputs serialize"))
            )),
            None => out.push(format!("input {k} (not in the model): {new}")),
        }
    }
    for (k, o) in &s.assumptions {
        let Some(a) = model.assumptions.get(k) else {
            out.push(format!("assumption {k} (not in the model)"));
            continue;
        };
        let single = Scenario {
            assumptions: [(k.clone(), o.clone())].into_iter().collect(),
            ..Default::default()
        };
        if !check(model, "_", &single).is_empty() {
            out.push(format!("assumption {k}: invalid override"));
            continue;
        }
        if let (None, Some(d)) = (&o.dist, &a.dist) {
            let base: Vec<(&str, &Param)> = d.params();
            let changes: Vec<String> = o
                .params
                .iter()
                .map(|(p, v)| {
                    let old = base
                        .iter()
                        .find(|b| b.0 == p)
                        .map_or("?".into(), |b| short(serde_json::to_value(b.1).expect("p")));
                    format!("{p} {old} → {}", short(serde_json::to_value(v).expect("p")))
                })
                .collect();
            out.push(format!(
                "assumption {k} ({}): {}",
                d.kind().replace('_', " "),
                changes.join(", ")
            ));
        } else {
            let applied = apply_checked(model, &single);
            out.push(format!(
                "assumption {k}: {} → {}",
                sampling_text(a),
                sampling_text(&applied.assumptions[k])
            ));
        }
    }
    out
}
