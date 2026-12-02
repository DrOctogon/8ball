//! Optimization tests on the newsvendor problem, whose optimum is known analytically:
//! demand D ~ N(100, 20), price 10, unit cost 6 → order Q* = 100 + 20 Φ⁻¹(0.4) ≈ 94.93.

use eightball_model::{Algorithm, io};
use eightball_opt::{Method, OptOptions, apply, optimize};

const BASE: &str = "schema: 8ball/v0
name: newsvendor
settings: { trials: 4000, seed: 11 }
inputs: { price: 10, unit_cost: 6 }
assumptions:
  demand: { dist: { type: normal, mean: 100, sd: 20 } }
formulas:
  sold: MIN(order, demand)
  profit: price * sold - unit_cost * order
outputs:
  profit: {}
";

fn model(decisions: &str, optimize_section: &str) -> eightball_model::Model {
    io::from_yaml_str(&format!(
        "{BASE}decisions:\n{decisions}optimize:\n{optimize_section}"
    ))
    .unwrap()
}

const MAX_PROFIT: &str =
    "  objectives: [{ maximize: { output: profit, stat: mean } }]\n  trials_per_candidate: 4000\n";

#[test]
fn cma_es_finds_the_newsvendor_optimum() {
    let m = model(
        "  order: { type: continuous, min: 50, max: 150 }\n",
        MAX_PROFIT,
    );
    let r = optimize(&m, &OptOptions::default()).unwrap();
    assert_eq!(r.method, Method::CmaEs);
    let best = r.best_candidate().unwrap();
    let q = best.decisions["order"];
    assert!((q - 94.93).abs() < 2.5, "order {q}");
    // Expected profit at Q*: 10·E[min(Q, D)] − 6Q ≈ 322.7.
    assert!(
        (best.objectives[0] - 322.7).abs() < 5.0,
        "{}",
        best.objectives[0]
    );
    assert!(r.evaluations <= r.budget);
    // Deterministic for a seed.
    let again = optimize(&m, &OptOptions::default()).unwrap();
    assert_eq!(again.best_candidate().unwrap().decisions, best.decisions);
}

#[test]
fn bayesian_optimization_gets_close_with_few_simulations() {
    let m = model(
        "  order: { type: continuous, min: 50, max: 150 }\n",
        MAX_PROFIT,
    );
    let r = optimize(
        &m,
        &OptOptions {
            algorithm: Some(Algorithm::Bayes),
            max_candidates: Some(25),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(r.method, Method::Bayes);
    assert!(r.evaluations <= 25);
    let q = r.best_candidate().unwrap().decisions["order"];
    assert!((q - 94.93).abs() < 5.0, "order {q}");
}

#[test]
fn integer_decisions_and_deterministic_constraints() {
    let m = model(
        "  order: { type: integer, min: 50, max: 150 }\n",
        "  objectives: [{ maximize: { output: profit, stat: mean } }]\n  constraints: [\"order * unit_cost <= 540\"]\n  trials_per_candidate: 2000\n",
    );
    let r = optimize(&m, &OptOptions::default()).unwrap();
    // The budget caps spending at 540 → at most 90 units, and profit still rises up to 90.
    assert_eq!(r.best_candidate().unwrap().decisions["order"], 90.0);
    // Infeasible candidates are logged but never chosen.
    assert!(
        r.candidates
            .iter()
            .any(|c| !c.feasible && c.decisions["order"] > 90.0)
    );
}

#[test]
fn chance_constraints_bind() {
    // P5 of profit ≥ 200: in bad years profit ≈ 10·D − 6Q with D at its 5th percentile (67.1),
    // so Q ≤ (671 − 200)/6 ≈ 78.5. Mean profit increases in Q there, so the optimum is ≈ 78.5.
    let m = model(
        "  order: { type: continuous, min: 50, max: 150 }\n",
        "  objectives: [{ maximize: { output: profit, stat: mean } }]\n  requirements: [{ output: profit, stat: percentile, p: 0.05, op: ge, value: 200 }]\n",
    );
    // No trials_per_candidate: adaptive (search at settings.trials ≤ 1000, refine the leaders).
    let r = optimize(&m, &OptOptions::default()).unwrap();
    let best = r.best_candidate().unwrap();
    assert!(best.refined, "the winner comes from the refinement stage");
    assert!(best.trials > r.trials_per_candidate);
    let q = best.decisions["order"];
    assert!((q - 78.5).abs() < 2.5, "order {q}");
    assert!(best.requirements[0] >= 200.0);
}

#[test]
fn grid_search_over_discrete_options() {
    let m = model(
        "  order: { type: discrete, values: [80, 95, 110] }\n",
        MAX_PROFIT,
    );
    let r = optimize(&m, &OptOptions::default()).unwrap();
    assert_eq!(r.method, Method::Grid);
    assert_eq!(r.evaluations, 3);
    assert_eq!(r.best_candidate().unwrap().decisions["order"], 95.0);
    // Apply writes the solution back as the decision's default.
    let applied = apply(&m, &r.best_candidate().unwrap().decisions);
    assert_eq!(
        eightball_sim::runner::default_decision_value(&applied.decisions["order"]),
        95.0
    );
}

#[test]
fn categorical_supplier_choice() {
    let text = BASE
        .replace(
            "inputs: { price: 10, unit_cost: 6 }",
            "inputs: { price: 10 }",
        )
        .replace(
            "formulas:\n",
            "formulas:\n  unit_cost: CHOOSE(supplier, 6.5, 5.5, 7)\n",
        )
        + "decisions:\n  supplier: { type: categorical, values: [local, overseas, premium] }\n  order: { type: integer, min: 50, max: 150, step: 5 }\noptimize:\n"
        + MAX_PROFIT;
    let m = io::from_yaml_str(&text).unwrap();
    let r = optimize(&m, &OptOptions::default()).unwrap();
    let best = r.best_candidate().unwrap();
    assert_eq!(best.decisions["supplier"], 2.0, "overseas is cheapest");
    assert_eq!(r.method, Method::Grid, "3 × 21 combinations fit the budget");
}

#[test]
fn two_objectives_give_a_pareto_front() {
    let m = model(
        "  order: { type: continuous, min: 50, max: 150 }\n",
        "  objectives:\n    - { maximize: { output: profit, stat: mean } }\n    - { minimize: { output: profit, stat: std } }\n  trials_per_candidate: 1000\n  max_candidates: 300\n",
    );
    let r = optimize(&m, &OptOptions::default()).unwrap();
    assert_eq!(r.method, Method::Nsga2);
    assert!(r.pareto.len() >= 5, "{}", r.pareto.len());
    // Past the profit-maximizing order, more stock only adds risk: those orders are dominated.
    let mut front: Vec<(f64, f64, f64)> = r
        .pareto
        .iter()
        .map(|&i| {
            let c = &r.candidates[i];
            (c.decisions["order"], c.objectives[0], c.objectives[1])
        })
        .collect();
    front.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(front.iter().all(|f| f.0 < 99.0), "{front:?}");
    for w in front.windows(2) {
        assert!(
            w[1].1 >= w[0].1 - 1e-9 && w[1].2 >= w[0].2 - 1e-9,
            "{front:?}"
        );
    }
}

#[test]
fn errors_are_reported() {
    let m = model(
        "  order: { type: continuous, min: 50, max: 150 }\n",
        "  objectives: [{ maximize: { output: profit, stat: mean } }]\n  constraints: [\"order + demand <= 10\"]\n",
    );
    let e = optimize(&m, &OptOptions::default()).unwrap_err();
    assert!(e.to_string().contains("only decisions"), "{e}");
    let m = model(
        "  order: { type: continuous, min: 50, max: 150 }\n",
        "  objectives: [{ maximize: { output: profit, stat: mean } }]\n  constraints: [\"order * 2\"]\n",
    );
    assert!(
        optimize(&m, &OptOptions::default())
            .unwrap_err()
            .to_string()
            .contains("comparison")
    );
}

/// Two independent normal assets; `w` is the share in asset `a`.
fn mix(a: &str, b: &str, risk: &str, optimize_section: &str) -> eightball_model::Model {
    io::from_yaml_str(&format!(
        "schema: 8ball/v0\nname: mix\nsettings: {{ trials: 5000, seed: 5, sampling: latin_hypercube }}\nassumptions:\n  a: {{ dist: {{ type: normal, {a} }} }}\n  b: {{ dist: {{ type: normal, {b} }} }}\nformulas:\n  ret: w * a + (1 - w) * b\noutputs:\n  ret: {{ {risk} }}\ndecisions:\n  w: {{ type: continuous, min: 0, max: 1 }}\noptimize:\n{optimize_section}"
    ))
    .unwrap()
}

/// CVaR 95% of N(mean, sd), lower tail: mean − sd·φ(1.6449)/0.05.
fn normal_cvar95(mean: f64, sd: f64) -> f64 {
    mean - 2.0627 * sd
}

#[test]
fn cvar_objective_finds_the_minimum_risk_mix() {
    // Equal means, so CVaR is best where variance 100w² + 400(1 − w)² is least: w* = 0.8, sd √80.
    let m = mix(
        "mean: 10, sd: 10",
        "mean: 10, sd: 20",
        "risk: {}",
        "  objectives: [{ maximize: { output: ret, stat: cvar } }]\n  trials_per_candidate: 5000\n",
    );
    let r = optimize(&m, &OptOptions::default()).unwrap();
    let best = r.best_candidate().unwrap();
    let w = best.decisions["w"];
    assert!((w - 0.8).abs() < 0.03, "w {w}");
    let want = normal_cvar95(10.0, 80f64.sqrt());
    assert!(
        (best.objectives[0] - want).abs() < 0.3,
        "cvar {} vs {want}",
        best.objectives[0]
    );
    // The optimized number is the reported one.
    let run = eightball_sim::run(
        &apply(&m, &best.decisions),
        &eightball_sim::RunOptions {
            trials: Some(5_000),
            ..Default::default()
        },
    )
    .unwrap();
    let reported = run.output("ret").unwrap().risk.as_ref().unwrap().cvar;
    assert!((reported - best.objectives[0]).abs() < 1e-9, "{reported}");

    // Upper tail (cost-like): minimizing CVaR finds the same mix.
    let m = mix(
        "mean: 10, sd: 10",
        "mean: 10, sd: 20",
        "risk: { tail: upper }",
        "  objectives: [{ minimize: { output: ret, stat: cvar } }]\n  trials_per_candidate: 5000\n",
    );
    let best = optimize(&m, &OptOptions::default()).unwrap();
    let best = best.best_candidate().unwrap();
    assert!(
        (best.decisions["w"] - 0.8).abs() < 0.03,
        "{:?}",
        best.decisions
    );
    assert!((best.objectives[0] - (20.0 - want)).abs() < 0.3);
}

#[test]
fn cvar_requirement_binds() {
    // a is the better but riskier asset. All-in (w = 1) has CVaR 10 − 20.6 = −10.6, so the floor
    // of −5 binds: 5 + 5w − 2.0627·√(100w² + 4(1 − w)²) = −5 at w ≈ 0.635.
    let m = mix(
        "mean: 10, sd: 10",
        "mean: 5, sd: 2",
        "risk: {}",
        "  objectives: [{ maximize: { output: ret, stat: mean } }]\n  requirements: [{ output: ret, stat: cvar, op: ge, value: -5 }]\n  trials_per_candidate: 5000\n",
    );
    let r = optimize(&m, &OptOptions::default()).unwrap();
    let best = r.best_candidate().unwrap();
    let w = best.decisions["w"];
    assert!(best.feasible && (w - 0.635).abs() < 0.03, "w {w}");
    assert!(
        best.requirements[0] >= -5.0 && best.requirements[0] < -4.7,
        "the floor binds: {}",
        best.requirements[0]
    );
}

#[test]
fn mean_and_cvar_objectives_give_an_efficient_frontier() {
    // CVaR peaks at w ≈ 0.086; below that a mix has both a lower mean and a lower CVaR.
    let m = mix(
        "mean: 10, sd: 10",
        "mean: 5, sd: 2",
        "risk: {}",
        "  objectives:\n    - { maximize: { output: ret, stat: mean } }\n    - { maximize: { output: ret, stat: cvar } }\n  trials_per_candidate: 4000\n  max_candidates: 300\n",
    );
    let r = optimize(&m, &OptOptions::default()).unwrap();
    assert_eq!(r.method, Method::Nsga2);
    assert!(r.pareto.len() >= 5, "{}", r.pareto.len());
    let ws: Vec<f64> = r
        .pareto
        .iter()
        .map(|&i| r.candidates[i].decisions["w"])
        .collect();
    assert!(
        ws.iter().all(|&w| w > 0.04),
        "dominated mixes excluded: {ws:?}"
    );
    assert!(
        ws.iter().any(|&w| w > 0.8),
        "reaches the high-return end: {ws:?}"
    );
}

#[test]
fn infinite_trials_count_in_the_optimizer_as_in_the_run() {
    let m = eightball_model::io::from_yaml_str(
        "schema: 8ball/v0\nname: inf\nassumptions:\n  u: { dist: { type: uniform, min: 0, max: 1 } }\nformulas:\n  x: IF(u < 0.05, LN(0), u)\noutputs:\n  x: { risk: { confidence: 0.9 } }\n",
    )
    .unwrap();
    let r = eightball_sim::run(
        &m,
        &eightball_sim::RunOptions {
            trials: Some(1_000),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        r.warnings.iter().any(|w| w.contains("infinite")),
        "{:?}",
        r.warnings
    );
    let o = r.output("x").unwrap();
    let reported = o.risk.as_ref().unwrap().cvar;
    let s = eightball_model::StatRef {
        output: "x".into(),
        stat: eightball_model::StatKind::Cvar,
        p: None,
        threshold: None,
    };
    let optimized = eightball_opt::eval::stat(o, &s, m.outputs.get("x"));
    assert!(
        reported == f64::NEG_INFINITY && optimized == reported,
        "{reported} vs {optimized}"
    );
}
