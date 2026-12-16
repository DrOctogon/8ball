//! `Method::RegressionArima` through `forecast()`: regressors with lags, events, holdout and
//! rolling-window backtests, learned ensembles, panels, and the unchanged default method list.

use eightball_forecast::arima::{self, Order, RegArima};
use eightball_forecast::events::{Event, Repeat};
use eightball_forecast::panel::{PanelInput, forecast_panel};
use eightball_forecast::{Method, Options, RegressorInput, Validation, forecast};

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

/// y = 50 + 3·x₁(lag 1) − 2·x₂ + u with AR(1) errors (φ = 0.9); x₁ seasonal, x₂ a slow wave.
fn data(n: usize) -> (Vec<Option<f64>>, Vec<RegressorInput>) {
    data_with(n, 0.9)
}

fn data_with(n: usize, phi: f64) -> (Vec<Option<f64>>, Vec<RegressorInput>) {
    let e = normals(n, 7);
    let x1: Vec<f64> = (0..n)
        .map(|t| 10.0 + 5.0 * (2.0 * std::f64::consts::PI * t as f64 / 12.0).sin())
        .collect();
    let x2: Vec<f64> = (0..n)
        .map(|t| 4.0 + 2.0 * (2.0 * std::f64::consts::PI * t as f64 / 12.0).cos())
        .collect();
    let mut u = 0.0;
    let y = (0..n)
        .map(|t| {
            u = phi * u + e[t];
            let lagged = if t == 0 { x1[0] } else { x1[t - 1] };
            Some(50.0 + 3.0 * lagged - 2.0 * x2[t] + u)
        })
        .collect();
    let input = |name: &str, x: &[f64], lag| RegressorInput {
        name: name.into(),
        values: x.iter().map(|v| Some(*v)).collect(),
        lag,
    };
    (y, vec![input("x1", &x1, 1), input("x2", &x2, 0)])
}

fn options(regressors: Vec<RegressorInput>) -> Options {
    Options {
        horizon: 6,
        period_hint: Some(12),
        methods: Some(vec![Method::RegressionArima]),
        regressors,
        paths: 200,
        ..Options::default()
    }
}

#[test]
fn forecasts_from_lagged_regressors_with_coefficients_and_paths() {
    let (y, regs) = data(96);
    let f = forecast(&y, &options(regs.clone())).unwrap();
    assert_eq!(f.best.method, Method::RegressionArima);
    assert!(
        f.best.label.starts_with("Regression with ARIMA("),
        "{}",
        f.best.label
    );
    let detail = f.regression_arima.as_ref().unwrap();
    let terms: Vec<&str> = detail
        .coefficients
        .iter()
        .map(|c| c.term.as_str())
        .collect();
    assert_eq!(terms, ["x1 (lag 1)", "x2"]);
    let (b1, b2) = (detail.coefficients[0].value, detail.coefficients[1].value);
    assert!(
        (b1 - 3.0).abs() < 0.3 && (b2 + 2.0).abs() < 0.5,
        "{b1} {b2}"
    );
    for c in &detail.coefficients {
        assert!(c.std_error > 0.0 && c.p < 0.01, "{c:?}");
    }
    assert!(f.regression.is_none());
    assert_eq!(detail.inputs.len(), 2);

    // The forecast is xβ plus the ARIMA forecast of the errors: the lag-1 regressor's first
    // future row is its last observed value, then its own forecast.
    let n = f.history.len();
    let col = |r: &RegressorInput, fc: &[f64]| -> Vec<f64> {
        let v: Vec<f64> = r
            .values
            .iter()
            .map(|v| v.unwrap())
            .chain(fc.iter().copied())
            .collect();
        (0..n + 6).map(|t| v[t - r.lag.min(t)]).collect()
    };
    let cols: Vec<Vec<f64>> = regs
        .iter()
        .zip(&detail.inputs)
        .map(|(r, i)| col(r, &i.forecast))
        .collect();
    let model = RegArima {
        arima: detail.arima.clone(),
        beta: vec![b1, b2],
        beta_se: vec![],
    };
    let hist: Vec<Vec<f64>> = cols.iter().map(|c| c[1..n].to_vec()).collect();
    let fut: Vec<Vec<f64>> = cols.iter().map(|c| c[n..].to_vec()).collect();
    let want = arima::forecast_xreg(&model, &f.history[1..], &hist, &fut, 6).unwrap();
    for (a, b) in f.forecast.iter().zip(&want.forecast) {
        assert!((a - b).abs() < 1e-9 * b.abs(), "{a} vs {b}");
    }
    assert_eq!(f.paths.len(), 200);
    for k in 0..6 {
        assert!(f.lower[k] < f.forecast[k] && f.forecast[k] < f.upper[k]);
    }

    // A fixed order is honoured.
    let fixed = Options {
        arima: Some(Order {
            p: 1,
            constant: true,
            ..Order::default()
        }),
        ..options(regs.clone())
    };
    let f = forecast(&y, &fixed).unwrap();
    assert_eq!(
        f.best.label,
        "Regression with ARIMA(1,0,0) errors, with mean"
    );
    assert_eq!(
        f.regression_arima.unwrap().arima.order.label(),
        "ARIMA(1,0,0) with mean"
    );

    // Like regression, it needs regressors, and their rows must match the series.
    assert!(forecast(&y, &options(vec![])).is_err());
    let mut short = regs;
    short[1].values.pop();
    assert!(forecast(&y, &options(short)).is_err());
}

#[test]
fn events_are_cleaned_and_reapplied_as_for_every_method() {
    let (mut y, regs) = data(96);
    let ev = Event {
        name: "promotion".into(),
        start: 5,
        duration: 1,
        repeat: Repeat::Every { interval: 12 },
    };
    for t in (5..96).step_by(12) {
        y[t] = y[t].map(|v| v + 30.0);
    }
    let opts = Options {
        events: vec![ev],
        ..options(regs)
    };
    let f = forecast(&y, &opts).unwrap();
    assert_eq!(f.best.method, Method::RegressionArima);
    let effect = f.events[0].effect[0];
    assert!((effect - 30.0).abs() < 5.0, "{effect}");
    // Period 101 = 5 + 8·12 is the 6th forecast period.
    assert_eq!(f.events[0].future_periods, [5]);
    assert!(f.forecast[5] > f.forecast[4] + 20.0, "{:?}", f.forecast);
    assert!(f.regression_arima.is_some());
}

/// Persistent errors (φ = 0.97): plain regression forecasts them as zero, so it loses at every
/// holdout origin of a small backtest.
#[test]
fn beats_plain_regression_on_autocorrelated_errors_in_holdout() {
    let (y, regs) = data_with(96, 0.97);
    for cut in [84, 90, 96] {
        let truncated = regs
            .iter()
            .map(|r| RegressorInput {
                values: r.values[..cut].to_vec(),
                ..r.clone()
            })
            .collect();
        let opts = Options {
            methods: Some(vec![Method::Regression, Method::RegressionArima]),
            validation: Validation::Holdout(6),
            ..options(truncated)
        };
        let f = forecast(&y[..cut], &opts).unwrap();
        let score = |m| f.ranking.iter().find(|r| r.method == m).unwrap().score;
        let (reg, reg_arima) = (score(Method::Regression), score(Method::RegressionArima));
        assert!(
            reg_arima < 0.5 * reg,
            "origin {cut}: regression {reg}, with ARIMA errors {reg_arima}"
        );
        assert_eq!(f.best.method, Method::RegressionArima);
        assert!(f.regression.is_some() && f.regression_arima.is_some());
        assert!(f.aggregate_coverage.is_some());
    }
}

#[test]
fn joins_rolling_window_backtests_and_learned_ensembles() {
    let (y, regs) = data(72);
    let opts = Options {
        methods: Some(vec![
            Method::SingleExponentialSmoothing,
            Method::RegressionArima,
            Method::LearnedEnsemble,
        ]),
        validation: Validation::RollingWindows {
            backtest_length: 18,
            stride: 3,
        },
        arima_search: arima::Search::Fast,
        ..options(regs.clone())
    };
    let f = forecast(&y, &opts).unwrap();
    let bt = f.backtest.as_ref().unwrap();
    assert_eq!(bt.folds.len(), 6);
    let r = bt
        .methods
        .iter()
        .find(|m| m.method == Method::RegressionArima)
        .unwrap();
    assert!(r.valid && r.score.is_finite());
    // Each fold forecasts its regressors from the training prefix only.
    for fold in &bt.folds {
        let fc = &fold
            .methods
            .iter()
            .find(|m| m.method == Method::RegressionArima)
            .unwrap()
            .forecast;
        assert!(fc.iter().all(|v| v.is_finite()));
    }
    assert!(f.calibration.is_some());
    // No leakage: changing every target and regressor row from the first origin on leaves the
    // first fold's forecast bit-identical.
    let origin = bt.folds[0].origin;
    let fold0 = |f: &eightball_forecast::Forecast| {
        f.backtest.as_ref().unwrap().folds[0]
            .methods
            .iter()
            .find(|m| m.method == Method::RegressionArima)
            .unwrap()
            .forecast
            .clone()
    };
    let bump = |v: &[Option<f64>]| -> Vec<Option<f64>> {
        v.iter()
            .enumerate()
            .map(|(t, x)| x.map(|x| if t >= origin { x * 1.5 + 7.0 } else { x }))
            .collect()
    };
    let changed = Options {
        regressors: opts
            .regressors
            .iter()
            .map(|r| RegressorInput {
                values: bump(&r.values),
                ..r.clone()
            })
            .collect(),
        ..opts.clone()
    };
    let g = forecast(&bump(&y), &changed).unwrap();
    assert_eq!(fold0(&f), fold0(&g));
    assert_ne!(f.forecast, g.forecast);
    let ens = f.ensemble.as_ref().unwrap();
    assert!(ens.members.contains(&Method::RegressionArima), "{ens:?}");
    assert_eq!(f.forecast.len(), 6);

    // Events and plain regression stay unsupported in rolling windows.
    let mut with_regression = opts.clone();
    with_regression.methods = Some(vec![Method::Regression, Method::RegressionArima]);
    assert!(forecast(&y, &with_regression).is_err());
    let without_method = Options {
        methods: Some(vec![Method::SingleExponentialSmoothing]),
        ..opts.clone()
    };
    assert!(forecast(&y, &without_method).is_err());
}

#[test]
fn panels_reject_it_because_they_take_no_regressors() {
    let (y, _) = data(48);
    let inputs = [PanelInput {
        id: "a",
        values: &y,
        period_hint: None,
    }];
    let err = forecast_panel(&inputs, &options(vec![])).unwrap_err();
    assert!(err.contains("panel"), "{err}");
}

#[test]
fn default_method_list_is_unchanged() {
    let (y, regs) = data(96);
    let opts = Options {
        regressors: regs,
        period_hint: Some(12),
        ..Options::default()
    };
    let f = forecast(&y, &opts).unwrap();
    let mut want: Vec<Method> = Method::NON_SEASONAL.to_vec();
    want.extend(Method::SEASONAL);
    want.extend([Method::Arima, Method::Regression]);
    let mut got: Vec<Method> = f.ranking.iter().map(|r| r.method).collect();
    let key = |m: &Method| format!("{m:?}");
    got.sort_by_key(key);
    want.sort_by_key(key);
    assert_eq!(got, want);
    assert!(f.regression_arima.is_none());
    let json = serde_json::to_value(&f).unwrap();
    assert!(json.get("regression_arima").is_none());
}

/// The Chronos ensemble's holdout score belongs to the partner its forecast uses, which is never
/// regression with ARIMA errors (it needs the regressors the ensemble does not pass).
#[test]
fn holdout_chronos_ensemble_never_pairs_with_it() {
    if !eightball_tsfm::installed(eightball_forecast::ChronosModel::default()) {
        eprintln!("skipped: chronos-bolt-tiny is not installed");
        return;
    }
    let (y, regs) = data_with(96, 0.97);
    let run = |methods: Vec<Method>| {
        let opts = Options {
            methods: Some(methods),
            validation: Validation::Holdout(6),
            ..options(regs.clone())
        };
        let f = forecast(&y, &opts).unwrap();
        f.ranking
            .iter()
            .find(|r| r.method == Method::Ensemble)
            .map(|r| (r.label.clone(), r.score))
            .unwrap()
    };
    let with = run(vec![
        Method::ChronosBolt,
        Method::SingleExponentialSmoothing,
        Method::RegressionArima,
    ]);
    let without = run(vec![
        Method::ChronosBolt,
        Method::SingleExponentialSmoothing,
    ]);
    assert_eq!(with, without);
}

/// A promotion flag that is still all zero in the first training prefixes: those folds cannot
/// fit regression with ARIMA errors (the flag is collinear with the mean), so the method is left
/// unranked with a note instead of failing the whole backtest — unless it is the only method.
#[test]
fn a_fold_it_cannot_fit_leaves_it_unranked() {
    let (y, mut regs) = data(72);
    let promo: Vec<Option<f64>> = (0..72)
        .map(|t| Some(if t >= 58 && t % 3 == 0 { 1.0 } else { 0.0 }))
        .collect();
    let y: Vec<Option<f64>> = y
        .iter()
        .zip(&promo)
        .map(|(v, p)| v.map(|v| v + 8.0 * p.unwrap()))
        .collect();
    regs.push(RegressorInput {
        name: "promo".into(),
        values: promo,
        lag: 0,
    });
    let opts = Options {
        methods: Some(vec![
            Method::SingleExponentialSmoothing,
            Method::RegressionArima,
        ]),
        validation: Validation::RollingWindows {
            backtest_length: 18,
            stride: 3,
        },
        arima_search: arima::Search::Fast,
        ..options(regs.clone())
    };
    let f = forecast(&y, &opts).unwrap();
    let bt = f.backtest.as_ref().unwrap();
    assert!(
        !bt.folds[0]
            .methods
            .iter()
            .any(|m| m.method == Method::RegressionArima)
    );
    let ranked = f
        .ranking
        .iter()
        .find(|r| r.method == Method::RegressionArima)
        .unwrap();
    assert!(!ranked.score.is_finite());
    assert_eq!(f.best.method, Method::SingleExponentialSmoothing);
    assert!(
        f.notes
            .iter()
            .any(|n| n.contains("regression with ARIMA errors") && n.contains("54")),
        "{:?}",
        f.notes
    );
    // The full history has promotions, so the final fit reports its coefficients.
    let promo_coef = &f.regression_arima.as_ref().unwrap().coefficients[2];
    assert!((promo_coef.value - 8.0).abs() < 2.0, "{promo_coef:?}");

    let only = Options {
        methods: Some(vec![Method::RegressionArima]),
        ..opts
    };
    assert!(forecast(&y, &only).is_err());
}

/// Legacy rolling-origin validation refits the chosen order on the training part (one-step
/// predictions with the observed regressor values) and says its score is not comparable with
/// plain regression's.
#[test]
fn rolling_origin_refits_the_same_order() {
    let (y, regs) = data(96);
    let opts = Options {
        methods: Some(vec![Method::Regression, Method::RegressionArima]),
        validation: Validation::RollingOrigin(12),
        ..options(regs)
    };
    let f = forecast(&y, &opts).unwrap();
    let r = f
        .ranking
        .iter()
        .find(|r| r.method == Method::RegressionArima)
        .unwrap();
    assert_eq!(r.validation.n, 12);
    assert!(r.score.is_finite() && r.score != r.fit.rmse, "{r:?}");
    // AR(0.9) errors: one-step errors are close to the shocks (σ = 1).
    assert!(r.score < 1.6, "{}", r.score);
    assert!(
        f.notes.iter().any(|n| n.contains("not comparable")),
        "{:?}",
        f.notes
    );
}

/// Simulated paths line up with the forecast rows, lag included: every path's lag-1 regressor
/// takes the last observed value in the first forecast row, and the regressor part of the paths
/// centres on xβ of the forecast, so the paths differ from the forecast only as the ARIMA error
/// paths differ from the error forecast (their bootstrapped innovations need not average zero).
#[test]
fn paths_line_up_with_the_forecast_rows() {
    let (y, regs) = data(96);
    let n_paths = 2000;
    let f = forecast(
        &y,
        &Options {
            paths: n_paths,
            ..options(regs.clone())
        },
    )
    .unwrap();
    let r = f.best.spec.params.reg_arima.as_ref().unwrap();
    let n = r.n;
    let last_x1 = regs[0].values[n - 1].unwrap();
    assert!(r.x_paths.iter().all(|p| p[0][0] == last_x1));
    let hist: Vec<Vec<f64>> = r.x.iter().map(|c| c[r.start..n].to_vec()).collect();
    let u = arima::xreg_errors(&f.history[r.start..], &hist, &r.model.beta);
    let errors = arima::paths(&r.model.arima, &u, 6, n_paths, Options::default().seed);
    let error_forecast = arima::forecast(&r.model.arima, &u, 6).forecast;
    let mean = |p: &[Vec<f64>], k: usize| p.iter().map(|p| p[k]).sum::<f64>() / p.len() as f64;
    for k in 0..6 {
        let total = mean(&f.paths, k) - f.forecast[k];
        let error_part = mean(&errors, k) - error_forecast[k];
        assert!(
            (total - error_part).abs() < 1e-6,
            "lead {}: {total} vs {error_part}",
            k + 1
        );
    }
}
