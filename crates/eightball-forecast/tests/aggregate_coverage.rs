//! Aggregate (sum/mean) interval coverage equals a direct backtest of the aggregate.

use eightball_forecast::{Method, Options, Validation, forecast};

/// A trending series with deterministic noise (xorshift).
fn series(n: usize) -> Vec<Option<f64>> {
    let mut state = 7u64;
    (0..n)
        .map(|t| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let u = (state >> 11) as f64 / (1u64 << 53) as f64;
            Some(50.0 + 0.5 * t as f64 + 8.0 * (u - 0.5))
        })
        .collect()
}

fn opts(horizon: usize, validation: Validation) -> Options {
    Options {
        horizon,
        validation,
        methods: Some(vec![Method::DoubleExponentialSmoothing]),
        period: Some(1),
        interval: 0.8,
        paths: 500,
        seed: 11,
        ..Options::default()
    }
}

/// Fit the method on `values[..origin]`, simulate 100 joint paths over `h` periods, and check
/// whether the observed sum and mean fall inside the central `level` interval of the paths'.
fn direct_window(values: &[Option<f64>], origin: usize, h: usize, level: f64) -> (bool, bool) {
    let fit = forecast(
        &values[..origin],
        &Options {
            paths: 100,
            ..opts(h, Validation::InSample)
        },
    )
    .unwrap();
    let actual: Vec<f64> = values[origin..origin + h]
        .iter()
        .map(|v| v.unwrap())
        .collect();
    let inside = |mut sims: Vec<f64>, a: f64| {
        sims.sort_by(f64::total_cmp);
        let lo = eightball_stats::percentile(&sims, (1.0 - level) / 2.0);
        let hi = eightball_stats::percentile(&sims, 1.0 - (1.0 - level) / 2.0);
        lo <= a && a <= hi
    };
    let sum = |p: &[f64]| p.iter().sum::<f64>();
    (
        inside(fit.paths.iter().map(|p| sum(p)).collect(), sum(&actual)),
        inside(
            fit.paths.iter().map(|p| sum(p) / h as f64).collect(),
            sum(&actual) / h as f64,
        ),
    )
}

#[test]
fn rolling_window_aggregate_coverage_equals_a_direct_backtest() {
    let values = series(60);
    let f = forecast(
        &values,
        &opts(
            4,
            Validation::RollingWindows {
                backtest_length: 12,
                stride: 2,
            },
        ),
    )
    .unwrap();
    // Six windows: too few for conformal intervals, so model paths are scored.
    assert_eq!(f.calibration.as_ref().unwrap().interval_method, "model");
    let a = f.aggregate_coverage.as_ref().unwrap();
    assert_eq!((a.level, a.interval_method, a.windows), (0.8, "model", 6));
    let (mut sum_hits, mut mean_hits) = (0, 0);
    for origin in (48..60).step_by(2) {
        let (s, m) = direct_window(&values, origin, 4.min(60 - origin), 0.8);
        sum_hits += usize::from(s);
        mean_hits += usize::from(m);
    }
    assert_eq!(a.sum, Some(sum_hits as f64 / 6.0));
    assert_eq!(a.mean, Some(mean_hits as f64 / 6.0));
}

#[test]
fn holdout_aggregate_coverage_equals_a_direct_backtest() {
    let values = series(60);
    let f = forecast(&values, &opts(8, Validation::Holdout(8))).unwrap();
    assert!(f.calibration.is_none());
    let a = f.aggregate_coverage.as_ref().unwrap();
    assert_eq!((a.interval_method, a.windows), ("model", 1));
    let (s, m) = direct_window(&values, 52, 8, 0.8);
    assert_eq!(a.sum, Some(f64::from(u8::from(s))));
    assert_eq!(a.mean, Some(f64::from(u8::from(m))));
}

#[test]
fn windows_with_missing_targets_are_not_scored() {
    let mut values = series(60);
    values[57] = None;
    let f = forecast(&values, &opts(8, Validation::Holdout(8))).unwrap();
    let a = f.aggregate_coverage.as_ref().unwrap();
    assert_eq!((a.windows, a.sum, a.mean), (0, None, None));
}

#[test]
fn conformal_aggregate_coverage_uses_the_conformal_paths() {
    let values = series(120);
    let f = forecast(
        &values,
        &opts(
            3,
            Validation::RollingWindows {
                backtest_length: 60,
                stride: 1,
            },
        ),
    )
    .unwrap();
    assert_eq!(f.calibration.as_ref().unwrap().interval_method, "conformal");
    let a = f.aggregate_coverage.as_ref().unwrap();
    assert_eq!(a.interval_method, "conformal");
    // Windows need five earlier windows with observed errors.
    assert!(a.windows > 40 && a.windows < 60, "{}", a.windows);
    let sum = a.sum.unwrap();
    assert!((sum - 0.8).abs() < 0.2, "{sum}");
}
