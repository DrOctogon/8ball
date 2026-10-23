//! Multiple linear regression vs statsmodels OLS (oracles/fixtures/regression.json).

use eightball_forecast::regression::{Regressor, Selection, Settings, fit};
use serde_json::Value;

fn fixture() -> Value {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracles/fixtures/regression.json"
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

fn data() -> (Vec<f64>, Vec<Regressor>) {
    let f = fixture();
    let s = &f["series"];
    let regs = ["permits", "temperature", "price", "noise"]
        .iter()
        .map(|n| Regressor {
            name: n.to_string(),
            values: floats(&s[n]),
            lag: f["lags"][n].as_u64().unwrap() as usize,
        })
        .collect();
    (floats(&s["usage"]), regs)
}

fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!(
        (a - b).abs() <= tol * b.abs().max(1e-12),
        "{what}: {a} vs {b}"
    );
}

#[test]
fn standard_regression_matches_statsmodels() {
    let (y, regs) = data();
    let f = fixture();
    let want = &f["with_constant"];
    let r = fit(&y, &regs, &Settings::default()).unwrap();
    assert_eq!(r.n, want["n"].as_u64().unwrap() as usize);
    let names: Vec<&str> = r.coefficients.iter().map(|c| c.term.as_str()).collect();
    assert_eq!(
        names,
        ["const", "permits (lag 1)", "temperature", "price", "noise"]
    );
    for (i, c) in r.coefficients.iter().enumerate() {
        close(
            c.value,
            floats(&want["coef"])[i],
            1e-9,
            &format!("coef {}", c.term),
        );
        close(
            c.std_error,
            floats(&want["se"])[i],
            1e-9,
            &format!("se {}", c.term),
        );
        close(c.t, floats(&want["t"])[i], 1e-9, &format!("t {}", c.term));
        close(c.p, floats(&want["p"])[i], 1e-6, &format!("p {}", c.term));
        if i > 0 {
            close(
                c.vif.unwrap(),
                floats(&want["vif"])[i - 1],
                1e-9,
                &format!("vif {}", c.term),
            );
        }
    }
    close(r.r2, want["r2"].as_f64().unwrap(), 1e-12, "r2");
    close(r.adj_r2, want["adj_r2"].as_f64().unwrap(), 1e-12, "adj r2");
    close(r.f, want["f"].as_f64().unwrap(), 1e-9, "F");
    close(r.sigma, want["sigma"].as_f64().unwrap(), 1e-9, "sigma");
    close(r.durbin_watson, want["dw"].as_f64().unwrap(), 1e-9, "DW");

    let nc = fit(
        &y,
        &regs,
        &Settings {
            constant: false,
            ..Settings::default()
        },
    )
    .unwrap();
    let want = &f["no_constant"];
    for (i, c) in nc.coefficients.iter().enumerate() {
        close(
            c.value,
            floats(&want["coef"])[i],
            1e-9,
            &format!("no-const coef {}", c.term),
        );
        close(
            c.std_error,
            floats(&want["se"])[i],
            1e-9,
            &format!("no-const se {}", c.term),
        );
    }
    close(nc.r2, want["r2"].as_f64().unwrap(), 1e-12, "uncentered r2");
}

#[test]
fn stepwise_regression_leaves_out_the_noise_regressor() {
    let (y, regs) = data();
    for selection in [Selection::Forward, Selection::Iterative] {
        let s = Settings {
            selection,
            p_add: Some(0.05),
            ..Settings::default()
        };
        let r = fit(&y, &regs, &s).unwrap();
        let terms: Vec<&str> = r.coefficients.iter().map(|c| c.term.as_str()).collect();
        assert_eq!(
            terms,
            ["const", "permits (lag 1)", "temperature", "price"],
            "{selection:?}"
        );
        assert_eq!(r.excluded, ["noise"]);
    }
    // With only the R² criterion, a tiny gain stops the search too.
    let r = fit(
        &y,
        &regs,
        &Settings {
            selection: Selection::Forward,
            r2_threshold: Some(0.01),
            ..Settings::default()
        },
    )
    .unwrap();
    assert!(r.coefficients.iter().any(|c| c.term == "temperature"));
    assert!(r.coefficients.len() < 5);
}

#[test]
fn collinear_regressors_are_rejected() {
    let (y, mut regs) = data();
    let dup = Regressor {
        name: "temp2".into(),
        values: regs[1].values.iter().map(|v| 2.0 * v).collect(),
        lag: 0,
    };
    regs.push(dup);
    assert!(fit(&y, &regs, &Settings::default()).is_none());
}

#[test]
fn regression_competes_with_time_series_methods_and_forecasts_from_regressor_forecasts() {
    use eightball_forecast::{Method, Options, RegressorInput, Validation, forecast};
    let (y, regs) = data();
    let opts = Options {
        horizon: 12,
        period_hint: Some(12),
        validation: Validation::Holdout(12),
        regressors: regs
            .iter()
            .map(|r| RegressorInput {
                name: r.name.clone(),
                values: r.values.iter().map(|v| Some(*v)).collect(),
                lag: r.lag,
            })
            .collect(),
        ..Options::default()
    };
    let f = forecast(&y.iter().map(|v| Some(*v)).collect::<Vec<_>>(), &opts).unwrap();
    // Usage is driven by temperature, so the regression beats the univariate methods.
    assert_eq!(
        f.best.method,
        Method::Regression,
        "{:?}",
        f.ranking
            .iter()
            .map(|r| (&r.label, r.score))
            .collect::<Vec<_>>()
    );
    let reg = f.regression.as_ref().unwrap();
    assert_eq!(reg.inputs.len(), 4);
    let temp = reg.inputs.iter().find(|i| i.name == "temperature").unwrap();
    assert_eq!(temp.forecast.len(), 12);
    // The forecast is the equation applied to the regressors' forecasts.
    let c = |t: &str| {
        reg.fit
            .coefficients
            .iter()
            .find(|c| c.term == t)
            .unwrap()
            .value
    };
    let price = &reg
        .inputs
        .iter()
        .find(|i| i.name == "price")
        .unwrap()
        .forecast;
    let noise = &reg
        .inputs
        .iter()
        .find(|i| i.name == "noise")
        .unwrap()
        .forecast;
    let permits_last = *regs[0].values.last().unwrap(); // lag 1: the first future month uses history
    let want = c("const")
        + c("permits (lag 1)") * permits_last
        + c("temperature") * temp.forecast[0]
        + c("price") * price[0]
        + c("noise") * noise[0];
    assert!(
        (f.forecast[0] - want).abs() < 1e-6 * want.abs(),
        "{} vs {want}",
        f.forecast[0]
    );
    assert!(f.lower[0] < f.forecast[0] && f.forecast[0] < f.upper[0]);
    assert_eq!(f.paths.len(), 1000);

    // "Run only regression" and mismatched lengths.
    let only = Options {
        methods: Some(vec![Method::Regression]),
        ..opts.clone()
    };
    assert_eq!(
        forecast(&y.iter().map(|v| Some(*v)).collect::<Vec<_>>(), &only)
            .unwrap()
            .ranking
            .len(),
        1
    );
    let mut bad = opts.clone();
    bad.regressors[0].values.pop();
    assert!(forecast(&y.iter().map(|v| Some(*v)).collect::<Vec<_>>(), &bad).is_err());
}
