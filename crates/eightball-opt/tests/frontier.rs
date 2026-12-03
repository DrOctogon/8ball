//! Efficient-frontier sweeps on the mean-CVaR allocation template, whose constrained optimum is
//! known analytically (risky share ≈ 0.635 where CVaR 95% = −5).

use eightball_model::io;
use eightball_opt::{OptOptions, frontier};

fn template(name: &str) -> eightball_model::Model {
    let path = format!(
        "{}/../../templates/{name}.8ball.yaml",
        env!("CARGO_MANIFEST_DIR")
    );
    io::from_yaml_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn small() -> OptOptions<'static> {
    OptOptions {
        trials: Some(2000),
        max_candidates: Some(60),
        ..Default::default()
    }
}

#[test]
fn cvar_allocation_frontier_is_feasible_non_dominated_and_contains_the_optimum() {
    let m = template("cvar-allocation");
    let f = frontier(&m, 8, &OptOptions::default()).unwrap();
    assert!(f.points.len() >= 5, "{} points", f.points.len());
    // Both objectives are maximized (mean, and CVaR from the `ge` requirement).
    for p in &f.points {
        assert!(p.feasible);
        for q in &f.points {
            let dominates = q.objectives[0] >= p.objectives[0]
                && q.objectives[1] >= p.objectives[1]
                && q.objectives != p.objectives;
            assert!(!dominates, "{q:?} dominates {p:?}");
        }
    }
    // Monotone trade-off: from the best mean to the best CVaR, the mean falls as CVaR rises.
    for w in f.points.windows(2) {
        assert!(w[0].objectives[0] > w[1].objectives[0], "{:?}", f.points);
        assert!(w[0].objectives[1] < w[1].objectives[1], "{:?}", f.points);
    }
    // The ends: all in the risky asset, and the minimum-CVaR mix (w ≈ 0.086).
    let ends = (&f.points[0], &f.points[f.points.len() - 1]);
    assert!(ends.0.decisions["risky_share"] > 0.97, "{:?}", ends.0);
    assert!(
        (ends.1.decisions["risky_share"] - 0.086).abs() < 0.05,
        "{:?}",
        ends.1
    );
    // The model's own bound (CVaR ≥ −5) is swept: the analytic optimum is on the frontier.
    let at = f.points.iter().find(|p| p.bound == Some(-5.0)).unwrap();
    let w = at.decisions["risky_share"];
    assert!((w - 0.635).abs() < 0.03, "w {w}");
    assert!(
        at.objectives[1] >= -5.0 && at.objectives[1] < -4.7,
        "{at:?}"
    );
}

#[test]
fn frontier_is_deterministic_for_a_seed() {
    let m = template("cvar-allocation");
    let a = frontier(&m, 4, &small()).unwrap();
    let b = frontier(&m, 4, &small()).unwrap();
    let key = |f: &eightball_opt::Frontier| {
        f.points
            .iter()
            .map(|p| (p.decisions.clone(), p.objectives, p.seed))
            .collect::<Vec<_>>()
    };
    assert_eq!(key(&a), key(&b));
    let c = frontier(
        &m,
        4,
        &OptOptions {
            seed: Some(99),
            ..small()
        },
    )
    .unwrap();
    assert_ne!(c.seed, a.seed);
    assert_ne!(key(&c), key(&a));
}

#[test]
fn two_objectives_sweep_the_second_and_minimize_directions_hold() {
    // Minimize CVaR of the loss (upper tail) while maximizing the mean return of the same mix.
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: mix\nsettings: { seed: 3 }\nassumptions:\n  a: { dist: { type: normal, mean: 10, sd: 10 } }\n  b: { dist: { type: normal, mean: 5, sd: 2 } }\ndecisions:\n  w: { type: continuous, min: 0, max: 1 }\nformulas:\n  ret: w * a + (1 - w) * b\n  loss: -ret\noutputs:\n  ret: {}\n  loss: { risk: { tail: upper } }\noptimize:\n  objectives:\n    - { maximize: { output: ret, stat: mean } }\n    - { minimize: { output: loss, stat: cvar } }\n",
    )
    .unwrap();
    let f = frontier(&m, 5, &small()).unwrap();
    assert!(f.points.len() >= 3, "{:?}", f.points);
    assert_eq!(f.infeasible + f.dominated + f.points.len(), 5);
    for w in f.points.windows(2) {
        assert!(w[0].objectives[0] > w[1].objectives[0]);
        assert!(w[0].objectives[1] > w[1].objectives[1], "loss CVaR falls");
    }
}

#[test]
fn frontier_needs_a_second_statistic() {
    let mut m = template("cvar-allocation");
    m.optimize.as_mut().unwrap().requirements.clear();
    let e = frontier(&m, 5, &small()).unwrap_err().to_string();
    assert!(e.contains("frontier needs two objectives"), "{e}");
}
