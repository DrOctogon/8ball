use eightball_forecast::{ErrorMeasure, Method, Options, Validation, forecast};

fn options(horizon: usize, backtest_length: usize, stride: usize) -> Options {
    Options {
        horizon,
        validation: Validation::RollingWindows {
            backtest_length,
            stride,
        },
        methods: Some(vec![Method::SingleMovingAverage]),
        paths: 0,
        ..Default::default()
    }
}

fn fixture() -> Vec<Option<f64>> {
    [vec![Some(1.0); 10], vec![Some(2.0), Some(4.0), Some(8.0)]].concat()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn rolling_windows_origins_truncation_and_hand_computed_metrics() {
    // SMA selects window 1 for this fixture: last observed value at every lead.
    // Do not use a failed zero-variance ARIMA fit's implicit naive fallback as an oracle.
    let f = forecast(&fixture(), &options(3, 3, 1)).unwrap();
    let bt = f.backtest.unwrap();
    assert_eq!(
        bt.folds
            .iter()
            .map(|f| (f.origin, f.horizon, f.observed))
            .collect::<Vec<_>>(),
        [(10, 3, 3), (11, 2, 2), (12, 1, 1)]
    );
    assert_eq!(bt.folds[0].methods[0].forecast, [1.0, 1.0, 1.0]);
    assert_eq!(bt.folds[1].methods[0].forecast, [2.0, 2.0]);
    assert_eq!(bt.folds[2].methods[0].forecast, [4.0]);
    let method = &bt.methods[0];
    // Lead errors: [1,2,4], [3,6], [7]. Pooled absolute error=23, actual=34.
    for (lead, n, rmse, mad, wape) in [
        (0, 3, 7.0_f64.sqrt(), 7.0 / 3.0, 50.0),
        (1, 2, 22.5_f64.sqrt(), 4.5, 75.0),
        (2, 1, 7.0, 7.0, 87.5),
    ] {
        let m = &method.per_horizon[lead].metrics;
        assert_eq!(m.n, n);
        close(m.rmse, rmse);
        close(m.mad, mad);
        close(m.wape, wape);
    }
    assert_eq!(method.aggregate.n, 6);
    close(method.aggregate.rmse, (115.0_f64 / 6.0).sqrt());
    close(method.aggregate.mad, 23.0 / 6.0);
    close(method.aggregate.wape, 100.0 * 23.0 / 34.0);
    close(f.best.validation.wape, method.aggregate.wape);
    close(f.best.score, method.score);
    assert!(!method.aggregate.mase.is_finite()); // First training prefix is constant.

    let stride = forecast(&fixture(), &options(2, 3, 2))
        .unwrap()
        .backtest
        .unwrap();
    assert_eq!(
        stride.folds.iter().map(|f| f.origin).collect::<Vec<_>>(),
        [10, 12]
    );
}

#[test]
fn rolling_windows_refit_only_raw_prefix_without_future_leakage() {
    let mut y: Vec<Option<f64>> = (0..35).map(|i| Some(20.0 + (i % 4) as f64)).collect();
    y[20] = None; // Interpolation at the first origin must not see the next observed value.
    let opts = Options {
        methods: Some(vec![
            Method::SingleMovingAverage,
            Method::SingleExponentialSmoothing,
            Method::Arima,
        ]),
        arima: None, // Automatic order selection must also be training-only.
        screen_outliers: Some((eightball_forecast::OutlierRule::MedianMad, 2.0)),
        ..options(4, 14, 3)
    };
    let before = forecast(&y, &opts).unwrap().backtest.unwrap();
    for value in &mut y[21..] {
        *value = Some(10000.0);
    }
    let after = forecast(&y, &opts).unwrap().backtest.unwrap();
    assert_eq!(
        serde_json::to_value(&before.folds[0]).unwrap(),
        serde_json::to_value(&after.folds[0]).unwrap()
    );

    // Every later fold equals a fresh forecast on that raw prefix (parameters are refitted).
    for fold in &after.folds {
        let local = Options {
            validation: Validation::InSample,
            horizon: fold.horizon,
            ..opts.clone()
        };
        for prediction in &fold.methods {
            let only = Options {
                methods: Some(vec![prediction.method]),
                ..local.clone()
            };
            let fresh = forecast(&y[..fold.origin], &only).unwrap();
            assert_eq!(prediction.forecast, fresh.forecast);
        }
    }
}

#[test]
fn rolling_windows_score_only_observed_targets_and_expose_empty_leads() {
    let mut y = fixture();
    y[11] = None;
    y[12] = Some(f64::NAN);
    let f = forecast(&y, &options(5, 3, 1)).unwrap();
    let bt = f.backtest.unwrap();
    assert_eq!(
        bt.folds.iter().map(|f| f.observed).collect::<Vec<_>>(),
        [1, 0, 0]
    );
    let m = &bt.methods[0];
    assert_eq!(m.aggregate.n, 1);
    close(m.aggregate.wape, 50.0);
    assert_eq!(m.per_horizon[1].metrics.n, 0);
    assert!(!m.per_horizon[1].metrics.rmse.is_finite());
    assert_eq!(
        serde_json::to_value(m).unwrap()["per_horizon"][1]["metrics"]["wape"],
        serde_json::Value::Null
    );
}

#[test]
fn rolling_windows_reject_invalid_or_unscorable_validation() {
    for opts in [
        options(0, 3, 1),
        options(2, 0, 1),
        options(2, 3, 0),
        options(2, 10, 1),
    ] {
        assert!(forecast(&fixture(), &opts).is_err());
    }
    let mut missing = fixture();
    missing[10..].fill(None);
    assert!(
        forecast(&missing, &options(3, 3, 1))
            .unwrap_err()
            .to_string()
            .contains("no finite rolling score")
    );
    let zeros = vec![Some(0.0); 13];
    let mut opts = options(3, 3, 1);
    opts.measure = ErrorMeasure::Wape;
    assert!(
        forecast(&zeros, &opts)
            .unwrap_err()
            .to_string()
            .contains("denominator")
    );
    opts.measure = ErrorMeasure::Rmse;
    let f = forecast(&zeros, &opts).unwrap();
    close(f.best.score, 0.0); // Real zero error is valid for RMSE, but WAPE is undefined.
    assert!(!f.best.validation.wape.is_finite());
    opts.measure = ErrorMeasure::Mase;
    assert!(
        forecast(&zeros, &opts)
            .unwrap_err()
            .to_string()
            .contains("training scales")
    );

    let mut opts = options(2, 3, 1);
    opts.methods = Some(vec![Method::ChronosBolt]);
    assert!(
        forecast(&fixture(), &opts)
            .unwrap_err()
            .to_string()
            .contains("do not support")
    );
    opts.methods = Some(vec![Method::Regression]);
    assert!(forecast(&fixture(), &opts).is_err());
    opts.methods = Some(vec![Method::Ensemble]);
    assert!(forecast(&fixture(), &opts).is_err());
    opts.methods = None;
    opts.regressors.push(eightball_forecast::RegressorInput {
        name: "x".into(),
        values: fixture(),
        lag: 0,
    });
    assert!(
        forecast(&fixture(), &opts)
            .unwrap_err()
            .to_string()
            .contains("regressors or events")
    );
}

#[test]
fn rolling_windows_panel_pools_errors_and_isolates_short_series() {
    use eightball_forecast::panel::{PanelInput, forecast_panel};
    let a = fixture();
    let b: Vec<_> = a.iter().map(|v| v.map(|x| x * 10.0)).collect();
    let short = [Some(1.0); 5];
    let p = forecast_panel(
        &[
            PanelInput {
                id: "a",
                values: &a,
                period_hint: None,
            },
            PanelInput {
                id: "b",
                values: &b,
                period_hint: None,
            },
            PanelInput {
                id: "short",
                values: &short,
                period_hint: None,
            },
        ],
        &options(3, 3, 1),
    )
    .unwrap();
    assert_eq!(p.summary.failed, 1);
    assert_eq!(p.entries[0].id, "a");
    assert!(p.entries[2].error.is_some());
    close(p.summary.wape, 100.0 * (23.0 + 230.0) / (34.0 + 340.0));
    assert_eq!(
        p.entries[1]
            .forecast
            .as_ref()
            .unwrap()
            .backtest
            .as_ref()
            .unwrap()
            .folds
            .len(),
        3
    );
}

#[test]
fn rolling_windows_mase_scales_and_unavailable_methods() {
    let y: Vec<_> = (1..=13).map(|v| Some(v as f64)).collect();
    let mut opts = options(3, 3, 1);
    opts.measure = ErrorMeasure::Mase;
    let f = forecast(&y, &opts).unwrap();
    close(f.best.validation.mase, 10.0 / 6.0); // Each training naive scale is exactly 1.
    close(f.best.score, 10.0 / 6.0);

    let mut y: Vec<_> = (1..=16).map(|v| Some(v as f64)).collect();
    y[12] = Some(-1.0);
    let opts = Options {
        period: Some(2),
        methods: Some(vec![
            Method::SingleExponentialSmoothing,
            Method::SeasonalMultiplicative,
        ]),
        ..options(2, 4, 1)
    };
    let f = forecast(&y, &opts).unwrap();
    let bt = f.backtest.unwrap();
    let invalid = bt
        .methods
        .iter()
        .find(|m| m.method == Method::SeasonalMultiplicative)
        .unwrap();
    assert!(!invalid.valid);
    assert_eq!(invalid.score, f64::INFINITY);
    assert_eq!(f.best.method, Method::SingleExponentialSmoothing);

    // A method that becomes fit-able only after the first origin is never eligible.
    let opts = Options {
        methods: Some(vec![Method::SingleMovingAverage, Method::Arima]),
        ..options(2, 7, 1)
    };
    let f = forecast(&y, &opts).unwrap();
    assert!(
        !f.backtest
            .unwrap()
            .methods
            .iter()
            .any(|m| m.method == Method::Arima)
    );
    assert!(
        !f.ranking
            .iter()
            .find(|r| r.method == Method::Arima)
            .unwrap()
            .score
            .is_finite()
    );
}
