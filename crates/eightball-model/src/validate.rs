//! Semantic validation beyond what the JSON Schema can express.
//!
//! Validation collects *all* problems rather than stopping at the first, so agents
//! and the UI linter can report everything in one pass.
//! Formula reference checking (unknown names, cycles) lives in `eightball-formula`.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::dist::Distribution;
use crate::types::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    /// A note that needs no action (e.g. a circular reference solved by iteration).
    Info,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Diagnostic {
    pub severity: Severity,
    /// Stable machine-readable code, e.g. `E005`.
    pub code: &'static str,
    /// Dotted path into the model, e.g. `assumptions.cost.dist.sd`.
    pub path: String,
    pub message: String,
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sev = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        };
        write!(f, "{sev}[{}] {}: {}", self.code, self.path, self.message)
    }
}

/// Kind of named node in the computation graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Input,
    Assumption,
    Formula,
    Decision,
}

/// All named computation nodes in declaration order.
pub fn nodes(model: &Model) -> Vec<(&str, NodeKind)> {
    let mut v = Vec::new();
    v.extend(model.inputs.keys().map(|k| (k.as_str(), NodeKind::Input)));
    v.extend(
        model
            .assumptions
            .keys()
            .map(|k| (k.as_str(), NodeKind::Assumption)),
    );
    v.extend(
        model
            .formulas
            .keys()
            .map(|k| (k.as_str(), NodeKind::Formula)),
    );
    v.extend(
        model
            .decisions
            .keys()
            .map(|k| (k.as_str(), NodeKind::Decision)),
    );
    v
}

/// Returns true if `name` is a valid node identifier.
///
/// Identifiers are `[A-Za-z_][A-Za-z0-9_]*`, must not look like an A1 cell
/// reference (e.g. `AB12`), and must not be `TRUE`/`FALSE`.
pub fn is_valid_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return false;
    }
    if name.eq_ignore_ascii_case("true") || name.eq_ignore_ascii_case("false") {
        return false;
    }
    !looks_like_cell_ref(name)
}

fn looks_like_cell_ref(s: &str) -> bool {
    let letters = s.chars().take_while(|c| c.is_ascii_alphabetic()).count();
    let rest = &s[letters..];
    (1..=3).contains(&letters) && !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
}

/// Returns true for an A1-style reference such as `B4` or `AA10`.
pub fn is_valid_cell_ref(s: &str) -> bool {
    let letters = s.chars().take_while(|c| c.is_ascii_uppercase()).count();
    let rest = &s[letters..];
    (1..=3).contains(&letters)
        && !rest.is_empty()
        && !rest.starts_with('0')
        && rest.chars().all(|c| c.is_ascii_digit())
}

struct Ctx {
    out: Vec<Diagnostic>,
}

impl Ctx {
    fn err(&mut self, code: &'static str, path: impl Into<String>, msg: impl Into<String>) {
        self.out.push(Diagnostic {
            severity: Severity::Error,
            code,
            path: path.into(),
            message: msg.into(),
        });
    }
    fn warn(&mut self, code: &'static str, path: impl Into<String>, msg: impl Into<String>) {
        self.out.push(Diagnostic {
            severity: Severity::Warning,
            code,
            path: path.into(),
            message: msg.into(),
        });
    }
}

/// Validate a model; returns all diagnostics (empty = valid).
pub fn validate(model: &Model) -> Vec<Diagnostic> {
    let mut c = Ctx { out: Vec::new() };

    if model.schema != SCHEMA_V0 {
        c.err(
            "E001",
            "schema",
            format!(
                "unsupported schema '{}' (expected '{SCHEMA_V0}')",
                model.schema
            ),
        );
    }
    if model.name.trim().is_empty() {
        c.err("E001", "name", "name must not be empty");
    }

    check_identifiers(model, &mut c);
    check_tables(model, &mut c);
    check_settings(model, &mut c);
    check_assumptions(model, &mut c);
    check_correlations(model, &mut c);
    check_outputs(model, &mut c);
    check_decisions(model, &mut c);
    check_optimize(model, &mut c);
    check_data_and_forecasts(model, &mut c);
    check_estimates(model, &mut c);
    check_grid(model, &mut c);
    check_timeline(model, &mut c);
    check_decision_tree(model, &mut c);
    // Last: a scenario reports only the errors its overrides add to the base model's.
    check_scenarios(model, &mut c);

    if model.outputs.is_empty() && model.decision_tree.is_none() {
        c.warn(
            "W001",
            "outputs",
            "model defines no outputs; simulations will produce no results",
        );
    }

    c.out.sort_by_key(|d| d.severity);
    c.out
}

fn check_scenarios(model: &Model, c: &mut Ctx) {
    let base: Vec<(&str, String, String)> = c
        .out
        .iter()
        .map(|d| (d.code, d.path.clone(), d.message.clone()))
        .collect();
    let mut added = Vec::new();
    for (name, s) in &model.scenarios {
        let problems = crate::scenario::check(model, name, s);
        if !problems.is_empty() {
            added.extend(problems);
            continue;
        }
        let applied = crate::scenario::apply_checked(model, s);
        for d in validate(&applied) {
            if d.severity == Severity::Error
                && !base
                    .iter()
                    .any(|b| b.0 == d.code && b.1 == d.path && b.2 == d.message)
            {
                added.push(Diagnostic {
                    path: format!("scenarios.{name}.{}", d.path),
                    ..d
                });
            }
        }
    }
    c.out.extend(added);
}

fn check_identifiers(model: &Model, c: &mut Ctx) {
    let sections: [(&str, Vec<&String>); 7] = [
        ("inputs", model.inputs.keys().collect()),
        ("assumptions", model.assumptions.keys().collect()),
        ("formulas", model.formulas.keys().collect()),
        ("decisions", model.decisions.keys().collect()),
        ("data", model.data.keys().collect()),
        ("forecasts", model.forecasts.keys().collect()),
        ("estimates", model.estimates.keys().collect()),
    ];
    let mut seen: HashMap<String, &str> = HashMap::new();
    for (section, keys) in &sections {
        for k in keys {
            let path = format!("{section}.{k}");
            if !is_valid_identifier(k) {
                let hint = if looks_like_cell_ref(k) {
                    let letters = k.chars().take_while(|c| c.is_ascii_alphabetic()).count();
                    format!(
                        "'{k}' looks like a spreadsheet cell reference; rename it, e.g. '{}_{}'",
                        &k[..letters],
                        &k[letters..]
                    )
                } else {
                    "use letters, digits and '_', and start with a letter or '_'".to_string()
                };
                c.err("E002", &path, format!("invalid identifier '{k}': {hint}"));
            }
            // Names are case-insensitive, like spreadsheet names.
            let key = k.to_ascii_lowercase();
            if let Some(prev) = seen.get(&key) {
                c.err(
                    "E003",
                    &path,
                    format!(
                        "name '{k}' is already defined in '{prev}' (names are case-insensitive)"
                    ),
                );
            } else {
                seen.insert(key, section);
            }
        }
    }
}

fn check_tables(model: &Model, c: &mut Ctx) {
    for (name, v) in &model.inputs {
        // Row lengths and the numbers of a table (names in a RefTable are resolved by the compiler).
        let rows: Vec<(usize, Vec<f64>)> = match v {
            InputValue::Table(rows) => rows.iter().map(|r| (r.len(), r.clone())).collect(),
            InputValue::RefTable(rows) => rows
                .iter()
                .map(|r| {
                    let numbers = r.iter().filter_map(|c| match c {
                        TableCell::Number(x) => Some(*x),
                        TableCell::Node(_) | TableCell::Text { .. } => None,
                    });
                    (r.len(), numbers.collect())
                })
                .collect(),
            _ => continue,
        };
        let path = format!("inputs.{name}");
        let width = rows.first().map_or(0, |r| r.0);
        if width == 0 {
            c.err(
                "E016",
                &path,
                "a table needs at least one row and one column",
            );
        } else if let Some(i) = rows.iter().position(|r| r.0 != width) {
            c.err(
                "E016",
                format!("{path}.{i}"),
                format!(
                    "every row needs {width} values like the first (got {})",
                    rows[i].0
                ),
            );
        } else if rows.iter().flat_map(|r| &r.1).any(|x| !x.is_finite()) {
            c.err("E016", &path, "table values must be finite");
        }
    }
}

fn check_settings(model: &Model, c: &mut Ctx) {
    let s = &model.settings;
    if s.trials == 0 {
        c.err("E009", "settings.trials", "trials must be >= 1");
    }
    if let Some(it) = &s.iteration {
        if it.max_iterations == 0 {
            c.err(
                "E009",
                "settings.iteration.max_iterations",
                "max_iterations must be >= 1",
            );
        }
        if !(it.max_change >= 0.0 && it.max_change.is_finite()) {
            c.err(
                "E009",
                "settings.iteration.max_change",
                "max_change must be a finite number >= 0",
            );
        }
        for (name, v) in &it.initial {
            let path = format!("settings.iteration.initial.{name}");
            if !model.formulas.contains_key(name) {
                c.err("E009", &path, format!("'{name}' is not a formula"));
            } else if !v.is_finite() {
                c.err("E009", &path, "start values must be finite");
            }
        }
    }
    if let Some(p) = &s.precision {
        if !(p.confidence > 0.0 && p.confidence < 1.0) {
            c.err(
                "E009",
                "settings.precision.confidence",
                "confidence must be in (0, 1)",
            );
        }
        for (i, t) in p.targets.iter().enumerate() {
            let path = format!("settings.precision.targets.{i}");
            if !model.outputs.contains_key(&t.output) {
                c.err(
                    "E009",
                    format!("{path}.output"),
                    format!("unknown output '{}'", t.output),
                );
            }
            match (t.absolute_half_width, t.relative_half_width) {
                (None, None) => c.err(
                    "E009",
                    &path,
                    "set absolute_half_width or relative_half_width",
                ),
                (a, r) => {
                    if a.is_some_and(|v| !(v > 0.0)) || r.is_some_and(|v| !(v > 0.0)) {
                        c.err("E009", &path, "half widths must be > 0");
                    }
                }
            }
            if t.stat == PrecisionStat::Percentile && !t.p.is_some_and(|p| p > 0.0 && p < 1.0) {
                c.err(
                    "E009",
                    format!("{path}.p"),
                    "percentile targets need p in (0, 1)",
                );
            }
        }
    }
}

const ONE_SOURCE: &str = "set exactly one of 'dist', 'from_forecast', 'from_estimate' or 'process'";

/// The parameters an estimate kind offers: lift summaries by name; any coefficient term of an
/// elasticity regression (checked when it runs), `elasticity` being ln(price).
fn check_estimate_parameter(kind: EstimateKind, parameter: &str) -> Result<(), String> {
    match kind {
        EstimateKind::Lift if !["average_lift", "average_dip"].contains(&parameter) => Err(
            format!("a lift estimate offers 'average_lift' or 'average_dip', not '{parameter}'"),
        ),
        _ if parameter.trim().is_empty() => Err("name the parameter, e.g. 'elasticity'".into()),
        _ => Ok(()),
    }
}

fn check_assumptions(model: &Model, c: &mut Ctx) {
    for (name, a) in &model.assumptions {
        let path = format!("assumptions.{name}");
        if let Some(p) = &a.process {
            if a.dist.is_some() || a.from_forecast.is_some() || a.from_estimate.is_some() {
                c.err("E006", &path, ONE_SOURCE);
            } else if a.truncate.is_some() {
                c.err(
                    "E006",
                    format!("{path}.truncate"),
                    "truncate does not apply to a process",
                );
            }
            for (field, msg) in p.param_issues() {
                c.err(
                    "E005",
                    format!("{path}.process.{field}"),
                    format!("{}: {msg}", p.kind()),
                );
            }
            for (field, p) in p.params() {
                if let Param::Expr(e) = p
                    && e.trim().is_empty()
                {
                    c.err(
                        "E005",
                        format!("{path}.process.{field}"),
                        "expression must not be empty",
                    );
                }
                if let Param::Number(v) = p
                    && !v.is_finite()
                {
                    c.err("E005", format!("{path}.process.{field}"), "must be finite");
                }
            }
            continue;
        }
        match (&a.dist, &a.from_forecast, &a.from_estimate) {
            (None, None, None) => c.err("E006", &path, ONE_SOURCE),
            (Some(d), None, None) => check_dist(model, d, &format!("{path}.dist"), c),
            (None, None, Some(fe)) => {
                if !model.estimates.contains_key(&fe.estimate) {
                    c.err(
                        "E012",
                        format!("{path}.from_estimate.estimate"),
                        format!("unknown estimate '{}'", fe.estimate),
                    );
                } else if let Err(e) =
                    check_estimate_parameter(model.estimates[&fe.estimate].kind, &fe.parameter)
                {
                    c.err("E012", format!("{path}.from_estimate.parameter"), e);
                }
            }
            (None, Some(ff), None) => {
                if !model.forecasts.contains_key(&ff.forecast) {
                    c.err(
                        "E012",
                        format!("{path}.from_forecast.forecast"),
                        format!("unknown forecast '{}'", ff.forecast),
                    );
                }
                if ff.aggregate == ForecastAggregate::Period {
                    match (ff.period, model.forecasts.get(&ff.forecast)) {
                        (None, _) => c.err(
                            "E012",
                            format!("{path}.from_forecast.period"),
                            "aggregate 'period' requires 'period'",
                        ),
                        (Some(p), Some(f)) if p == 0 || p > f.horizon => c.err(
                            "E012",
                            format!("{path}.from_forecast.period"),
                            format!("period must be in 1..={}", f.horizon),
                        ),
                        _ => {}
                    }
                }
            }
            _ => c.err("E006", &path, ONE_SOURCE),
        }
        if let Some(t) = &a.truncate {
            if let (Some(lo), Some(hi)) = (t.min, t.max)
                && lo >= hi
            {
                c.err(
                    "E007",
                    format!("{path}.truncate"),
                    format!("min must be < max (got {lo} and {hi})"),
                );
            }
            if t.min.is_none() && t.max.is_none() {
                c.warn(
                    "W002",
                    format!("{path}.truncate"),
                    "truncate has neither min nor max",
                );
            }
        }
    }
}

fn check_dist(model: &Model, d: &Distribution, path: &str, c: &mut Ctx) {
    let parts: Vec<(String, &Distribution)> = match d {
        Distribution::Mixture { components } => components
            .iter()
            .enumerate()
            .map(|(i, c)| (format!("{path}.components.{i}.dist"), &c.dist))
            .collect(),
        other => vec![(path.to_string(), other)],
    };
    for (path, kde) in parts {
        let Distribution::Kde { data, values, .. } = kde else {
            continue;
        };
        if let Some(n) = data
            && !model.data.contains_key(n)
        {
            c.err(
                "E012",
                format!("{path}.data"),
                format!("unknown data source '{n}'"),
            );
        }
        if values.len() > crate::dist::KDE_LARGE {
            c.warn(
                "W013",
                format!("{path}.values"),
                format!(
                    "{} values: kernel density sampling evaluates every value per draw and may be slow",
                    values.len()
                ),
            );
        }
    }
    for (field, msg) in d.param_issues() {
        c.err(
            "E005",
            format!("{path}.{field}"),
            format!("{}: {msg}", d.kind()),
        );
    }
    for (field, p) in d.params() {
        if let Param::Expr(e) = p
            && e.trim().is_empty()
        {
            c.err(
                "E005",
                format!("{path}.{field}"),
                "expression must not be empty",
            );
        }
        if let Param::Number(v) = p
            && !v.is_finite()
        {
            c.err("E005", format!("{path}.{field}"), "must be finite");
        }
    }
}

fn check_correlations(model: &Model, c: &mut Ctx) {
    let Some(corr) = &model.correlations else {
        return;
    };
    let mut seen: HashSet<(String, String)> = HashSet::new();
    for (i, (a, b, r)) in corr.pairs.iter().enumerate() {
        let path = format!("correlations.pairs.{i}");
        for n in [a, b] {
            if !model.assumptions.contains_key(n) {
                c.err("E008", &path, format!("unknown assumption '{n}'"));
            }
        }
        if a == b {
            c.err(
                "E008",
                &path,
                "an assumption cannot be correlated with itself",
            );
        }
        if !(-1.0..=1.0).contains(r) {
            c.err(
                "E008",
                &path,
                format!("coefficient must be in [-1, 1] (got {r})"),
            );
        }
        let key = if a <= b {
            (a.clone(), b.clone())
        } else {
            (b.clone(), a.clone())
        };
        if !seen.insert(key) {
            c.err("E008", &path, format!("duplicate pair ({a}, {b})"));
        }
    }
    match (corr.method, corr.dof) {
        (CorrelationMethod::TCopula, Some(d)) if !(d > 0.0) => {
            c.err("E008", "correlations.dof", "dof must be > 0")
        }
        (m, Some(_)) if m != CorrelationMethod::TCopula => {
            c.warn("W003", "correlations.dof", "dof is only used by t_copula")
        }
        _ => {}
    }
}

fn check_outputs(model: &Model, c: &mut Ctx) {
    let names: HashSet<&str> = nodes(model).into_iter().map(|(n, _)| n).collect();
    for (name, o) in &model.outputs {
        let path = format!("outputs.{name}");
        if !names.contains(name.as_str()) {
            c.err(
                "E004",
                &path,
                format!("output '{name}' does not name an input, assumption, formula or decision"),
            );
        }
        if let Some(b) = &o.certainty
            && let (Some(lo), Some(hi)) = (b.min, b.max)
            && lo > hi
        {
            c.err("E004", format!("{path}.certainty"), "min must be <= max");
        }
        if let Some(r) = &o.risk
            && !(r.confidence > 0.0 && r.confidence < 1.0)
        {
            c.err(
                "E004",
                format!("{path}.risk.confidence"),
                "confidence must be between 0 and 1 (for example 0.95)",
            );
        }
        if let Some(s) = &o.spec {
            if let (Some(l), Some(u)) = (s.lsl, s.usl)
                && l >= u
            {
                c.err("E004", format!("{path}.spec"), "lsl must be < usl");
            }
            if let Some(t) = s.target
                && (s.lsl.is_some_and(|l| t < l) || s.usl.is_some_and(|u| t > u))
            {
                c.warn(
                    "W004",
                    format!("{path}.spec.target"),
                    "target lies outside [lsl, usl]",
                );
            }
        }
    }
}

fn check_decisions(model: &Model, c: &mut Ctx) {
    for (name, d) in &model.decisions {
        let path = format!("decisions.{name}");
        match d {
            Decision::Continuous {
                min,
                max,
                step,
                initial,
            } => {
                if min >= max {
                    c.err(
                        "E010",
                        &path,
                        format!("min must be < max (got {min} and {max})"),
                    );
                }
                if step.is_some_and(|s| !(s > 0.0)) {
                    c.err("E010", format!("{path}.step"), "step must be > 0");
                }
                if initial.is_some_and(|v| v < *min || v > *max) {
                    c.err(
                        "E010",
                        format!("{path}.initial"),
                        "initial must lie in [min, max]",
                    );
                }
            }
            Decision::Integer {
                min,
                max,
                step,
                initial,
            } => {
                if min >= max {
                    c.err(
                        "E010",
                        &path,
                        format!("min must be < max (got {min} and {max})"),
                    );
                }
                if step.is_some_and(|s| s <= 0) {
                    c.err("E010", format!("{path}.step"), "step must be > 0");
                }
                if initial.is_some_and(|v| v < *min || v > *max) {
                    c.err(
                        "E010",
                        format!("{path}.initial"),
                        "initial must lie in [min, max]",
                    );
                }
            }
            Decision::Discrete { values } => {
                if values.len() < 2 {
                    c.err("E010", format!("{path}.values"), "needs at least 2 values");
                }
            }
            Decision::Categorical { values } => {
                if values.len() < 2 {
                    c.err("E010", format!("{path}.values"), "needs at least 2 values");
                }
                let uniq: HashSet<&String> = values.iter().collect();
                if uniq.len() != values.len() {
                    c.err("E010", format!("{path}.values"), "values must be unique");
                }
            }
        }
    }
}

fn check_stat(model: &Model, s: &StatRef, path: &str, c: &mut Ctx) {
    if !model.outputs.contains_key(&s.output) {
        c.err(
            "E011",
            format!("{path}.output"),
            format!("unknown output '{}'", s.output),
        );
    }
    match s.stat {
        StatKind::Percentile if !s.p.is_some_and(|p| p > 0.0 && p < 1.0) => c.err(
            "E011",
            format!("{path}.p"),
            "percentile requires p in (0, 1)",
        ),
        StatKind::ProbAbove | StatKind::ProbBelow if s.threshold.is_none() => c.err(
            "E011",
            format!("{path}.threshold"),
            "prob_above/prob_below require threshold",
        ),
        StatKind::Cvar
            if model
                .outputs
                .get(&s.output)
                .is_some_and(|o| o.risk.is_none()) =>
        {
            c.err(
                "E011",
                format!("{path}.stat"),
                format!(
                    "cvar needs `risk` on output '{}' (for example `risk: {{ confidence: 0.95 }}`)",
                    s.output
                ),
            )
        }
        StatKind::Cpk | StatKind::ZTotal | StatKind::DefectsPpm
            if model.outputs.get(&s.output).is_some_and(|o| {
                o.spec
                    .as_ref()
                    .is_none_or(|sp| sp.lsl.is_none() && sp.usl.is_none())
            }) =>
        {
            c.err(
                "E011",
                format!("{path}.stat"),
                format!(
                    "capability statistics need spec limits (lsl/usl) on output '{}'",
                    s.output
                ),
            )
        }
        _ => {}
    }
}

fn check_optimize(model: &Model, c: &mut Ctx) {
    let Some(opt) = &model.optimize else { return };
    if model.decisions.is_empty() {
        c.err(
            "E011",
            "optimize",
            "optimization requires at least one decision variable",
        );
    }
    if opt.objectives.is_empty() {
        c.err(
            "E011",
            "optimize.objectives",
            "at least one objective is required",
        );
    }
    for (i, o) in opt.objectives.iter().enumerate() {
        check_stat(model, o.stat(), &format!("optimize.objectives.{i}"), c);
    }
    for (i, r) in opt.requirements.iter().enumerate() {
        check_stat(
            model,
            &r.stat_ref(),
            &format!("optimize.requirements.{i}"),
            c,
        );
    }
    for (i, k) in opt.constraints.iter().enumerate() {
        if k.trim().is_empty() {
            c.err(
                "E011",
                format!("optimize.constraints.{i}"),
                "constraint must not be empty",
            );
        }
    }
    if opt.trials_per_candidate == Some(0) {
        c.err("E011", "optimize.trials_per_candidate", "must be >= 1");
    }
    if opt.islands == Some(0) {
        c.err("E011", "optimize.islands", "must be >= 1");
    }
    if opt.islands.is_some_and(|n| n > 1)
        && match opt.algorithm {
            Algorithm::Nsga2 | Algorithm::Bayes => true,
            Algorithm::Auto => opt.objectives.len() > 1,
            Algorithm::CmaEs => false,
        }
    {
        c.warn(
            "W005",
            "optimize.islands",
            "islands apply to CMA-ES only; nsga2 and bayes ignore them",
        );
    }
    if opt.objectives.len() > 1 && opt.algorithm == Algorithm::CmaEs {
        c.warn(
            "W005",
            "optimize.algorithm",
            "cma_es is single-objective; multiple objectives will be scalarized (use nsga2 or auto for a Pareto front)",
        );
    }
}

/// Structural checks of one preparation step; column names are checked when the data is read.
fn check_prepare_step(step: &PrepareStep, path: &str, c: &mut Ctx) {
    let blank = |s: &str| s.trim().is_empty();
    let mut err = |field: &str, msg: &str| {
        let p = if field.is_empty() {
            path.to_string()
        } else {
            format!("{path}.{field}")
        };
        c.err("E012", p, format!("{}: {msg}", step.kind()));
    };
    match step {
        PrepareStep::Compute { name, expr } => {
            if blank(name) {
                err("name", "name the new column");
            }
            if blank(expr) {
                err("expr", "expr must not be empty");
            }
        }
        PrepareStep::Recode(r) => {
            if r.name.as_deref().is_some_and(blank) {
                err("name", "name must not be empty");
            }
            match (&r.map, &r.bins) {
                (Some(_), None) if !r.labels.is_empty() => {
                    err("labels", "labels go with `bins`, not `map`")
                }
                (Some(_), None) => {}
                (None, Some(edges)) => {
                    if edges.len() < 2 || edges.iter().any(|e| !e.is_finite()) {
                        err("bins", "give at least 2 finite edges");
                    } else if edges.windows(2).any(|w| w[1] <= w[0]) {
                        err("bins", "edges must increase");
                    } else if r.labels.len() != edges.len() - 1 {
                        err(
                            "labels",
                            &format!(
                                "{} edges need {} labels (one per bin), got {}",
                                edges.len(),
                                edges.len() - 1,
                                r.labels.len()
                            ),
                        );
                    }
                }
                _ => err("", "give either `map` or `bins` (with `labels`)"),
            }
        }
        PrepareStep::Filter(f) => {
            let tests = usize::from(f.equals.is_some())
                + usize::from(f.one_of.is_some())
                + usize::from(f.not_in.is_some());
            match (&f.expr, &f.column) {
                (Some(e), None) if tests == 0 => {
                    if blank(e) {
                        err("expr", "expr must not be empty");
                    }
                }
                (None, Some(_)) if tests == 1 => {}
                _ => err(
                    "",
                    "give `expr`, or `column` with one of `equals`, `in` or `not_in`",
                ),
            }
        }
        PrepareStep::Sort { by, .. } => {
            if by.is_empty() {
                err("by", "name at least one column");
            }
        }
        PrepareStep::Aggregate { columns, .. } => {
            if columns.is_empty() {
                err("columns", "name at least one output column");
            }
        }
        PrepareStep::PivotWider { id, .. } => {
            if id.names().is_empty() {
                err("id", "name at least one id column");
            }
        }
        PrepareStep::PivotLonger {
            names_to,
            values_to,
            ..
        } => {
            if blank(names_to) || blank(values_to) || names_to == values_to {
                err(
                    "",
                    "names_to and values_to must be two different column names",
                );
            }
        }
        PrepareStep::Rename(map) => {
            if map.values().any(|n| blank(n)) {
                err("", "new names must not be empty");
            }
        }
        PrepareStep::Select(cols) => {
            if cols.is_empty() {
                err("", "name at least one column");
            } else if cols.iter().collect::<HashSet<_>>().len() != cols.len() {
                err("", "columns must not repeat");
            }
        }
        PrepareStep::DropMissing { .. } => {}
        PrepareStep::FillMissing(f) => {
            if f.value.is_some() == f.method.is_some() {
                err("", "give either `value` or `method`");
            }
        }
    }
}

fn check_estimates(model: &Model, c: &mut Ctx) {
    for (name, e) in &model.estimates {
        let path = format!("estimates.{name}");
        for (field, entry) in [("data", Some(&e.data)), ("holidays", e.holidays.as_ref())] {
            if let Some(entry) = entry
                && !model.data.contains_key(entry)
            {
                c.err(
                    "E012",
                    format!("{path}.{field}"),
                    format!("unknown data source '{entry}'"),
                );
            }
        }
        let (needs, field) = match e.kind {
            EstimateKind::Elasticity => (e.price.is_none(), "price"),
            EstimateKind::Lift => (e.promotion.is_none(), "promotion"),
        };
        if needs {
            c.err(
                "E012",
                format!("{path}.{field}"),
                format!(
                    "a {} estimate needs the '{field}' column",
                    kind_name(e.kind)
                ),
            );
        }
        let misplaced: &[(&str, bool)] = match e.kind {
            EstimateKind::Elasticity => &[("trend", !e.trend), ("dip_periods", e.dip_periods > 0)],
            EstimateKind::Lift => &[("price", e.price.is_some()), ("depth", e.depth.is_some())],
        };
        for (field, set) in misplaced {
            if *set {
                c.err(
                    "E012",
                    format!("{path}.{field}"),
                    format!(
                        "'{field}' does not apply to a {} estimate",
                        kind_name(e.kind)
                    ),
                );
            }
        }
    }
}

fn kind_name(k: EstimateKind) -> &'static str {
    match k {
        EstimateKind::Elasticity => "elasticity",
        EstimateKind::Lift => "lift",
    }
}

fn check_data_and_forecasts(model: &Model, c: &mut Ctx) {
    for (name, d) in &model.data {
        if d.source.trim().is_empty() {
            c.err(
                "E012",
                format!("data.{name}.source"),
                "source must not be empty",
            );
        }
        if let Some(f) = &d.fetch
            && !f.get("source").is_some_and(serde_json::Value::is_string)
        {
            c.err(
                "E015",
                format!("data.{name}.fetch"),
                "fetch must be a request with a `source`, e.g. `{source: fred, series: CPIAUCSL}`",
            );
        }
        if let Some(r) = &d.resample
            && r.week_end.is_some()
            && r.to != crate::ResampleFrequency::Weekly
        {
            c.err(
                "E012",
                format!("data.{name}.resample.week_end"),
                "week_end only applies to `to: weekly`",
            );
        }
        for (i, step) in d.prepare.iter().enumerate() {
            check_prepare_step(step, &format!("data.{name}.prepare[{i}]"), c);
        }
    }
    for (name, f) in &model.forecasts {
        let path = format!("forecasts.{name}");
        if !model.data.contains_key(&f.series) {
            c.err(
                "E012",
                format!("{path}.series"),
                format!("unknown data source '{}'", f.series),
            );
        } else if let Some(d) = model.data.get(&f.series)
            && d.value.is_none()
        {
            c.warn(
                "W006",
                format!("data.{}.value", f.series),
                "time series should name a value column",
            );
        }
        for (i, r) in f.regressors.iter().enumerate() {
            if !model.data.contains_key(&r.series) {
                c.err(
                    "E012",
                    format!("{path}.regressors[{i}].series"),
                    format!("unknown data source '{}'", r.series),
                );
            }
        }
        if let Some(a) = &f.arima {
            match a.order {
                Some(_) if a.search != crate::ArimaSearch::Exact => c.err(
                    "E012",
                    format!("{path}.arima.search"),
                    "`search` applies to automatic orders; remove `order` or `search`",
                ),
                None if a.seasonal != [0; 3] || a.constant => c.err(
                    "E012",
                    format!("{path}.arima.order"),
                    "`seasonal` and `constant` need fixed `order`",
                ),
                _ => {}
            }
        }
        if let MethodSelection::List(l) = &f.methods
            && l.contains(&crate::ForecastMethod::MultipleLinearRegression)
            && f.regressors.is_empty()
        {
            c.err(
                "E012",
                format!("{path}.methods"),
                "multiple_linear_regression needs 'regressors'",
            );
        }
        if let MethodSelection::List(l) = &f.methods
            && l.contains(&crate::ForecastMethod::RegressionArima)
            && f.regressors.is_empty()
        {
            c.err(
                "E012",
                format!("{path}.methods"),
                "regression_arima needs 'regressors'",
            );
        }
        if let Some(h) = &f.hierarchy {
            let hp = format!("{path}.hierarchy");
            if h.node.trim().is_empty() {
                c.err(
                    "E012",
                    format!("{hp}.node"),
                    "name the hierarchy node to use",
                );
            }
            match (&h.id, &h.edges, h.keys.is_empty()) {
                (Some(_), Some(_), true) | (None, None, false) => {}
                _ => c.err(
                    "E012",
                    hp.clone(),
                    "give `id` with `edges`, or `keys` (not both)",
                ),
            }
            if h.crossed && h.keys.is_empty() {
                c.err("E012", format!("{hp}.crossed"), "`crossed` needs `keys`");
            }
            if h.crossed
                && matches!(
                    h.method,
                    crate::ReconcileMethod::TopDown | crate::ReconcileMethod::MiddleOut
                )
            {
                c.err(
                    "E012",
                    format!("{hp}.method"),
                    "top_down and middle_out need a tree; crossed keys are grouped",
                );
            }
            if h.method == crate::ReconcileMethod::MiddleOut && h.level.is_none() {
                c.err("E012", format!("{hp}.level"), "middle_out needs `level`");
            }
            if !f.regressors.is_empty()
                || !f.events.is_empty()
                || f.events_from.is_some()
                || f.arima.as_ref().is_some_and(|a| a.order.is_some())
            {
                c.err(
                    "E012",
                    hp.clone(),
                    "hierarchy forecasts do not support regressors, events or fixed ARIMA orders",
                );
            }
            if let MethodSelection::List(l) = &f.methods
                && l.contains(&crate::ForecastMethod::ChronosBolt)
            {
                c.err("E012", format!("{path}.methods"), "hierarchy forecasts need classical methods (joint paths are simulated from each model)");
            }
            if model
                .data
                .get(&f.series)
                .is_some_and(|d| d.resample.is_some())
            {
                c.err(
                    "E012",
                    hp.clone(),
                    format!(
                        "hierarchy forecasts do not support `resample` (data '{}')",
                        f.series
                    ),
                );
            }
        }
        if f.validation.as_ref().is_some_and(|v| v.vintages)
            && let Some(d) = model.data.get(&f.series)
            && (d.resample.is_some() || !d.prepare.is_empty())
        {
            // As-published values are read raw from the vintages file, so they cannot be transformed.
            let field = if d.resample.is_some() {
                "resample"
            } else {
                "prepare"
            };
            c.err(
                "E012",
                format!("{path}.validation.vintages"),
                format!(
                    "vintages are not supported with `{field}` (data '{}')",
                    f.series
                ),
            );
        }
        for (i, e) in f.events.iter().enumerate() {
            if e.duration == 0 {
                c.err(
                    "E012",
                    format!("{path}.events[{i}].duration"),
                    "duration must be >= 1",
                );
            }
            if e.every == Some(0) {
                c.err(
                    "E012",
                    format!("{path}.events[{i}].every"),
                    "every must be >= 1",
                );
            }
            if e.every.is_some() && !e.dates.is_empty() {
                c.err(
                    "E012",
                    format!("{path}.events[{i}]"),
                    "set either 'every' or 'dates', not both",
                );
            }
        }
        for n in f.events_from.as_ref().map_or(&[][..], |e| e.names()) {
            match model.data.get(n) {
                None => c.err(
                    "E012",
                    format!("{path}.events_from"),
                    format!("unknown data source '{n}'"),
                ),
                Some(d) if d.time.is_none() => c.err(
                    "E012",
                    format!("{path}.events_from"),
                    format!("data '{n}' needs a `time` column to give event dates"),
                ),
                Some(_) => {}
            }
        }
        if f.chronos_model.is_some()
            && !matches!(&f.methods, MethodSelection::List(l) if l.contains(&ForecastMethod::ChronosBolt))
        {
            c.err(
                "E012",
                format!("{path}.chronos_model"),
                "chronos_model needs chronos_bolt in methods",
            );
        }
        if f.chronos_model == Some(ChronosModel::Chronos2Small) && f.horizon > 672 {
            c.err(
                "E012",
                format!("{path}.horizon"),
                "chronos-2-small forecasts at most 672 periods",
            );
        }
        if f.horizon == 0 {
            c.err("E012", format!("{path}.horizon"), "horizon must be >= 1");
        }
        if let Some(v) = &f.validation
            && v.size == 0
        {
            c.err(
                "E012",
                format!("{path}.validation.size"),
                "size must be >= 1",
            );
        }
        if let Some(v) = &f.validation
            && v.vintages
        {
            let fred = model
                .data
                .get(&f.series)
                .and_then(|d| d.fetch.as_ref())
                .is_some_and(|r| r["source"] == "fred" && r.get("vintage").is_none());
            if !matches!(
                v.kind,
                ValidationKind::Holdout | ValidationKind::RollingWindows
            ) {
                c.err(
                    "E012",
                    format!("{path}.validation.vintages"),
                    "vintages apply to kinds 'holdout' and 'rolling_windows'",
                );
            } else if !fred {
                c.err(
                    "E012",
                    format!("{path}.validation.vintages"),
                    format!(
                        "vintages need data '{}' fetched from FRED (`fetch: {{ source: fred, series: ... }}` without `vintage`)",
                        f.series
                    ),
                );
            }
        }
        if let Some(v) = &f.validation
            && let Some(stride) = v.stride
        {
            if v.kind != ValidationKind::RollingWindows {
                c.err(
                    "E012",
                    format!("{path}.validation.stride"),
                    "stride applies only to kind 'rolling_windows'",
                );
            } else if stride == 0 {
                c.err(
                    "E012",
                    format!("{path}.validation.stride"),
                    "stride must be >= 1",
                );
            }
        }
        if let Some(v) = &f.validation
            && v.kind == ValidationKind::RollingWindows
            && (!f.events.is_empty()
                || f.events_from.is_some()
                || (!f.regressors.is_empty()
                    && !matches!(&f.methods, MethodSelection::List(l)
                        if l.contains(&ForecastMethod::RegressionArima))))
        {
            c.err(
                "E012",
                format!("{path}.validation.kind"),
                "rolling_windows does not support events, or regressors without `methods` including regression_arima",
            );
        }
        if let (Some(v), MethodSelection::List(l)) = (&f.validation, &f.methods)
            && v.kind == ValidationKind::RollingWindows
            && l.iter().any(|m| {
                matches!(
                    m,
                    ForecastMethod::MultipleLinearRegression | ForecastMethod::ChronosBolt
                )
            })
        {
            c.err(
                "E012",
                format!("{path}.methods"),
                "rolling_windows does not support multiple_linear_regression or chronos_bolt yet",
            );
        }
        if let Some(i) = f.interval
            && !(i > 0.0 && i < 1.0)
        {
            c.err(
                "E012",
                format!("{path}.interval"),
                "interval must be in (0, 1)",
            );
        }
        if let MethodSelection::List(l) = &f.methods
            && l.is_empty()
        {
            c.err(
                "E012",
                format!("{path}.methods"),
                "method list must not be empty (use 'auto')",
            );
        }
    }
}

fn check_grid(model: &Model, c: &mut Ctx) {
    let Some(g) = &model.grid else { return };
    let names: HashSet<&str> = nodes(model).into_iter().map(|(n, _)| n).collect();
    let mut mapped: HashMap<&str, &str> = HashMap::new();
    for (cell, node) in &g.cells {
        let path = format!("grid.cells.{cell}");
        if !is_valid_cell_ref(cell) {
            c.err(
                "E013",
                &path,
                format!("invalid cell reference '{cell}' (expected A1 style, e.g. B4)"),
            );
        }
        if !names.contains(node.as_str()) {
            c.err("E013", &path, format!("unknown node '{node}'"));
        }
        if let Some(prev) = mapped.insert(node.as_str(), cell.as_str()) {
            c.warn(
                "W007",
                &path,
                format!("node '{node}' is also mapped to {prev}"),
            );
        }
    }
}

fn check_timeline(model: &Model, c: &mut Ctx) {
    match &model.timeline {
        Some(t) => {
            if t.periods == 0 || t.periods > 10_000 {
                c.err(
                    "E014",
                    "timeline.periods",
                    "periods must be between 1 and 10,000",
                );
            }
            if !t.labels.is_empty() && t.labels.len() != t.periods as usize {
                c.err(
                    "E014",
                    "timeline.labels",
                    format!("{} labels given for {} periods", t.labels.len(), t.periods),
                );
            }
        }
        None => {
            for (name, a) in &model.assumptions {
                if a.per_period {
                    c.err(
                        "E014",
                        format!("assumptions.{name}.per_period"),
                        "per_period needs a timeline",
                    );
                }
                if a.process.is_some() {
                    c.err(
                        "E014",
                        format!("assumptions.{name}.process"),
                        "a process needs a timeline (one step per period)",
                    );
                }
            }
        }
    }
}

/// Tree structure and criterion are `E017`; branch probabilities `E018`. Expressions are
/// checked when the model compiles.
fn check_decision_tree(model: &Model, c: &mut Ctx) {
    let Some(tree) = &model.decision_tree else {
        return;
    };
    let base = "decision_tree";
    match &tree.criterion {
        TreeCriterion::ExpectedValue => {}
        TreeCriterion::CertaintyEquivalent { risk_tolerance: r } => {
            if !(r.is_finite() && *r > 0.0) {
                c.err(
                    "E017",
                    format!("{base}.criterion"),
                    "risk_tolerance must be a positive number",
                );
            }
        }
        TreeCriterion::Cvar { alpha } => {
            if !(*alpha > 0.0 && *alpha <= 1.0) {
                c.err(
                    "E017",
                    format!("{base}.criterion"),
                    "alpha must be greater than 0 and at most 1",
                );
            }
        }
    }
    if !tree.nodes.contains_key(&tree.root) {
        c.err(
            "E017",
            format!("{base}.root"),
            format!("unknown node '{}'", tree.root),
        );
    }
    for (name, node) in &tree.nodes {
        let path = format!("{base}.nodes.{name}");
        let child = |c: &mut Ctx, at: String, child: &str| {
            if !tree.nodes.contains_key(child) {
                c.err("E017", at, format!("unknown node '{child}'"));
            }
        };
        match node {
            TreeNode::Decision { options } => {
                if options.is_empty() {
                    c.err(
                        "E017",
                        format!("{path}.decision.options"),
                        "a decision needs at least one option",
                    );
                }
                for (label, ch) in options {
                    child(c, format!("{path}.decision.options.{label}"), ch);
                }
            }
            TreeNode::Chance { branches } => {
                if branches.is_empty() {
                    c.err(
                        "E017",
                        format!("{path}.chance.branches"),
                        "a chance node needs at least one branch",
                    );
                }
                let mut sum = Some(0.0);
                for (i, b) in branches.iter().enumerate() {
                    child(c, format!("{path}.chance.branches.{i}.child"), &b.child);
                    match b.p.as_number() {
                        Some(p) if !(0.0..=1.0).contains(&p) => {
                            c.err(
                                "E018",
                                format!("{path}.chance.branches.{i}.p"),
                                format!("probability {p} is not between 0 and 1"),
                            );
                            sum = None;
                        }
                        Some(p) => sum = sum.map(|s| s + p),
                        None => sum = None,
                    }
                }
                if let Some(s) = sum.filter(|s| (s - 1.0).abs() > 1e-9) {
                    c.err(
                        "E018",
                        format!("{path}.chance.branches"),
                        format!("branch probabilities sum to {s}, not 1"),
                    );
                }
            }
            TreeNode::End { payoff } => {
                if payoff.as_number().is_some_and(|x| !x.is_finite()) {
                    c.err(
                        "E017",
                        format!("{path}.end.payoff"),
                        "payoff must be finite",
                    );
                }
            }
        }
    }
    // Cycles and unreachable nodes: depth-first from the root (0 new, 1 on the path, 2 done).
    let Some(root) = tree.nodes.get_index_of(&tree.root) else {
        return;
    };
    let children = |i: usize| -> Vec<usize> {
        match &tree.nodes[i] {
            TreeNode::Decision { options } => options
                .values()
                .filter_map(|ch| tree.nodes.get_index_of(ch))
                .collect(),
            TreeNode::Chance { branches } => branches
                .iter()
                .filter_map(|b| tree.nodes.get_index_of(&b.child))
                .collect(),
            TreeNode::End { .. } => vec![],
        }
    };
    let mut state = vec![0u8; tree.nodes.len()];
    let mut stack = vec![(root, 0usize)];
    state[root] = 1;
    while let Some((i, next)) = stack.pop() {
        let ch = children(i);
        match ch.get(next) {
            Some(&j) => {
                stack.push((i, next + 1));
                match state[j] {
                    0 => {
                        state[j] = 1;
                        stack.push((j, 0));
                    }
                    1 => c.err(
                        "E017",
                        format!("{base}.nodes.{}", tree.nodes.get_index(i).expect("node").0),
                        format!(
                            "cycle: '{}' leads back to '{}'",
                            tree.nodes.get_index(i).expect("node").0,
                            tree.nodes.get_index(j).expect("node").0
                        ),
                    ),
                    _ => {}
                }
            }
            None => state[i] = 2,
        }
    }
    for (i, name) in tree.nodes.keys().enumerate() {
        if state[i] == 0 {
            c.err(
                "E017",
                format!("{base}.nodes.{name}"),
                format!("node '{name}' cannot be reached from the root"),
            );
        }
    }
}
