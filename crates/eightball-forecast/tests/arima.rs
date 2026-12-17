//! (S)ARIMA vs statsmodels SARIMAX (oracles/fixtures/arima.json).

use eightball_forecast::arima::{self, Arima, Order};
use serde_json::Value;

fn fixture() -> Value {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracles/fixtures/arima.json"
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

fn case_model(c: &Value) -> (Arima, Vec<f64>) {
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
    let f = fixture();
    let y = floats(&f["series"][c["series"].as_str().unwrap()]);
    let model = Arima {
        order,
        ar: floats(&c["ar"]),
        ma: floats(&c["ma"]),
        sar: floats(&c["sar"]),
        sma: floats(&c["sma"]),
        mean: c["mean"].as_f64().unwrap(),
        sigma2: c["sigma2"].as_f64().unwrap(),
        loglik: 0.0,
        aicc: 0.0,
    };
    (model, y)
}

#[test]
fn likelihood_and_forecasts_match_statsmodels() {
    for c in fixture()["cases"].as_array().unwrap() {
        let (model, y) = case_model(c);
        let label = model.order.label();
        let ll = arima::loglik(&model, &y);
        let want = c["loglik"].as_f64().unwrap();
        // statsmodels' sigma2 is an estimated parameter; at the MLE it equals the concentrated σ̂².
        assert!(
            (ll - want).abs() < 1e-4 * want.abs().max(1.0),
            "{label}: loglik {ll} vs {want}"
        );
        let fc = arima::forecast(&model, &y, 12);
        for (i, (a, b)) in fc.forecast.iter().zip(floats(&c["forecast"])).enumerate() {
            assert!(
                (a - b).abs() < 1e-6 * b.abs().max(1.0),
                "{label} forecast[{i}]: {a} vs {b}"
            );
        }
        if let Some(se) = c.get("se") {
            for (i, (a, b)) in fc.se.iter().zip(floats(se)).enumerate() {
                assert!(
                    (a - b).abs() < 1e-6 * b.abs().max(1.0),
                    "{label} se[{i}]: {a} vs {b}"
                );
            }
        }
    }
}

#[test]
fn maximum_likelihood_is_at_least_as_good_as_statsmodels() {
    for c in fixture()["cases"].as_array().unwrap() {
        let (model, y) = case_model(c);
        let fit = arima::fit(model.order, &y).unwrap();
        let want = c["loglik"].as_f64().unwrap();
        assert!(
            fit.loglik >= want - 1e-3,
            "{}: ours {} vs statsmodels {want}",
            model.order.label(),
            fit.loglik
        );
        let aicc = c["aicc"].as_f64().unwrap();
        assert!(
            (fit.aicc - aicc).abs() < 0.01 + 1e-4 * aicc.abs(),
            "{}: aicc {} vs {aicc}",
            model.order.label(),
            fit.aicc
        );
    }
}

#[test]
fn auto_arima_finds_sensible_models() {
    let f = fixture();
    // Airline data: one seasonal and one regular difference, as in Box & Jenkins.
    let air = floats(&f["series"]["air"]);
    let a = arima::auto(&air, 12).unwrap();
    assert_eq!(
        (a.order.d, a.order.sd, a.order.m),
        (1, 1, 12),
        "{}",
        a.order.label()
    );
    // A stationary AR(2) needs no differencing and should find the AR structure.
    let ar2 = floats(&f["series"]["ar2"]);
    let b = arima::auto(&ar2, 0).unwrap();
    assert_eq!(b.order.d, 0, "{}", b.order.label());
    assert!(b.order.constant, "{}", b.order.label());
    assert!(
        b.aicc
            <= arima::fit(
                Order {
                    p: 0,
                    constant: true,
                    ..Order::default()
                },
                &ar2
            )
            .unwrap()
            .aicc
    );
    // A random walk with drift is differenced once.
    let walk = floats(&f["series"]["walk"]);
    assert_eq!(arima::auto(&walk, 0).unwrap().order.d, 1);
}

/// The fast search refits only the CSS-best candidate, which the exact search also refits, so
/// its AICc can never beat the exact search's.
#[test]
fn fast_search_refits_one_candidate_and_never_beats_exact_aicc() {
    let f = fixture();
    for (name, m) in [("air", 12), ("ar2", 0), ("walk", 0)] {
        let y = floats(&f["series"][name]);
        let exact = arima::auto_with(&y, m, arima::Search::Exact).unwrap();
        let fast = arima::auto_with(&y, m, arima::Search::Fast).unwrap();
        assert_eq!(exact.order, arima::auto(&y, m).unwrap().order, "{name}");
        assert!(
            exact.aicc <= fast.aicc,
            "{name}: {} vs {}",
            exact.aicc,
            fast.aicc
        );
        assert_eq!(
            (fast.order.d, fast.order.sd),
            (exact.order.d, exact.order.sd),
            "{name}: differencing is chosen before the search"
        );
    }
}

/// Bootstrapped innovations must be centred: on integrated models a non-zero innovation mean
/// accumulates, so path means drift away from the point forecast with the lead.
#[test]
fn simulated_path_means_match_point_forecasts() {
    let f = fixture();
    for c in f["cases"].as_array().unwrap() {
        let (model, y) = case_model(c);
        if model.order.d + model.order.sd == 0 {
            continue;
        }
        let h = 12;
        let fc = arima::forecast(&model, &y, h);
        let paths: Vec<Vec<f64>> = (0..8)
            .flat_map(|seed| arima::paths(&model, &y, h, 1000, seed))
            .collect();
        let n = paths.len() as f64;
        for k in 0..h {
            let mean = paths.iter().map(|p| p[k]).sum::<f64>() / n;
            let sd = (paths.iter().map(|p| (p[k] - mean).powi(2)).sum::<f64>() / n).sqrt();
            let mc_se = sd / n.sqrt();
            assert!(
                (mean - fc.forecast[k]).abs() < 4.0 * mc_se,
                "{:?} lead {}: path mean − forecast {} vs Monte Carlo SE {mc_se}",
                model.order,
                k + 1,
                mean - fc.forecast[k]
            );
        }
    }
}

#[test]
fn simulated_paths_agree_with_analytic_intervals() {
    let f = fixture();
    let c = &f["cases"][0]; // airline (0,1,1)(0,1,1)12
    let (model, y) = case_model(c);
    let fc = arima::forecast(&model, &y, 12);
    let paths = arima::paths(&model, &y, 12, 4000, 9);
    for h in [0, 5, 11] {
        let col: Vec<f64> = paths.iter().map(|p| p[h]).collect();
        let mean = col.iter().sum::<f64>() / col.len() as f64;
        let sd = (col.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / col.len() as f64).sqrt();
        assert!(
            (mean - fc.forecast[h]).abs() < 0.1 * fc.se[h],
            "h={h}: mean {mean} vs {}",
            fc.forecast[h]
        );
        assert!(
            (sd / fc.se[h] - 1.0).abs() < 0.1,
            "h={h}: sd {sd} vs se {}",
            fc.se[h]
        );
    }
}
