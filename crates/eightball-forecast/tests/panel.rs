use eightball_forecast::panel::{PanelInput, forecast_panel};
use eightball_forecast::{ErrorMeasure, Options, RegressorInput, Validation};

fn series(f: impl Fn(usize) -> f64, n: usize) -> Vec<Option<f64>> {
    (0..n).map(|t| Some(f(t))).collect()
}

#[test]
fn panel_keeps_order_isolates_failures_and_pools_wape() {
    let seasonal = series(|t| 100.0 + 20.0 * ((t % 12) as f64 - 5.5), 48);
    let trend = series(|t| 10.0 + 3.0 * t as f64, 30);
    let short = series(|_| 1.0, 1);
    let big = series(|t| 1000.0 + ((t * 7919) % 13) as f64, 36);
    let inputs = [
        PanelInput {
            id: "seasonal",
            values: &seasonal,
            period_hint: Some(12),
        },
        PanelInput {
            id: "trend",
            values: &trend,
            period_hint: None,
        },
        PanelInput {
            id: "short",
            values: &short,
            period_hint: None,
        },
        PanelInput {
            id: "big",
            values: &big,
            period_hint: None,
        },
    ];
    let opts = Options {
        horizon: 6,
        measure: ErrorMeasure::Wape,
        validation: Validation::Holdout(6),
        paths: 0,
        ..Options::default()
    };
    let p = forecast_panel(&inputs, &opts).unwrap();
    let ids: Vec<&str> = p.entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["seasonal", "trend", "short", "big"]);
    assert!(p.entries[2].error.is_some() && p.entries[2].forecast.is_none());
    assert_eq!((p.summary.series, p.summary.failed), (4, 1));
    assert_eq!(p.summary.wins.iter().map(|w| w.1).sum::<usize>(), 3);
    assert!(p.entries[0].forecast.as_ref().unwrap().period == Some(12));

    // Pooled WAPE is Σ|error| / Σ|actual| over the chosen methods' validation windows.
    let (mut e, mut a) = (0.0, 0.0);
    for f in p.entries.iter().filter_map(|x| x.forecast.as_ref()) {
        let v = &f.best.validation;
        e += v.mad * v.n as f64;
        a += v.abs_actual;
    }
    assert!((p.summary.wape - 100.0 * e / a).abs() < 1e-9);
    assert!(
        p.summary.wape.is_finite() && p.summary.wape < 5.0,
        "{}",
        p.summary.wape
    );

    // Same input, same answer regardless of thread scheduling.
    let again = forecast_panel(&inputs, &opts).unwrap();
    for (x, y) in p.entries.iter().zip(&again.entries) {
        assert_eq!(
            x.forecast.as_ref().map(|f| f.forecast.clone()),
            y.forecast.as_ref().map(|f| f.forecast.clone())
        );
    }
}

#[test]
fn panel_rejects_single_series_regressors() {
    let y = series(|t| t as f64, 20);
    let opts = Options {
        regressors: vec![RegressorInput {
            name: "x".into(),
            values: y.clone(),
            lag: 0,
        }],
        ..Options::default()
    };
    let inputs = [PanelInput {
        id: "a",
        values: &y,
        period_hint: None,
    }];
    assert!(
        forecast_panel(&inputs, &opts)
            .unwrap_err()
            .contains("regressors")
    );
}
