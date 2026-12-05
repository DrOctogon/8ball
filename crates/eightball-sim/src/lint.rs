//! Model linter: problems that are valid YAML and valid math but probably mistakes.
//!
//! Warnings (codes W1xx) and notes (I1xx); a model with lint warnings still runs.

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
    // Nodes a decision-tree payoff or probability reads count as used and as results.
    let mut tree_refs = Vec::new();
    for (_, src) in model
        .decision_tree
        .iter()
        .flat_map(eightball_model::DecisionTree::expressions)
    {
        if let Ok(e) = p.compile_expr(src) {
            e.refs(&mut tree_refs);
        }
    }
    for &d in &tree_refs {
        used_by[d] += 1;
    }
    // Nodes each formula reads through PREV (the previous period), which `deps` leaves out.
    let prevs: Vec<Vec<usize>> = p
        .nodes
        .iter()
        .map(|node| {
            let mut refs = Vec::new();
            if let Def::Formula(e) = &node.def {
                prev_refs(e, &mut refs);
            }
            refs
        })
        .collect();
    // Nodes that feed some output (reverse reachability, through PREV references too).
    let mut feeds = vec![false; n];
    let mut stack: Vec<usize> = outputs.iter().chain(&tree_refs).copied().collect();
    while let Some(i) = stack.pop() {
        if feeds[i] {
            continue;
        }
        feeds[i] = true;
        stack.extend(p.deps[i].iter().chain(&prevs[i]).copied());
    }
    // Nodes that depend on some assumption (forward: does uncertainty reach them?). A PREV
    // reference can point later in the evaluation order, so repeat until nothing changes.
    let mut uncertain = vec![false; n];
    let mut changed = true;
    while changed {
        changed = false;
        for &i in &p.order {
            if !uncertain[i]
                && (p.nodes[i].kind == NodeKind::Assumption
                    || p.deps[i].iter().chain(&prevs[i]).any(|&d| uncertain[d]))
            {
                uncertain[i] = true;
                changed = true;
            }
        }
    }

    for (i, node) in p.nodes.iter().enumerate() {
        let path = format!("{}.{}", section(node.kind), node.name);
        let is_output = outputs.contains(&i);
        let prev_referenced = prevs
            .iter()
            .enumerate()
            .any(|(j, r)| j != i && r.contains(&i));
        if !is_output && used_by[i] == 0 && !prev_referenced {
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
            && (!model.outputs.is_empty() || model.decision_tree.is_some())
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

    out.extend(model_lints(model));
    for members in &p.cycles {
        out.push(Diagnostic {
            severity: Severity::Info,
            code: "I101",
            path: format!("formulas.{}", p.nodes[members[0]].name),
            message: format!(
                "circular reference among {} is solved by iteration (at most {} iterations, max change {})",
                p.cycle_names(members),
                p.iteration.max_iterations,
                p.iteration.max_change
            ),
        });
    }
    out
}

/// The lints that read only distributions and correlations, not the formula graph, so they are
/// safe on a model that does not compile (the desktop problems list shows them next to its errors).
pub fn model_lints(model: &Model) -> Vec<Diagnostic> {
    let mut out = Vec::new();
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
        if symmetric
            && a.truncate.as_ref().is_none_or(|t| t.min.is_none())
            && let Ok(dist) = Dist::from_model(d, None)
        {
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

    if let Some(c) = &model.correlations {
        for (a, b, r) in &c.pairs {
            if r.abs() >= 0.99 && a != b {
                out.push(warn("W106", "correlations".into(), format!("{a} and {b} are correlated at {r}; they move almost as one, consider modelling one from the other")));
            }
        }
    }
    out
}

/// Nodes read through `PREV(node, …)` anywhere in `e`.
fn prev_refs(e: &eightball_formula::Expr, out: &mut Vec<usize>) {
    use eightball_formula::Expr::*;
    match e {
        Prev(i, init) => {
            out.push(*i);
            prev_refs(init, out);
        }
        Unary(_, a) => prev_refs(a, out),
        Bin(_, a, b) => {
            prev_refs(a, out);
            prev_refs(b, out);
        }
        Call(_, args) => args.iter().for_each(|a| prev_refs(a, out)),
        _ => {}
    }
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
    fn iterated_cycles_are_noted() {
        let d = lint(
            &eightball_model::io::from_yaml_str(
                "schema: 8ball/v0\nname: t\nsettings: { iteration: { max_iterations: 20 } }\nformulas:\n  b: a / 2\n  a: b + 1\noutputs: { a: {} }\n",
            )
            .unwrap(),
        );
        let note = d.iter().find(|d| d.code == "I101").expect("note");
        assert_eq!(note.severity, Severity::Info);
        assert_eq!(note.path, "formulas.a");
        assert_eq!(
            note.message,
            "circular reference among a, b is solved by iteration (at most 20 iterations, max change 0.001)"
        );
    }

    #[test]
    fn decision_tree_expressions_count_as_uses() {
        let c = codes(
            "schema: 8ball/v0\nname: t\ninputs: { fee: 5, spare: 3 }\nassumptions:\n  units: { dist: { type: uniform, min: 1, max: 2 } }\nformulas:\n  rev: units * 10\n  scratch: rev * 2\noutputs: { scratch: {} }\ndecision_tree:\n  root: d\n  nodes:\n    d: { decision: { options: { a: x, b: y } } }\n    x: { end: { payoff: rev - fee } }\n    y: { end: { payoff: 0 } }\n",
        );
        assert_eq!(c, [("W101", "inputs.spare".to_string())]);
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

    #[test]
    fn assumptions_reaching_an_output_only_through_prev_affect_it() {
        // `units` reads `buyers` only as PREV(buyers), so `keep` and `rate` reach it that way.
        let c = codes(
            "schema: 8ball/v0\nname: t\ntimeline: { periods: 3 }\nassumptions:\n  keep: { dist: { type: uniform, min: 0.8, max: 0.9 } }\n  rate: { dist: { type: uniform, min: 0.2, max: 0.4 } }\nformulas:\n  buyers: PREV(buyers, 0) * keep + 100 * rate\n  units: 50 + PREV(buyers, 0) / 3\noutputs: { units: {} }\n",
        );
        assert!(c.is_empty(), "{c:?}");
    }
}
