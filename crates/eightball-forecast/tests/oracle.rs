//! Exponential smoothing vs statsmodels Holt-Winters (oracles/fixtures/ets.json).

use eightball_forecast::methods::{Init, Method, Params, Spec, ets, fit, sse};
use serde_json::Value;

fn fixture() -> Value {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracles/fixtures/ets.json"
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

fn method(name: &str) -> Method {
    serde_json::from_value(Value::String(name.into())).unwrap()
}

#[test]
fn recursions_match_statsmodels_exactly() {
    let f = fixture();
    let y = floats(&f["y"]);
    for c in f["cases"].as_array().unwrap() {
        let name = c["method"].as_str().unwrap();
        let p = &c["params"];
        let g = |k: &str| p.get(k).and_then(Value::as_f64);
        let spec = Spec {
            method: method(name),
            params: Params {
                alpha: g("alpha"),
                beta: g("beta"),
                gamma: g("gamma"),
                phi: g("phi"),
                window: None,
                arima: None,
                garch: None,
                reg_arima: None,
            },
            period: c["period"].as_u64().unwrap() as usize,
        };
        let init = Init {
            level: c["init"]["level"].as_f64().unwrap(),
            trend: c["init"]["trend"].as_f64().unwrap(),
            seasonal: floats(&c["init"]["seasonal"]),
        };
        let (fitted, fc) = ets(&spec, &y, 12, &init);
        for (i, (a, b)) in fitted.iter().zip(floats(&c["fitted"])).enumerate() {
            assert!(
                (a - b).abs() < 1e-8 * b.abs().max(1.0),
                "{name} fitted[{i}]: {a} vs {b}"
            );
        }
        // statsmodels overwrites the seasonal state updated at the last observation before
        // forecasting (`s[nobs + m - 1:] = [s[(nobs - 1) + j % m] ...]` in holtwinters/model.py),
        // so its forecasts at h ≡ 0 (mod m) use the previous cycle's seasonal index. 8ball uses the
        // latest state (Hyndman et al., ŷ_{T+h} uses s_{T+h−m(k+1)}), so compare h < m only.
        let m = spec.period.max(1);
        let n_cmp = if spec.method.is_seasonal() { m - 1 } else { 12 };
        for (i, (a, b)) in fc
            .iter()
            .zip(floats(&c["forecast"]))
            .take(n_cmp)
            .enumerate()
        {
            assert!(
                (a - b).abs() < 1e-8 * b.abs().max(1.0),
                "{name} forecast[{i}]: {a} vs {b}"
            );
        }
    }
}

#[test]
fn optimizer_is_at_least_as_good_as_statsmodels() {
    let f = fixture();
    let y = floats(&f["y"]);
    for c in f["cases"].as_array().unwrap() {
        let name = c["method"].as_str().unwrap();
        let ours = sse(&fit(method(name), &y, 12), &y);
        let theirs = c["optimized_sse"].as_f64().unwrap();
        assert!(
            ours <= theirs * 1.001,
            "{name}: ours {ours:.3} vs statsmodels {theirs:.3}"
        );
    }
}

#[test]
fn garch_matches_the_arch_package() {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracles/fixtures/garch.json"
    );
    let f: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let y = floats(&f["y"]);
    let g = eightball_forecast::garch::fit(&y).expect("fits");
    // The likelihood is what both optimizers maximize: it must agree tightly.
    let ll = f["loglik"].as_f64().unwrap();
    assert!((g.loglik - ll).abs() < 1e-4, "loglik {} vs {ll}", g.loglik);
    for (k, got) in [
        ("mu", g.mu),
        ("omega", g.omega),
        ("alpha", g.alpha),
        ("beta", g.beta),
    ] {
        let want = f["fit"][k].as_f64().unwrap();
        assert!((got - want).abs() < 1e-4, "{k}: {got} vs {want}");
    }
    let want = floats(&f["variance_forecast"]);
    let got = eightball_forecast::garch::variance_forecast(&g, &y, want.len());
    for (k, (a, b)) in got.iter().zip(&want).enumerate() {
        assert!((a / b - 1.0).abs() < 1e-4, "lead {}: {a} vs {b}", k + 1);
    }
}
