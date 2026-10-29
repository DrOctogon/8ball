use eightball_forecast::methods::{Method, Params, Spec, paths, run};
use eightball_forecast::{ErrorMeasure, Options, Validation, forecast};

fn spec(method: Method, params: Params) -> Spec {
    Spec {
        method,
        params,
        period: 1,
    }
}

#[test]
fn moving_averages_are_exact_on_simple_series() {
    let y: Vec<f64> = (1..=10).map(f64::from).collect();
    let (fitted, fc) = run(
        &spec(
            Method::SingleMovingAverage,
            Params {
                window: Some(3),
                ..Params::default()
            },
        ),
        &y,
        2,
    );
    assert!(fitted[2].is_nan() && fitted[3] == 2.0);
    assert_eq!(fc, vec![9.0, 9.0]);
    // Double moving average reproduces a straight line exactly once warmed up.
    let line: Vec<f64> = (0..20).map(|t| 5.0 + 2.0 * f64::from(t)).collect();
    let (fitted, fc) = run(
        &spec(
            Method::DoubleMovingAverage,
            Params {
                window: Some(3),
                ..Params::default()
            },
        ),
        &line,
        3,
    );
    for t in 5..20 {
        assert!((fitted[t] - line[t]).abs() < 1e-9, "t={t}");
    }
    assert!((fc[2] - (5.0 + 2.0 * 22.0)).abs() < 1e-9);
}

#[test]
fn browns_double_smoothing_tracks_a_trend() {
    let line: Vec<f64> = (0..200).map(|t| 5.0 + 2.0 * f64::from(t)).collect();
    let (_, fc) = run(
        &spec(
            Method::DoubleExponentialSmoothing,
            Params {
                alpha: Some(0.5),
                ..Params::default()
            },
        ),
        &line,
        3,
    );
    assert!(
        (fc[0] - 405.0).abs() < 1e-6 && (fc[2] - 409.0).abs() < 1e-6,
        "{fc:?}"
    );
}

fn seasonal_series(n: usize) -> Vec<Option<f64>> {
    (0..n)
        .map(|t| {
            let t = t as f64;
            let noise = ((t * 12.9898).sin() * 43758.5453).fract() * 4.0 - 2.0;
            Some(200.0 + 2.0 * t + 25.0 * (std::f64::consts::TAU * t / 12.0).sin() + noise)
        })
        .collect()
}

#[test]
fn auto_forecast_finds_the_season_and_a_seasonal_method() {
    let f = forecast(
        &seasonal_series(84),
        &Options {
            horizon: 12,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(f.period, Some(12));
    assert!(f.best.method.is_seasonal(), "best was {:?}", f.best.method);
    assert!(f.best.fit.rmse < 4.0, "rmse {}", f.best.fit.rmse);
    assert!(f.ranking.windows(2).all(|w| w[0].score <= w[1].score));
    // Intervals bracket the forecast and widen with the horizon.
    for k in 0..12 {
        assert!(f.lower[k] < f.forecast[k] && f.forecast[k] < f.upper[k]);
    }
    assert!(f.upper[11] - f.lower[11] > f.upper[0] - f.lower[0]);
    // The forecast continues the pattern: next January-like peak above the trend line.
    let t = 84.0 + 3.0; // sin peak at t ≡ 3 (mod 12)
    assert!(
        (f.forecast[3] - (200.0 + 2.0 * t + 25.0)).abs() < 8.0,
        "{}",
        f.forecast[3]
    );
}

#[test]
fn validation_modes_and_measures() {
    let y = seasonal_series(84);
    for v in [
        Validation::Holdout(12),
        Validation::SimpleLead(3),
        Validation::WeightedLead(3),
        Validation::RollingOrigin(12),
    ] {
        let f = forecast(
            &y,
            &Options {
                validation: v,
                measure: ErrorMeasure::Mape,
                horizon: 6,
                paths: 200,
                ..Options::default()
            },
        )
        .unwrap();
        assert!(f.best.score.is_finite() && f.best.validation.n > 0, "{v:?}");
    }
}

#[test]
fn gaps_are_filled_and_short_series_rejected() {
    let mut y = seasonal_series(48);
    y[10] = None;
    y[30] = None;
    let f = forecast(
        &y,
        &Options {
            horizon: 3,
            paths: 100,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(f.filled, vec![10, 30]);
    assert!(forecast(&[Some(1.0), Some(2.0)], &Options::default()).is_err());
    // Non-positive data excludes multiplicative methods.
    let neg: Vec<Option<f64>> = (0..60)
        .map(|t| Some((f64::from(t) * 0.5).sin() * 10.0))
        .collect();
    let f = forecast(
        &neg,
        &Options {
            horizon: 3,
            paths: 100,
            period: Some(12),
            ..Options::default()
        },
    )
    .unwrap();
    assert!(f.ranking.iter().all(|r| !r.method.is_multiplicative()));
}

#[test]
fn paths_are_deterministic() {
    let y: Vec<f64> = seasonal_series(60)
        .into_iter()
        .map(Option::unwrap)
        .collect();
    let s = eightball_forecast::methods::fit(Method::HoltWintersAdditive, &y, 12);
    assert_eq!(paths(&s, &y, 6, 50, 9), paths(&s, &y, 6, 50, 9));
    assert_ne!(paths(&s, &y, 6, 50, 9), paths(&s, &y, 6, 50, 10));
}

#[test]
fn mase_and_crps() {
    use eightball_forecast::methods::metrics;
    // CRPS of N(0, σ²) at its mean is σ (√2 − 1)/√π; for errors ±σ it is
    // σ[(2Φ(1) − 1) + 2φ(1) − 1/√π] ≈ 0.60244σ.
    let m = metrics(&[1.0, -1.0], &[0.0, 0.0], &[0.0, 0.0]);
    assert!((m.crps - 0.602_44).abs() < 1e-5, "{}", m.crps);
    // MASE: a seasonal series ranked by MASE scales MAD by the seasonal-naive MAD.
    let y: Vec<Option<f64>> = (0..60)
        .map(|t| Some(100.0 + t as f64 + 10.0 * ((t % 12) as f64 - 5.5)))
        .collect();
    let f = eightball_forecast::forecast(
        &y,
        &eightball_forecast::Options {
            period_hint: Some(12),
            measure: eightball_forecast::ErrorMeasure::Mase,
            ..Default::default()
        },
    )
    .unwrap();
    let best = &f.best.validation;
    assert!(best.mase.is_finite() && best.mase < 1.0, "{best:?}");
    assert_eq!(f.best.score, best.mase);
    for w in f.ranking.windows(2) {
        assert!(w[0].score <= w[1].score);
    }
}

#[test]
fn a_method_that_cannot_be_validated_never_wins_on_any_measure() {
    // Holdout of 8 leaves 4 training points: enough for SES (3), not for DMA (6).
    let y: Vec<Option<f64>> = (0..12).map(|t| Some(10.0 + 2.0 * t as f64)).collect();
    for measure in [
        ErrorMeasure::Rmse,
        ErrorMeasure::Mad,
        ErrorMeasure::Mape,
        ErrorMeasure::Mase,
        ErrorMeasure::Crps,
        ErrorMeasure::Wape,
    ] {
        let opts = Options {
            horizon: 3,
            methods: Some(vec![
                Method::SingleExponentialSmoothing,
                Method::DoubleMovingAverage,
            ]),
            measure,
            validation: Validation::Holdout(8),
            ..Options::default()
        };
        let f = forecast(&y, &opts).unwrap();
        assert_eq!(
            f.best.method,
            Method::SingleExponentialSmoothing,
            "{measure:?}"
        );
    }
}

#[test]
fn wape_weights_errors_by_volume() {
    use eightball_forecast::methods::metrics;
    // |errors| 1 + 10 over |actuals| 10 + 100: 10%, while MAPE averages 10% and 10%.
    let m = metrics(&[10.0, 100.0], &[9.0, 110.0], &[10.0, 100.0]);
    assert!((m.wape - 10.0).abs() < 1e-12, "{}", m.wape);
    let m = metrics(&[10.0, 100.0], &[0.0, 100.0], &[10.0, 100.0]);
    assert!((m.wape - 100.0 * 10.0 / 110.0).abs() < 1e-12, "{}", m.wape);
    assert!((m.mape - 50.0).abs() < 1e-12, "{}", m.mape);
}
