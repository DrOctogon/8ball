//! Regression with ARIMA errors vs statsmodels SARIMAX with exog (oracles/fixtures/arima_xreg.json).

use eightball_forecast::arima::{self, Arima, MissingFuture, Order, RegArima};
use serde_json::Value;

fn fixture() -> Value {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracles/fixtures/arima_xreg.json"
    );
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

struct Case {
    label: String,
    model: RegArima,
    y: Vec<f64>,
    x: Vec<Vec<f64>>,
    x_future: Vec<Vec<f64>>,
    c: Value,
}

fn cases() -> Vec<Case> {
    let f = fixture();
    let h = f["horizon"].as_u64().unwrap() as usize;
    f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let o = floats(&c["order"]);
            let s = floats(&c["seasonal"]);
            let order = Order {
                p: o[0] as usize,
                d: o[1] as usize,
                q: o[2] as usize,
                sp: s[0] as usize,
                sd: s[1] as usize,
                sq: s[2] as usize,
                m: s[3] as usize,
                constant: c["constant"].as_bool().unwrap(),
            };
            let y = floats(&f["series"][c["series"].as_str().unwrap()]);
            let n = y.len();
            let regs: Vec<Vec<f64>> = c["regressors"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| floats(&f["regressors"][r.as_str().unwrap()]))
                .collect();
            let model = RegArima {
                arima: Arima {
                    order,
                    ar: floats(&c["ar"]),
                    ma: floats(&c["ma"]),
                    sar: floats(&c["sar"]),
                    sma: floats(&c["sma"]),
                    mean: c["mean"].as_f64().unwrap(),
                    sigma2: c["sigma2"].as_f64().unwrap(),
                    loglik: 0.0,
                    aicc: 0.0,
                },
                beta: floats(&c["beta"]),
                beta_se: floats(&c["beta_se"]),
            };
            Case {
                label: format!("{} {}", c["series"], order.label()),
                model,
                y,
                x: regs.iter().map(|r| r[..n].to_vec()).collect(),
                x_future: regs.iter().map(|r| r[n..n + h].to_vec()).collect(),
                c: c.clone(),
            }
        })
        .collect()
}

fn close(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * b.abs().max(1.0)
}

#[test]
fn likelihood_and_forecasts_at_statsmodels_parameters_match() {
    let cs = cases();
    assert!(cs.len() >= 5);
    for k in cs {
        let u = arima::xreg_errors(&k.y, &k.x, &k.model.beta);
        let ll = arima::loglik(&k.model.arima, &u);
        let want = k.c["loglik"].as_f64().unwrap();
        assert!(close(ll, want, 1e-6), "{}: loglik {ll} vs {want}", k.label);
        let h = k.x_future[0].len();
        let fc = arima::forecast_xreg(&k.model, &k.y, &k.x, &k.x_future, h).unwrap();
        for (i, (a, b)) in fc.forecast.iter().zip(floats(&k.c["forecast"])).enumerate() {
            assert!(close(*a, b, 1e-6), "{} forecast[{i}]: {a} vs {b}", k.label);
        }
        if let Some(se) = k.c.get("se") {
            for (i, (a, b)) in fc.se.iter().zip(floats(se)).enumerate() {
                assert!(close(*a, b, 1e-6), "{} se[{i}]: {a} vs {b}", k.label);
            }
        }
    }
}

#[test]
fn maximum_likelihood_matches_statsmodels_estimates() {
    for k in cases() {
        let fit = arima::fit_xreg(k.model.arima.order, &k.y, &k.x).unwrap();
        let want = k.c["loglik"].as_f64().unwrap();
        assert!(
            fit.arima.loglik >= want - 1e-3,
            "{}: ours {} vs statsmodels {want}",
            k.label,
            fit.arima.loglik
        );
        let aicc = k.c["aicc"].as_f64().unwrap();
        assert!(
            (fit.arima.aicc - aicc).abs() < 0.01 + 1e-4 * aicc.abs(),
            "{}: aicc {} vs {aicc}",
            k.label,
            fit.arima.aicc
        );
        for (j, ((b, s), (wb, ws))) in fit
            .beta
            .iter()
            .zip(&fit.beta_se)
            .zip(k.model.beta.iter().zip(&k.model.beta_se))
            .enumerate()
        {
            // Same maximum: β agrees to a small fraction of its standard error.
            assert!((b - wb).abs() < 1e-3 * ws, "{} β{j}: {b} vs {wb}", k.label);
            assert!(
                (s / ws - 1.0).abs() < 1e-4,
                "{} se(β{j}): {s} vs {ws}",
                k.label
            );
        }
    }
}

#[test]
fn without_regressors_it_is_plain_arima() {
    let k = &cases()[0];
    let order = k.model.arima.order;
    let plain = arima::fit(order, &k.y).unwrap();
    let x = arima::fit_xreg(order, &k.y, &[]).unwrap();
    assert_eq!(x.arima, plain);
    assert!(x.beta.is_empty());
}

#[test]
fn missing_future_values_name_the_regressor_and_period() {
    let k = cases().into_iter().find(|k| k.x.len() == 2).unwrap();
    let mut xf = k.x_future.clone();
    xf[1][3] = f64::NAN;
    assert_eq!(
        arima::forecast_xreg(&k.model, &k.y, &k.x, &xf, 12).unwrap_err(),
        MissingFuture {
            regressor: 1,
            period: 3
        }
    );
    xf[1].truncate(2);
    assert_eq!(
        arima::paths_xreg(&k.model, &k.y, &k.x, &xf, 12, 10, 1).unwrap_err(),
        MissingFuture {
            regressor: 1,
            period: 2
        }
    );
    // A shorter horizon only needs the values it uses.
    assert!(arima::forecast_xreg(&k.model, &k.y, &k.x, &xf, 2).is_ok());
}

#[test]
fn simulated_paths_agree_with_analytic_intervals() {
    let k = &cases()[1]; // sales ~ ad spend, ARMA(1,1) errors
    let h = 12;
    let fc = arima::forecast_xreg(&k.model, &k.y, &k.x, &k.x_future, h).unwrap();
    let paths = arima::paths_xreg(&k.model, &k.y, &k.x, &k.x_future, h, 4000, 9).unwrap();
    for t in [0, 5, 11] {
        let col: Vec<f64> = paths.iter().map(|p| p[t]).collect();
        let mean = col.iter().sum::<f64>() / col.len() as f64;
        let sd = (col.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / col.len() as f64).sqrt();
        assert!(
            (mean - fc.forecast[t]).abs() < 0.1 * fc.se[t],
            "h={t}: mean {mean} vs {}",
            fc.forecast[t]
        );
        assert!(
            (sd / fc.se[t] - 1.0).abs() < 0.1,
            "h={t}: sd {sd} vs se {}",
            fc.se[t]
        );
    }
}

/// Differencing and the level model agree with R forecast::auto.arima(y, xreg = x) on the
/// fixture series (R 4.6.2, forecast 9.1.0; frequency 12 for the seasonal one):
/// level ~ price: ARIMA(1,0,0) errors with intercept, xreg −12.2709, AICc 583.09 — KPSS on the
/// OLS residuals is 0.27 < 0.463, so a random-walk error over 120 points is not differenced;
/// demand ~ price + promo: d = 0; air_event ~ dummy: ARIMA(2,1,1)(0,1,0)12, d = D = 1.
#[test]
fn automatic_order_differences_the_regression_residuals() {
    let f = fixture();
    let h = f["horizon"].as_u64().unwrap() as usize;
    let pick = |series: &str, regs: &[&str], m: usize| {
        let y = floats(&f["series"][series]);
        let n = y.len();
        let x: Vec<Vec<f64>> = regs
            .iter()
            .map(|r| floats(&f["regressors"][r])[..n].to_vec())
            .collect();
        assert_eq!(floats(&f["regressors"][regs[0]]).len(), n + h);
        let exact = arima::auto_xreg(&y, &x, m, arima::Search::Exact).unwrap();
        let fast = arima::auto_xreg(&y, &x, m, arima::Search::Fast).unwrap();
        assert_eq!(exact.beta.len(), regs.len());
        let o = exact.arima.order;
        assert_eq!((fast.arima.order.d, fast.arima.order.sd), (o.d, o.sd));
        exact
    };
    let level = pick("level", &["price"], 1);
    let o = level.arima.order;
    assert_eq!(
        (o.p, o.d, o.q, o.constant),
        (1, 0, 0, true),
        "{}",
        o.label()
    );
    assert!((level.beta[0] + 12.2709).abs() < 0.01, "{:?}", level.beta);
    assert!(
        (level.arima.aicc - 583.09).abs() < 0.05,
        "{}",
        level.arima.aicc
    );

    let demand = pick("demand", &["price", "promo"], 1);
    assert_eq!(demand.arima.order.d, 0, "{}", demand.arima.order.label());
    assert!((demand.beta[0] + 21.2).abs() < 3.0 * 3.73);
    assert!((demand.beta[1] - 39.1).abs() < 3.0 * 1.62);

    let air = pick("air_event", &["air_dummy"], 12);
    let o = air.arima.order;
    assert_eq!((o.d, o.sd, o.m), (1, 1, 12), "{}", o.label());

    // Without regressors it is the plain automatic search.
    let y = floats(&f["series"]["demand"]);
    let plain = arima::auto_with(&y, 1, arima::Search::Exact).unwrap();
    assert_eq!(
        arima::auto_xreg(&y, &[], 1, arima::Search::Exact)
            .unwrap()
            .arima,
        plain
    );
}
