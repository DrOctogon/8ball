use eightball_model::{StatKind, StatRef, io};
use eightball_opt::tools::{decision_table, sweep_values, two_dimensional};
use eightball_sim::RunOptions;

fn model(text: &str) -> eightball_model::Model {
    io::from_yaml_str(text).unwrap()
}

const NEWSVENDOR: &str = "schema: 8ball/v0
name: newsvendor
settings: { trials: 20000, seed: 11 }
inputs: { price: 10, unit_cost: 6 }
assumptions:
  demand: { dist: { type: normal, mean: 100, sd: 20 } }
decisions:
  order: { type: continuous, min: 50, max: 150 }
  price_band: { type: categorical, values: [low, high] }
formulas:
  sold: MIN(order, demand)
  profit: (price + price_band - 1) * sold - unit_cost * order
outputs:
  profit: {}
";

fn mean(output: &str) -> StatRef {
    StatRef {
        output: output.into(),
        stat: StatKind::Mean,
        p: None,
        threshold: None,
    }
}

#[test]
fn one_way_table_matches_expected_newsvendor_profit() {
    let m = model(NEWSVENDOR);
    let t = decision_table(
        &m,
        &["order".into()],
        &mean("profit"),
        11,
        true,
        &RunOptions::default(),
    )
    .unwrap();
    assert_eq!(
        t.values[0],
        (0..11).map(|i| 50.0 + 10.0 * i as f64).collect::<Vec<_>>()
    );
    // E[profit | Q = 90] = 10 (μ − σ L(−0.5)) − 6·90 with L the standard normal loss: ≈ 320.4.
    let at_90 = t.cells[4][0];
    assert!((at_90 - 320.4).abs() < 4.0, "{at_90}");
    assert!([90.0, 100.0].contains(&t.best["order"]), "{:?}", t.best);
}

#[test]
fn two_way_table_includes_categorical_indices() {
    let m = model(NEWSVENDOR);
    let t = decision_table(
        &m,
        &["order".into(), "price_band".into()],
        &mean("profit"),
        3,
        true,
        &RunOptions::default(),
    )
    .unwrap();
    assert_eq!(t.values[1], [1.0, 2.0]);
    assert_eq!(t.cells.len(), 3);
    assert!(t.cells.iter().all(|row| row.len() == 2 && row[1] > row[0]));
    assert_eq!(t.best["price_band"], 2.0);
    assert!(
        decision_table(
            &m,
            &["demand".into()],
            &mean("profit"),
            3,
            true,
            &RunOptions::default()
        )
        .is_err()
    );
}

#[test]
fn table_rejects_a_percent_or_missing_p_and_a_missing_threshold() {
    let m = model(NEWSVENDOR);
    let table = |stat, p, threshold| {
        let s = StatRef {
            output: "profit".into(),
            stat,
            p,
            threshold,
        };
        decision_table(&m, &["order".into()], &s, 3, true, &RunOptions::default())
    };
    let err = table(StatKind::Percentile, Some(5.0), None).unwrap_err();
    assert!(err.contains("0.05") && err.contains("got 5"), "{err}");
    assert!(table(StatKind::Percentile, None, None).is_err());
    assert!(table(StatKind::Percentile, Some(1.0), None).is_err());
    assert!(table(StatKind::ProbBelow, None, None).is_err());
    assert!(table(StatKind::Percentile, Some(0.05), None).is_ok());
    assert!(table(StatKind::ProbAbove, None, Some(0.0)).is_ok());
}

#[test]
fn sweep_values_respect_steps_and_limits() {
    let d = eightball_model::Decision::Integer {
        min: 0,
        max: 10,
        step: Some(5),
        initial: None,
    };
    assert_eq!(sweep_values(&d, 20), [0.0, 5.0, 10.0]);
    let d = eightball_model::Decision::Integer {
        min: 0,
        max: 100,
        step: Some(1),
        initial: None,
    };
    assert_eq!(sweep_values(&d, 3), [0.0, 50.0, 100.0]);
}

#[test]
fn two_dimensional_separates_uncertainty_from_variability() {
    let m = model(
        "schema: 8ball/v0
name: 2d
settings: { trials: 2000, seed: 5 }
assumptions:
  rate: { dist: { type: normal, mean: 10, sd: 1 } }
  volume: { dist: { type: normal, mean: 5, sd: 1 } }
formulas:
  total: rate * volume
outputs:
  total: {}
",
    );
    let r = two_dimensional(&m, &["rate".into()], 400, 2000, &RunOptions::default()).unwrap();
    let t = &r.outputs[0];
    assert_eq!(t.samples.len(), 400);
    // Inner mean = 5 · rate exactly up to inner noise, so its band is 5 · (10 ± 1.645).
    assert!(
        (t.mean.p05 - 41.78).abs() < 1.5 && (t.mean.p95 - 58.22).abs() < 1.5,
        "{:?}",
        t.mean
    );
    for s in &t.samples {
        assert!((s.mean - 5.0 * s.uncertain["rate"]).abs() < 0.5);
        assert!(s.p05 < s.mean && s.mean < s.p95);
    }
    assert!(
        two_dimensional(
            &m,
            &["rate".into(), "volume".into()],
            10,
            10,
            &RunOptions::default()
        )
        .is_err()
    );
    assert!(two_dimensional(&m, &["nope".into()], 10, 10, &RunOptions::default()).is_err());
}
