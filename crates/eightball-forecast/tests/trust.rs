//! v1.1/v2 forecast-trust features: sMAPE, conformal calibration, learned ensembles, quality gate.

use eightball_forecast::ensemble::simplex_least_squares;
use eightball_forecast::methods;
use eightball_forecast::panel::{PanelInput, forecast_panel};
use eightball_forecast::quality::{Severity, check};
use eightball_forecast::{ErrorMeasure, Method, Options, Validation, forecast};

/// Deterministic standard normals (xorshift + Box–Muller).
fn normals(n: usize, mut state: u64) -> Vec<f64> {
    let mut u = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..n)
        .map(|_| {
            let (a, b) = (u().max(1e-300), u());
            (-2.0 * a.ln()).sqrt() * (2.0 * std::f64::consts::PI * b).cos()
        })
        .collect()
}

#[test]
fn smape_matches_hand_computation_and_skips_double_zeros() {
    let m = methods::metrics(&[100.0, 0.0, 50.0], &[110.0, 0.0, 25.0], &[f64::NAN; 3]);
    let want = (200.0 * 10.0 / 210.0 + 200.0 * 25.0 / 75.0) / 2.0;
    assert!((m.smape - want).abs() < 1e-12, "{}", m.smape);
    assert_eq!(m.smape_n, 2);
}

#[test]
fn smape_is_a_ranking_measure() {
    let y: Vec<Option<f64>> = (0..30).map(|t| Some(50.0 + (t % 4) as f64)).collect();
    let f = forecast(
        &y,
        &Options {
            measure: ErrorMeasure::Smape,
            horizon: 2,
            paths: 0,
            ..Options::default()
        },
    )
    .unwrap();
    assert!((f.best.score - f.best.validation.smape).abs() < 1e-12);
}

fn level_series() -> Vec<Option<f64>> {
    normals(160, 99)
        .into_iter()
        .map(|e| Some(100.0 + 5.0 * e))
        .collect()
}

fn rolling(methods: Option<Vec<Method>>) -> Options {
    Options {
        horizon: 3,
        validation: Validation::RollingWindows {
            backtest_length: 80,
            stride: 1,
        },
        methods,
        period: Some(1),
        paths: 200,
        ..Options::default()
    }
}

#[test]
fn conformal_intervals_replace_model_intervals_with_out_of_sample_coverage() {
    let f = forecast(
        &level_series(),
        &rolling(Some(vec![Method::SingleExponentialSmoothing])),
    )
    .unwrap();
    let c = f.calibration.as_ref().unwrap();
    assert_eq!(c.interval_method, "conformal");
    assert!(c.min_windows >= 78);
    for cov in &c.coverage {
        let conf = cov.conformal.unwrap();
        let model = cov.model.unwrap();
        assert!(cov.conformal_n > 100 && cov.model_n > 100);
        // v1.1 exit criterion: held-out conformal coverage within ±5 points of nominal.
        assert!(
            (conf - cov.level).abs() < 0.05,
            "conformal {conf} at {}",
            cov.level
        );
        assert!(
            (model - cov.level).abs() < 0.12,
            "model {model} at {}",
            cov.level
        );
    }
    for k in 0..3 {
        let half = f.upper[k] - f.forecast[k];
        assert!((half - (f.forecast[k] - f.lower[k])).abs() < 1e-9);
        // Roughly 1.96 σ (σ = 5) plus SES estimation error.
        assert!(half > 7.0 && half < 15.0, "half width {half}");
    }
    assert!(f.notes.iter().any(|n| n.contains("split-conformal")));
    // Paths follow the calibrated errors: their empirical 95% band is close to the interval.
    let mut col: Vec<f64> = f.paths.iter().map(|p| p[0]).collect();
    col.sort_by(f64::total_cmp);
    let hi = eightball_stats::percentile(&col, 0.975);
    assert!((hi - f.upper[0]).abs() < 3.0, "{hi} vs {}", f.upper[0]);
}

#[test]
fn too_few_windows_keep_model_intervals_and_say_why() {
    let mut o = rolling(Some(vec![Method::SingleExponentialSmoothing]));
    o.validation = Validation::RollingWindows {
        backtest_length: 8,
        stride: 1,
    };
    let f = forecast(&level_series(), &o).unwrap();
    let c = f.calibration.unwrap();
    assert_eq!(c.interval_method, "model");
    assert!(c.note.unwrap().contains("at least 10"));
}

#[test]
fn simplex_least_squares_recovers_exact_weights() {
    let a = normals(40, 3);
    let b = normals(40, 5);
    let x: Vec<Vec<f64>> = a.iter().zip(&b).map(|(a, b)| vec![*a, *b, a - b]).collect();
    let y: Vec<f64> = a.iter().zip(&b).map(|(a, b)| 0.3 * a + 0.7 * b).collect();
    let w = simplex_least_squares(&x, &y);
    assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    assert!(w.iter().all(|v| *v >= 0.0));
    assert!(
        (w[0] - 0.3).abs() < 1e-4 && (w[1] - 0.7).abs() < 1e-4 && w[2] < 1e-4,
        "{w:?}"
    );
}

#[test]
fn learned_ensemble_is_reported_and_only_wins_when_it_beats_both_baselines() {
    let y: Vec<Option<f64>> = normals(160, 11)
        .into_iter()
        .enumerate()
        .map(|(t, e)| Some(50.0 + 0.3 * t as f64 + 4.0 * e))
        .collect();
    let f = forecast(&y, &rolling(None)).unwrap();
    let l = f.ensemble.as_ref().expect("enough folds and members");
    assert!(l.fit_folds >= 3 && l.test_folds >= 2);
    for w in &l.weights {
        assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert!(w.iter().all(|v| *v >= 0.0));
    }
    if l.kept {
        assert_eq!(f.best.method, Method::LearnedEnsemble);
        assert!(l.score < l.best_single_score && l.score < l.equal_weight_score);
        assert_eq!(f.calibration.as_ref().unwrap().interval_method, "model");
    } else {
        assert_ne!(f.best.method, Method::LearnedEnsemble);
        assert!(l.reason.starts_with("dropped"));
    }
    // Excluding it from an explicit method list disables the attempt.
    let f = forecast(
        &y,
        &rolling(Some(vec![
            Method::SingleExponentialSmoothing,
            Method::DampedTrend,
        ])),
    )
    .unwrap();
    assert!(f.ensemble.is_none());
}

#[test]
fn quality_gate_reports_reasons_and_blocks_unforecastable_panel_series() {
    let mut o = Options {
        horizon: 6,
        ..Options::default()
    };
    let issues = check(
        &[Some(1.0), None, Some(-2.0), Some(3.0), Some(4.0), None],
        &o,
    );
    let codes: Vec<&str> = issues.iter().map(|i| i.code).collect();
    assert_eq!(
        codes,
        ["missing", "missing_last", "negative", "short_history"]
    );
    assert!(issues.iter().all(|i| i.severity == Severity::Warning));
    o.paths = 0;
    let short = [Some(1.0), Some(2.0)];
    let fine: Vec<Option<f64>> = (0..24).map(|t| Some(10.0 + t as f64)).collect();
    let panel = forecast_panel(
        &[
            PanelInput {
                id: "short",
                values: &short,
                period_hint: None,
            },
            PanelInput {
                id: "fine",
                values: &fine,
                period_hint: None,
            },
        ],
        &o,
    )
    .unwrap();
    let short = &panel.entries[0];
    assert!(
        short
            .error
            .as_ref()
            .unwrap()
            .starts_with("data quality: 2 observed values")
    );
    assert_eq!(short.quality[0].code, "too_short");
    assert!(panel.entries[1].forecast.is_some());
    assert_eq!(panel.summary.failed, 1);
    assert!(panel.summary.smape.is_finite());
}
