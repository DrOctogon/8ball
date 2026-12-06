//! Scenarios run with common random numbers: a scenario's results are bit-identical to the model
//! edited by hand, and the base model's to the model without a `scenarios` section.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use eightball_model::{Model, Sampling, io};
use eightball_sim::{RunOptions, run, run_scenario};
use eightball_store::run_scenarios;

fn templates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates")
}

fn text(name: &str) -> String {
    std::fs::read_to_string(templates().join(name)).unwrap()
}

fn opts(sampling: Sampling) -> RunOptions<'static> {
    RunOptions {
        trials: Some(3000),
        seed: Some(11),
        sampling: Some(sampling),
        ..Default::default()
    }
}

fn shas(m: &Model, o: &RunOptions) -> BTreeMap<String, String> {
    run(m, o).unwrap().receipt.outputs_sha256
}

/// `from` replaced by `to` exactly once, as a hand edit of the file.
fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from}");
    text.replacen(from, to, 1)
}

const SAMPLINGS: [Sampling; 3] = [
    Sampling::MonteCarlo,
    Sampling::LatinHypercube,
    Sampling::Sobol,
];

#[test]
fn template_scenarios_equal_the_model_edited_by_hand() {
    let with = io::from_yaml_str(&text("saas-dcf-scenarios.8ball.yaml")).unwrap();
    let plain = text("saas-dcf.8ball.yaml");
    let mut without = with.clone();
    without.scenarios.clear();
    let bear = edit(
        &edit(
            &plain,
            "dist: { type: normal, mean: 0.30, sd: 0.08 }",
            "dist: { type: normal, mean: 0.20, sd: 0.08 }",
        ),
        "dist: { type: beta_pert, min: 0.05, mode: 0.08, max: 0.15 }",
        "dist: { type: beta_pert, min: 0.08, mode: 0.12, max: 0.20 }",
    );
    let bull = edit(
        &edit(
            &plain,
            "dist: { type: normal, mean: 0.30, sd: 0.08 }",
            "dist: { type: normal, mean: 0.40, sd: 0.10 }",
        ),
        "dist: { type: triangular, min: 0.02, mode: 0.06, max: 0.09 }",
        "dist: { type: triangular, min: 0.02, mode: 0.08, max: 0.09 }",
    );
    let rate = edit(&plain, "discount_rate: 0.10", "discount_rate: 0.12");
    for sampling in SAMPLINGS {
        let o = opts(sampling);
        let base = shas(&with, &o);
        assert_eq!(base, shas(&without, &o), "{sampling:?}: base vs no section");
        // The scenarios file differs from saas-dcf only in name, description, meta and scenarios.
        assert_eq!(
            base,
            shas(&io::from_yaml_str(&plain).unwrap(), &o),
            "{sampling:?}"
        );
        for (name, hand) in [
            ("bear", &bear),
            ("bull", &bull),
            ("higher_discount_rate", &rate),
        ] {
            let (_, r) = run_scenario(&with, name, &o).unwrap();
            assert_eq!(r.receipt.scenario.as_deref(), Some(name));
            assert_eq!(
                r.receipt.outputs_sha256,
                shas(&io::from_yaml_str(hand).unwrap(), &o),
                "{sampling:?}: {name}"
            );
            assert_ne!(r.receipt.outputs_sha256, base, "{name} changes results");
        }
    }
}

/// Correlated one-draw assumptions, a per-period draw and a process on a timeline.
const MODEL: &str = r#"schema: 8ball/v0
name: Correlated plan
settings: { trials: 2000 }
timeline: { periods: 6 }
inputs:
  price: 12
assumptions:
  demand:
    dist: { type: normal, mean: 1000, sd: 150 }
  cost:
    dist: { type: lognormal, mean: 7, sd: 1 }
    truncate: { min: 4 }
  growth:
    dist: { type: triangular, min: 0, mode: 0.02, max: 0.05 }
    per_period: true
  fx:
    process: { type: gbm, start: 1.1, drift: 0.001, volatility: 0.03 }
correlations:
  pairs:
    - [demand, cost, -0.5]
formulas:
  units: PREV(units, demand) * (1 + growth)
  profit: SUM(units * (price / fx - cost))
outputs:
  profit: {}
"#;

const SCENARIO: &str = r#"scenarios:
  squeeze:
    inputs: { price: 11 }
    assumptions:
      cost: { params: { mean: 8 } }
      growth: { dist: { type: uniform, min: -0.01, max: 0.03 } }
      fx: { params: { volatility: 0.06 } }
"#;

#[test]
fn correlated_per_period_and_process_assumptions_keep_their_random_numbers() {
    let plain = io::from_yaml_str(MODEL).unwrap();
    let with = io::from_yaml_str(&format!("{MODEL}{SCENARIO}")).unwrap();
    let hand = [
        ("price: 12", "price: 11"),
        (
            "dist: { type: lognormal, mean: 7, sd: 1 }",
            "dist: { type: lognormal, mean: 8, sd: 1 }",
        ),
        (
            "dist: { type: triangular, min: 0, mode: 0.02, max: 0.05 }",
            "dist: { type: uniform, min: -0.01, max: 0.03 }",
        ),
        ("volatility: 0.03", "volatility: 0.06"),
    ]
    .iter()
    .fold(MODEL.to_string(), |t, (a, b)| edit(&t, a, b));
    let hand = io::from_yaml_str(&hand).unwrap();
    for sampling in SAMPLINGS {
        let o = opts(sampling);
        assert_eq!(shas(&with, &o), shas(&plain, &o), "{sampling:?}");
        let (m, r) = run_scenario(&with, "squeeze", &o).unwrap();
        assert_eq!(m, hand, "the scenario's model is the hand-edited model");
        assert_eq!(r.receipt.outputs_sha256, shas(&hand, &o), "{sampling:?}");
    }
}

#[test]
fn run_scenarios_shares_one_seed_and_compares_with_the_base_first() {
    // No seed in the model or the options: the base run draws one and every scenario reuses it.
    let with = io::from_yaml_str(&format!("{MODEL}{SCENARIO}")).unwrap();
    let sc = run_scenarios(&with, &RunOptions::default()).unwrap();
    assert_eq!(
        sc.scenarios
            .iter()
            .map(|r| r.name.as_str())
            .collect::<Vec<_>>(),
        ["base", "squeeze"]
    );
    assert!(
        sc.scenarios
            .iter()
            .all(|r| r.result.receipt.seed == sc.seed)
    );
    let o = RunOptions {
        seed: Some(sc.seed),
        ..Default::default()
    };
    let (_, alone) = run_scenario(&with, "squeeze", &o).unwrap();
    assert_eq!(
        sc.scenarios[1].result.receipt.outputs_sha256,
        alone.receipt.outputs_sha256
    );
    assert_eq!(
        sc.comparison
            .runs
            .iter()
            .map(|r| r.label.as_str())
            .collect::<Vec<_>>(),
        ["base", "squeeze"]
    );
    let mean = &sc.comparison.outputs[0].stats[0];
    assert_eq!(mean.stat, "mean");
    let (b, s) = (mean.values[0].unwrap(), mean.values[1].unwrap());
    assert_eq!(mean.deltas[1], Some(s - b));
    // A lower price, higher costs and a dearer currency path cut profit far beyond Monte Carlo error.
    assert_eq!(mean.beyond_error[1], Some(true));
    assert_eq!(
        sc.scenarios[1].overrides,
        [
            "input price: 12 → 11",
            "assumption cost (lognormal): mean 7 → 8",
            "assumption growth: triangular(min 0, mode 0.02, max 0.05) → uniform(min -0.01, max 0.03)",
            "assumption fx: GBM process, per period(start 1.1, drift 0.001, volatility 0.03) → GBM process, per period(start 1.1, drift 0.001, volatility 0.06)",
        ]
    );
}
