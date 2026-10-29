use eightball_forecast::panel::{PanelInput, forecast_panel};
use eightball_forecast::{ErrorMeasure, Method, Options, Validation, forecast};

#[test]
fn seasonal_leads_have_enough_training_data_and_handle_overflow() {
    let y: Vec<_> = (0..48).map(|i| Some(20.0 + (i % 12) as f64)).collect();
    for validation in [Validation::SimpleLead(4), Validation::WeightedLead(4)] {
        let opts = Options {
            methods: Some(vec![Method::SeasonalAdditive]),
            period: Some(12),
            validation,
            paths: 0,
            ..Default::default()
        };
        let f = forecast(&y, &opts).unwrap();
        assert!(f.best.score.is_finite());
        let panel = forecast_panel(
            &[
                PanelInput {
                    id: "seasonal",
                    values: &y,
                    period_hint: None,
                },
                PanelInput {
                    id: "short",
                    values: &y[..5],
                    period_hint: None,
                },
            ],
            &opts,
        )
        .unwrap();
        assert_eq!(panel.summary.failed, 1);
        assert!(panel.entries[0].forecast.is_some());
        if matches!(validation, Validation::SimpleLead(_)) {
            assert_eq!(f.best.validation.n, 48 - (14 + 4 - 1));
        }
    }
    for validation in [
        Validation::SimpleLead(usize::MAX),
        Validation::WeightedLead(usize::MAX),
    ] {
        let opts = Options {
            methods: Some(vec![Method::SingleMovingAverage]),
            validation,
            paths: 0,
            ..Default::default()
        };
        assert!(forecast(&y, &opts).is_err());
    }
}

#[test]
fn holdout_interpolation_does_not_see_the_target() {
    let y = [Some(0.0), None, None, None, Some(100.0)];
    let opts = Options {
        horizon: 1,
        methods: Some(vec![Method::SingleMovingAverage]),
        validation: Validation::Holdout(1),
        paths: 0,
        ..Default::default()
    };
    let f = forecast(&y, &opts).unwrap();
    assert_eq!(f.best.validation.mad, 100.0);
    assert_eq!(f.best.validation.wape, 100.0);
}

#[test]
fn weighted_lead_panel_wape_pools_actual_errors_not_average_mad() {
    let y: Vec<_> = (1..=10).map(|i| Some(i as f64)).collect();
    let opts = Options {
        methods: Some(vec![Method::SingleMovingAverage]),
        validation: Validation::WeightedLead(4),
        paths: 0,
        ..Default::default()
    };
    let panel = forecast_panel(
        &[PanelInput {
            id: "trend",
            values: &y,
            period_hint: None,
        }],
        &opts,
    )
    .unwrap();
    // Lead counts 7,6,5,4; each lead k has error k. Actual totals 49,45,40,34.
    assert!((panel.summary.wape - 100.0 * 50.0 / 168.0).abs() < 1e-9);
}

#[test]
fn undefined_validation_has_no_winner_or_panel_win() {
    let y = [Some(0.0); 4];
    for (validation, measure) in [
        (Validation::Holdout(4), ErrorMeasure::Rmse),
        (Validation::InSample, ErrorMeasure::Wape),
        (Validation::Holdout(1), ErrorMeasure::Wape),
    ] {
        let opts = Options {
            methods: Some(vec![Method::SingleMovingAverage]),
            validation,
            measure,
            paths: 0,
            ..Default::default()
        };
        assert!(forecast(&y, &opts).is_err());
        let panel = forecast_panel(
            &[PanelInput {
                id: "bad",
                values: &y,
                period_hint: None,
            }],
            &opts,
        )
        .unwrap();
        assert_eq!(panel.summary.failed, 1);
        assert!(panel.summary.wins.is_empty());
    }
}

fn assert_holdout_matches_prefix(values: &[Option<f64>], opts: &Options, size: usize) {
    let split = values.len() - size;
    let mut train_opts = opts.clone();
    train_opts.validation = Validation::InSample;
    train_opts.measure = ErrorMeasure::Rmse;
    train_opts.horizon = size;
    for r in &mut train_opts.regressors {
        r.values.truncate(split);
    }
    let prefix = forecast(&values[..split], &train_opts).unwrap();
    let actual: Vec<_> = values[split..]
        .iter()
        .flatten()
        .copied()
        .filter(|a| a.is_finite())
        .collect();
    let predicted: Vec<_> = values[split..]
        .iter()
        .zip(&prefix.forecast)
        .filter_map(|(a, p)| a.filter(|a| a.is_finite()).map(|_| *p))
        .collect();
    let expected =
        eightball_forecast::methods::metrics(&actual, &predicted, &vec![f64::NAN; actual.len()]);
    let f = forecast(values, opts).unwrap();
    assert_eq!(f.best.validation.n, expected.n);
    assert!((f.best.validation.rmse - expected.rmse).abs() < 1e-9);
    assert!((f.best.validation.mad - expected.mad).abs() < 1e-9);
    assert!((f.best.validation.wape - expected.wape).abs() < 1e-9);
}

#[test]
fn holdout_events_and_regressors_never_train_on_future_observations() {
    use eightball_forecast::{
        RegressorInput,
        events::{Event, Repeat},
    };
    let mut y: Vec<_> = (0..36)
        .map(|i| Some(30.0 + i as f64 + if i % 12 == 8 { 50.0 } else { 0.0 }))
        .collect();
    let opts = Options {
        methods: Some(vec![Method::SingleMovingAverage]),
        validation: Validation::Holdout(6),
        events: vec![Event {
            name: "sale".into(),
            start: 8,
            duration: 1,
            repeat: Repeat::Every { interval: 12 },
        }],
        paths: 0,
        ..Default::default()
    };
    assert_holdout_matches_prefix(&y, &opts, 6);
    y[30..].fill(Some(10000.0));
    y[31] = None;
    assert_holdout_matches_prefix(&y, &opts, 6);

    let x: Vec<_> = (0..36)
        .map(|i| Some(10.0 + i as f64 + ((i * 7) % 5) as f64))
        .collect();
    let mut y: Vec<_> = x
        .iter()
        .enumerate()
        .map(|(i, x)| x.map(|x| 20.0 + 2.5 * x + (i % 3) as f64))
        .collect();
    let mut opts = Options {
        methods: Some(vec![Method::Regression]),
        validation: Validation::Holdout(6),
        regressors: vec![RegressorInput {
            name: "x".into(),
            values: x,
            lag: 1,
        }],
        paths: 0,
        ..Default::default()
    };
    assert_holdout_matches_prefix(&y, &opts, 6);
    y[30..].fill(Some(5000.0));
    opts.regressors[0].values[30..].fill(Some(-10000.0));
    assert_holdout_matches_prefix(&y, &opts, 6);
}

#[test]
fn holdout_training_selection_and_scales_ignore_future_and_invalid_methods() {
    let mut y: Vec<_> = (1..=16).map(|i| Some(i as f64)).collect();
    let opts = Options {
        methods: Some(vec![Method::SingleMovingAverage, Method::Arima]),
        validation: Validation::Holdout(8),
        measure: ErrorMeasure::Mase,
        paths: 0,
        ..Default::default()
    };
    let f = forecast(&y, &opts).unwrap();
    assert_eq!(f.best.method, Method::SingleMovingAverage);
    assert!(
        !f.ranking
            .iter()
            .find(|r| r.method == Method::Arima)
            .unwrap()
            .score
            .is_finite()
    );
    assert!((f.best.validation.mase - 4.5).abs() < 1e-9); // Prefix naive scale=1, not full-history scale.
    y[8..].fill(Some(10000.0));
    let f = forecast(&y, &opts).unwrap();
    assert!((f.best.validation.mase - 9992.0).abs() < 1e-9);

    // Outlier screening and automatic seasonal/ARIMA selection are also local to the prefix.
    let y: Vec<_> = (0..36)
        .map(|i| {
            Some(
                100.0
                    + 20.0 * (i % 4) as f64
                    + ((i * 7919) % 13) as f64
                    + if i >= 30 { 1.0 } else { 0.0 },
            )
        })
        .collect();
    for method in [
        Method::SingleMovingAverage,
        Method::SeasonalAdditive,
        Method::Arima,
    ] {
        let opts = Options {
            methods: Some(vec![method]),
            validation: Validation::Holdout(6),
            screen_outliers: Some((eightball_forecast::OutlierRule::MedianMad, 2.0)),
            paths: 0,
            ..Default::default()
        };
        assert_holdout_matches_prefix(&y, &opts, 6);
    }
}
