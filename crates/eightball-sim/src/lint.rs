//! Model linter: problems that are valid YAML and valid math but probably mistakes.
//!
//! Warnings only (codes W1xx); a model with lint warnings still runs.

use std::collections::HashSet;

use eightball_formula::{Def, Program};
use eightball_model::{Diagnostic, Distribution, Model, NodeKind, Severity};
use eightball_stats::Dist;

fn warn(code: &'static str, path: String, message: String) -> Diagnostic {
    Diagnostic {
        severity: Severity::Warning,
        code,
        path,
        message,
    }
}

/// Lint a model that compiles. Returns no warnings if it does not compile (validation reports that).
pub fn lint(model: &Model) -> Vec<Diagnostic> {
    let Ok(p) = Program::compile(model) else {
        return vec![];
    };
    let mut out = Vec::new();
    let section = |k: NodeKind| match k {
        NodeKind::Input => "inputs",
        NodeKind::Assumption => "assumptions",
        NodeKind::Formula => "formulas",
        NodeKind::Decision => "decisions",
    };

    // Who uses whom (same-period deps plus PREV references count as uses).
    let n = p.nodes.len();
    let mut used_by = vec![0usize; n];
    for (i, ds) in p.deps.iter().enumerate() {
        for &d in ds {
            if d != i {
                used_by[d] += 1;
            }
        }
    }
    let outputs: HashSet<usize> = model.outputs.keys().filter_map(|o| p.index_of(o)).collect();
    // Nodes that feed some output (reverse reachability).
    let mut feeds = vec![false; n];
    let mut stack: Vec<usize> = outputs.iter().copied().collect();
    while let Some(i) = stack.pop() {
        if feeds[i] {
            continue;
        }
        feeds[i] = true;
        stack.extend(p.deps[i].iter().copied());
    }
    // Nodes that depend on some assumption (forward: does uncertainty reach them?).
    let mut uncertain = vec![false; n];
    for &i in &p.order {
        uncertain[i] =
            p.nodes[i].kind == NodeKind::Assumption || p.deps[i].iter().any(|&d| uncertain[d]);
    }

    for (i, node) in p.nodes.iter().enumerate() {
        let path = format!("{}.{}", section(node.kind), node.name);
        let is_output = outputs.contains(&i);
        if !is_output && used_by[i] == 0 && !prev_referenced(&p, i) {
            match node.kind {
                NodeKind::Assumption => out.push(warn("W101", path.clone(), format!("assumption '{}' is not used by any formula, so it has no effect", node.name))),
                NodeKind::Input => out.push(warn("W101", path.clone(), format!("input '{}' is not used by any formula or distribution", node.name))),
                NodeKind::Formula if !model.outputs.is_empty() => {
                    out.push(warn("W102", path.clone(), format!("formula '{}' is not used and is not a forecast; mark it as an output or remove it", node.name)))
                }
                _ => {}
            }
        } else if !is_output
            && !feeds[i]
            && node.kind == NodeKind::Assumption
            && !model.outputs.is_empty()
        {
            out.push(warn(
                "W101",
                path.clone(),
                format!("assumption '{}' does not affect any forecast", node.name),
            ));
        }
        if is_output && !uncertain[i] {
            out.push(warn(
                "W103",
                format!("outputs.{}", node.name),
                format!(
                    "forecast '{}' does not depend on any assumption, so it has no uncertainty",
                    node.name
                ),
            ));
        }
    }

    for (name, a) in &model.assumptions {
        let Some(d) = &a.dist else { continue };
        let path = format!("assumptions.{name}.dist");
        match d {
            Distribution::StudentT { dof, .. } if dof.as_number().is_some_and(|v| v <= 2.0) => out.push(warn(
                "W105",
                path.clone(),
                "Student's t with ≤ 2 degrees of freedom has infinite variance; means and standard deviations will not settle".into(),
            )),
            Distribution::Pareto { shape, .. } if shape.as_number().is_some_and(|v| v <= 2.0) => out.push(warn(
                "W105",
                path.clone(),
                "Pareto with shape ≤ 2 has infinite variance (≤ 1: infinite mean); statistics will not settle".into(),
            )),
            _ => {}
        }
        // Symmetric unbounded distributions for a positive quantity that can still go negative.
        let symmetric = matches!(
            d,
            Distribution::Normal { .. }
                | Distribution::Logistic { .. }
                | Distribution::StudentT { .. }
        );
        if symmetric && a.truncate.as_ref().is_none_or(|t| t.min.is_none()) {
            if let Ok(dist) = Dist::from_model(d, None) {
                let (median, below) = (dist.ppf(0.5), dist.cdf(0.0));
                if median > 0.0 && below > 0.001 {
                    out.push(warn(
                        "W104",
                        path,
                        format!(
                            "{name} can go negative ({:.1}% of trials) although its typical value is positive; if it cannot be negative, truncate at 0 or use a lognormal",
                            below * 100.0
                        ),
                    ));
                }
            }
        }
    }

    if let Some(c) = &model.correlations {
        for (a, b, r) in &c.pairs {
            if r.abs() >= 0.99 && a != b {
                out.push(warn("W106", "correlations".into(), format!("{a} and {b} are correlated at {r}; they move almost as one, consider modelling one from the other")));
            }
        }
    }
    out
}

fn prev_referenced(p: &Program, target: usize) -> bool {
    fn walk(e: &eightball_formula::Expr, t: usize) -> bool {
        use eightball_formula::Expr::*;
        match e {
            Prev(i, init) => *i == t || walk(init, t),
            Unary(_, a) => walk(a, t),
            Bin(_, a, b) => walk(a, t) || walk(b, t),
            Call(_, args) => args.iter().any(|a| walk(a, t)),
            _ => false,
        }
    }
    p.nodes
        .iter()
        .enumerate()
        .any(|(i, n)| i != target && matches!(&n.def, Def::Formula(e) if walk(e, target)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(yaml: &str) -> Vec<(&'static str, String)> {
        lint(&eightball_model::io::from_yaml_str(yaml).unwrap())
            .into_iter()
            .map(|d| (d.code, d.path))
            .collect()
    }

    #[test]
    fn finds_unused_dead_and_certain_nodes() {
        let c = codes(
            "schema: 8ball/v0\nname: t\ninputs: { rate: 0.1, spare: 3 }\nassumptions:\n  units: { dist: { type: uniform, min: 1, max: 2 } }\n  ghost: { dist: { type: uniform, min: 1, max: 2 } }\nformulas:\n  rev: units * 10\n  fixed: rate * 100\n  scratch: rev * 2\noutputs: { rev: {}, fixed: {} }\n",
        );
        for want in [
            ("W101", "inputs.spare"),
            ("W101", "assumptions.ghost"),
            ("W102", "formulas.scratch"),
            ("W103", "outputs.fixed"),
        ] {
            assert!(
                c.contains(&(want.0, want.1.to_string())),
                "{want:?} not in {c:?}"
            );
        }
        assert!(
            !c.iter()
                .any(|(_, p)| p == "assumptions.units" || p == "inputs.rate")
        );
    }

    #[test]
    fn flags_negative_tails_and_infinite_variance() {
        let c = codes(
            "schema: 8ball/v0\nname: t\nassumptions:\n  cost: { dist: { type: normal, mean: 100, sd: 60 } }\n  ok: { dist: { type: normal, mean: 100, sd: 60 }, truncate: { min: 0 } }\n  loss: { dist: { type: pareto, location: 1, shape: 1.5 } }\nformulas:\n  y: cost + ok + loss\noutputs: { y: {} }\n",
        );
        assert!(
            c.contains(&("W104", "assumptions.cost.dist".into())),
            "{c:?}"
        );
        assert!(!c.contains(&("W104", "assumptions.ok.dist".into())));
        assert!(c.contains(&("W105", "assumptions.loss.dist".into())));
    }

    #[test]
    fn prev_self_reference_counts_as_use() {
        let c = codes(
            "schema: 8ball/v0\nname: t\ntimeline: { periods: 3 }\nassumptions:\n  g: { dist: { type: uniform, min: 0, max: 0.1 } }\nformulas:\n  arr: PREV(arr, 10) * (1 + g)\noutputs: { arr: {} }\n",
        );
        assert!(c.is_empty(), "{c:?}");
    }
}
