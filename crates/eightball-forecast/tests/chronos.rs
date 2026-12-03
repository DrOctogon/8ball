//! `Options::chronos_model` routes `Method::ChronosBolt` to the requested foundation model.

use eightball_forecast::{ChronosModel, Method, Options, RegressorInput, forecast};

#[test]
fn chronos_model_option_selects_small() {
    if !eightball_tsfm::installed(ChronosModel::ChronosBoltSmall) {
        eprintln!("skipped: chronos-bolt-small is not installed");
        return;
    }
    let y: Vec<Option<f64>> = (0..48)
        .map(|t| Some(100.0 + 5.0 * (f64::from(t) / 2.0).sin()))
        .collect();
    let opts = Options {
        horizon: 6,
        methods: Some(vec![Method::ChronosBolt]),
        chronos_model: ChronosModel::ChronosBoltSmall,
        paths: 10,
        ..Options::default()
    };
    let f = forecast(&y, &opts).unwrap();
    assert_eq!(f.best.label, "Chronos-Bolt Small");
    assert!(
        f.notes
            .iter()
            .any(|n| n.contains("amazon/chronos-bolt-small"))
    );
    assert_eq!(f.forecast.len(), 6);
}

/// 48 observed periods plus `future` rows where only the price is known.
fn demand_with_price(future: usize) -> (Vec<Option<f64>>, RegressorInput) {
    let price: Vec<f64> = (0..48 + future)
        .map(|t| 10.0 + 2.0 * f64::from((t / 6 % 3) as u32))
        .collect();
    let mut y: Vec<Option<f64>> = price.iter().map(|p| Some(200.0 - 6.0 * p)).collect();
    y[48..].fill(None);
    let regressor = RegressorInput {
        name: "price".into(),
        values: price.into_iter().map(Some).collect(),
        lag: 0,
    };
    (y, regressor)
}

fn chronos2(horizon: usize, regressor: RegressorInput) -> Options {
    Options {
        horizon,
        methods: Some(vec![Method::ChronosBolt]),
        chronos_model: ChronosModel::Chronos2Small,
        regressors: vec![regressor],
        paths: 10,
        ..Options::default()
    }
}

#[test]
fn chronos2_refuses_covariates_without_future_values_for_the_horizon() {
    let (y, price) = demand_with_price(4);
    let err = forecast(&y, &chronos2(6, price)).unwrap_err().to_string();
    assert!(
        err.contains("regressor 'price': Chronos-2 Small needs its known future values for all 6 forecast periods") && err.contains("(found 4)"),
        "{err}"
    );
}

#[test]
fn chronos2_refuses_horizons_over_672() {
    let (y, price) = demand_with_price(700);
    let err = forecast(&y, &chronos2(700, price)).unwrap_err().to_string();
    assert!(err.contains("at most 672 periods"), "{err}");
}

#[test]
fn chronos2_forecasts_from_the_last_target_value_with_covariates() {
    if !eightball_tsfm::installed(ChronosModel::Chronos2Small) {
        eprintln!("skipped: chronos-2-small is not installed");
        return;
    }
    let (y, price) = demand_with_price(6);
    let f = forecast(&y, &chronos2(6, price)).unwrap();
    assert_eq!(f.best.label, "Chronos-2 Small");
    assert_eq!(f.history.len(), 48);
    assert_eq!(f.forecast.len(), 6);
    assert!(
        f.notes
            .iter()
            .any(|n| n.contains("autogluon/chronos-2-small") && n.contains("covariates price")),
        "{:?}",
        f.notes
    );
    // Regression ranks alongside on the same rows; it forecasts the price itself.
    let (y, price) = demand_with_price(6);
    let mut opts = chronos2(6, price);
    opts.methods = Some(vec![Method::ChronosBolt, Method::Regression]);
    let f = forecast(&y, &opts).unwrap();
    assert_eq!(f.history.len(), 48);
    assert!(f.ranking.iter().any(|r| r.method == Method::Regression));
    assert!(f.ranking.iter().any(|r| r.label == "Chronos-2 Small"));
}
