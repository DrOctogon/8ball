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

/// Deterministic ARMA(1,1) series with different coefficients (xorshift + Box–Muller noise).
fn arma(phi: f64, theta: f64, n: usize, mut state: u64) -> Vec<Option<f64>> {
    let mut u = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let (mut y, mut e_prev) = (0.0, 0.0);
    (0..n)
        .map(|_| {
            let (a, b) = (u().max(1e-300), u());
            let e = (-2.0 * a.ln()).sqrt() * (2.0 * std::f64::consts::PI * b).cos();
            y = phi * y + e + theta * e_prev;
            e_prev = e;
            Some(50.0 + y)
        })
        .collect()
}

/// `arima_search: fast` reports, on a sample, how often the exact search picks another order.
/// The sample re-runs ARIMA alone in-sample; this checks that gives the same orders as the
/// exact all-methods holdout panel.
#[test]
fn fast_arima_search_reports_the_share_of_orders_that_differ_from_exact() {
    use eightball_forecast::Method;
    use eightball_forecast::arima::Search;
    let data: Vec<Vec<Option<f64>>> = (0..12)
        .map(|s| {
            let phi = -0.6 + 0.11 * s as f64;
            arma(phi, 0.4 - 0.07 * s as f64, 60, 1000 + s as u64)
        })
        .collect();
    let ids: Vec<String> = (0..12).map(|s| format!("s{s}")).collect();
    let inputs: Vec<PanelInput> = data
        .iter()
        .zip(&ids)
        .map(|(v, id)| PanelInput {
            id,
            values: v,
            period_hint: None,
        })
        .collect();
    let opts = Options {
        horizon: 6,
        validation: Validation::Holdout(6),
        paths: 0,
        ..Options::default()
    };
    let exact = forecast_panel(&inputs, &opts).unwrap();
    assert!(exact.summary.arima_search_check.is_none());
    let fast = forecast_panel(
        &inputs,
        &Options {
            arima_search: Search::Fast,
            ..opts.clone()
        },
    )
    .unwrap();
    let order = |e: &eightball_forecast::panel::PanelEntry| {
        let f = e.forecast.as_ref().unwrap();
        let r = f
            .ranking
            .iter()
            .find(|r| r.method == Method::Arima)
            .unwrap();
        r.spec.params.arima.as_ref().unwrap().order
    };
    let differing = exact
        .entries
        .iter()
        .zip(&fast.entries)
        .filter(|(a, b)| order(a) != order(b))
        .count();
    let check = fast.summary.arima_search_check.unwrap();
    assert_eq!((check.sampled, check.differing), (12, differing));
    assert!(differing > 0, "the fixture should exercise a disagreement");
    assert!((check.share - differing as f64 / 12.0).abs() < 1e-12);
    // Fixed orders have no search to check.
    let fixed = forecast_panel(
        &inputs[..2],
        &Options {
            arima_search: Search::Fast,
            arima: Some(eightball_forecast::arima::Order {
                p: 1,
                q: 1,
                ..Default::default()
            }),
            ..opts
        },
    )
    .unwrap();
    assert!(fixed.summary.arima_search_check.is_none());
    println!("fast vs exact: {differing} of 12 orders differ");
}
