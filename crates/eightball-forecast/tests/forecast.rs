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
