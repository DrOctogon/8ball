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
