//! e24 price elasticity and promotion lift vs statsmodels (oracles/fixtures/cpg.json,
//! oracles/gen_cpg.py), and `from_estimate` assumptions.

use std::path::{Path, PathBuf};

use eightball_model::EstimateSpec;
use eightball_sim::estimates::{self, Estimate};
use serde_json::{Value, json};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture() -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(root().join("oracles/fixtures/cpg.json")).unwrap(),
    )
    .unwrap()
}

/// Run a fixture case (`file`, `holidays` as paths; the rest as an `estimates:` entry).
fn run(kind: &str, case: &Value) -> Result<Estimate, String> {
    let mut spec = case.clone();
    let o = spec.as_object_mut().unwrap();
    let file = o.remove("file").unwrap();
    let holidays = o.remove("holidays");
    o.insert("kind".into(), json!(kind));
    o.insert("data".into(), json!("sales"));
    if holidays.is_some() {
        o.insert("holidays".into(), json!("holidays"));
    }
    let spec: EstimateSpec = serde_json::from_value(spec).unwrap();
    let table = eightball_data::load(&root().join(file.as_str().unwrap()), None).unwrap();
    let dates = holidays.map(|h| {
        let t = eightball_data::load(&root().join(h.as_str().unwrap()), None).unwrap();
        eightball_sim::forecasting::event_dates(&t, None, None).unwrap()
    });
    estimates::estimate(&table, &spec, dates.as_deref())
}

fn close(got: f64, want: f64) -> bool {
    (got - want).abs() <= 1e-8 * want.abs().max(1.0)
}

fn check(label: &str, got: &Value, want: &Value, keys: &[&str], bad: &mut Vec<String>) {
    for k in keys {
        let (g, w) = (got[k].as_f64(), want[k].as_f64());
        match (g, w) {
            (Some(g), Some(w)) if close(g, w) => {}
            _ => bad.push(format!("{label} {k}: got {:?}, want {:?}", got[k], want[k])),
        }
    }
}

fn check_fit(label: &str, got: &Value, want: &Value, bad: &mut Vec<String>) {
    check(
        label,
        got,
        want,
        &["r2", "adj_r2", "f", "f_p_value", "sigma", "df_resid", "n"],
        bad,
    );
    let (g, w) = (
        got["coefficients"].as_array().unwrap(),
        want["coefficients"].as_array().unwrap(),
    );
    if g.len() != w.len() {
        bad.push(format!("{label}: {} terms, want {}", g.len(), w.len()));
        return;
    }
    for (g, w) in g.iter().zip(w) {
        assert_eq!(g["term"], w["term"], "{label}");
        let l = format!("{label} {}", w["term"]);
        let keys = ["estimate", "std_error", "statistic", "ci_low", "ci_high"];
        check(&l, g, w, &keys, bad);
        // Tiny p-values are compared relatively.
        let (gp, wp) = (
            g["p_value"].as_f64().unwrap(),
            w["p_value"].as_f64().unwrap(),
        );
        if (gp - wp).abs() > 1e-8 * wp.clamp(1e-300, 1.0) && (gp - wp).abs() > 1e-12 {
            bad.push(format!("{l} p: got {gp}, want {wp}"));
        }
    }
}

#[test]
fn elasticity_matches_statsmodels() {
    let f = fixture();
    let mut bad = Vec::new();
    for c in f["elasticity"].as_array().unwrap() {
        let label = format!("elasticity {}", c["case"]);
        let Estimate::Elasticity(fit) = run("elasticity", &c["case"]).unwrap() else {
            panic!("{label}: not an elasticity")
        };
        let got = serde_json::to_value(&fit).unwrap();
        check_fit(&label, &got["regression"], &c["expected"], &mut bad);
        assert_eq!(got["elasticity"]["term"], "log_price");
        assert_eq!(got["elasticity"], got["regression"]["coefficients"][1]);
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn lift_matches_statsmodels() {
    let f = fixture();
    let mut bad = Vec::new();
    for c in f["lift"].as_array().unwrap() {
        let label = format!("lift {}", c["case"]);
        let Estimate::Lift(fit) = run("lift", &c["case"]).unwrap() else {
            panic!("{label}: not a lift")
        };
        let got = serde_json::to_value(&fit).unwrap();
        let want = &c["expected"];
        check_fit(&label, &got["baseline"], &want["baseline"], &mut bad);
        assert_eq!(got["baseline_periods"], want["baseline_periods"], "{label}");
        let (gp, wp) = (
            got["promotions"].as_array().unwrap(),
            want["promotions"].as_array().unwrap(),
        );
        assert_eq!(gp.len(), wp.len(), "{label}");
        for (g, w) in gp.iter().zip(wp) {
            for k in ["start", "end", "periods", "dip_periods"] {
                assert_eq!(g[k], w[k], "{label} {k}");
            }
            assert_eq!(g.get("dip").is_some(), w.get("dip").is_some(), "{label}");
            let keys: &[&str] = if w.get("dip").is_some() {
                &["units", "baseline", "lift", "dip"]
            } else {
                &["units", "baseline", "lift"]
            };
            check(&format!("{label} {}", w["start"]), g, w, keys, &mut bad);
        }
        let avg = ["estimate", "std_error", "df", "ci_low", "ci_high", "n"];
        check(
            &format!("{label} average_lift"),
            &got["average_lift"],
            &want["average_lift"],
            &avg,
            &mut bad,
        );
        if want["average_dip"].is_null() {
            assert!(got.get("average_dip").is_none(), "{label}");
        } else {
            check(
                &format!("{label} average_dip"),
                &got["average_dip"],
                &want["average_dip"],
                &avg,
                &mut bad,
            );
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// scripts/gen_beauty_sales.py: elasticity −2.8 and display effect 0.25 (mascara; month
/// seasonality and holidays as generated), lift +45% and a two-week dip of about −10% (serum).
#[test]
fn estimates_recover_the_synthetic_truth() {
    let mascara = json!({ "file": "templates/data/beauty-mascara-weekly-sales.csv", "units": "units",
        "price": "price", "promotion": "promotion", "seasonality": "month",
        "holidays": "templates/data/us-retail-holidays.csv" });
    let e = run("elasticity", &mascara).unwrap();
    for (p, truth) in [("elasticity", -2.8), ("promotion", 0.25), ("holiday", 0.15)] {
        let (est, se, df) = e.parameter(p).unwrap();
        let tq = 1.976; // t(0.975) for df ≈ 140
        assert!(df > 130.0, "{df}");
        assert!(
            (est - truth).abs() < tq * se,
            "{p}: {est} ± {se}, truth {truth}"
        );
    }
    let serum = json!({ "file": "templates/data/beauty-serum-weekly-sales.csv", "units": "units",
        "promotion": "promotion", "seasonality": "month", "dip_periods": 2 });
    let Estimate::Lift(l) = run("lift", &serum).unwrap() else {
        panic!()
    };
    assert!(
        l.average_lift.ci_low < 0.45 && 0.45 < l.average_lift.ci_high,
        "{l:?}"
    );
    let d = l.average_dip.unwrap();
    assert!(d.ci_low < -0.10 && -0.10 < d.ci_high, "{d:?}");
    assert_eq!(l.promotions.len(), 11);
}

#[test]
fn estimate_errors_are_clear() {
    let dir = tempfile_dir("errors");
    std::fs::write(
        dir.join("s.csv"),
        "week,price,promo,units\n2024-01-01,2,0,10\n2024-01-08,2,1,0\n2024-01-15,1.5,0,12\n2024-01-22,2,0,9\n",
    )
    .unwrap();
    let base =
        json!({ "file": dir.join("s.csv").to_str().unwrap(), "units": "units", "price": "price" });
    let e = run("elasticity", &base).unwrap_err();
    assert!(
        e.contains("units must be > 0") && e.contains("2024-01-08") && e.contains("filter"),
        "{e}"
    );
    let one = json!({ "file": dir.join("s.csv").to_str().unwrap(), "units": "units", "promotion": "promo" });
    let e = run("lift", &one).unwrap_err();
    assert!(e.contains("1 promotion(s)"), "{e}");
    // Each holiday falls in the same ISO week every year: week dummies absorb the holiday term.
    let singular = json!({ "file": "templates/data/beauty-mascara-weekly-sales.csv", "units": "units",
        "price": "price", "seasonality": "week", "holidays": "templates/data/us-retail-holidays.csv" });
    let e = run("elasticity", &singular).unwrap_err();
    assert!(e.contains("singular") && e.contains("'holiday'"), "{e}");
    let e = estimates::estimate(
        &eightball_data::load(
            &root().join("templates/data/beauty-serum-weekly-sales.csv"),
            None,
        )
        .unwrap(),
        &serde_json::from_value(
            json!({ "kind": "elasticity", "data": "d", "units": "units", "price": "price" }),
        )
        .unwrap(),
        None,
    )
    .unwrap()
    .parameter("nope")
    .unwrap_err();
    assert!(
        e.contains("no parameter 'nope'") && e.contains("log_price"),
        "{e}"
    );
}

fn tempfile_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("8ball-e24-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

const MODEL: &str = "schema: 8ball/v0\nname: promo\ndata:\n  sales: { source: data/beauty-mascara-weekly-sales.csv, time: week }\n  holidays: { source: data/us-retail-holidays.csv, time: date }\nestimates:\n  mascara: { kind: elasticity, data: sales, units: units, price: price, promotion: promotion, seasonality: month, holidays: holidays }\nassumptions:\n  e_normal: { from_estimate: { estimate: mascara, parameter: elasticity } }\n  e_t: { from_estimate: { estimate: mascara, parameter: elasticity, dist: t } }\n  display: { from_estimate: { estimate: mascara, parameter: promotion } }\nformulas:\n  lift_25: 0.75 ^ e_normal - 1\noutputs:\n  e_normal: {}\n  e_t: {}\n  lift_25: {}\n";

#[test]
fn from_estimate_samples_the_coefficient() {
    let m = eightball_model::io::from_yaml_str(MODEL).unwrap();
    assert!(
        eightball_model::validate(&m).is_empty(),
        "{:?}",
        eightball_model::validate(&m)
    );
    let opts = eightball_sim::RunOptions {
        trials: Some(20_000),
        seed: Some(7),
        base_dir: Some(root().join("templates")),
        ..Default::default()
    };
    let r = eightball_sim::run(&m, &opts).unwrap();
    let (est, se, _) = estimates::run_estimate(&m, Some(&root().join("templates")), "mascara")
        .unwrap()
        .parameter("elasticity")
        .unwrap();
    for name in ["e_normal", "e_t"] {
        let s = r.output(name).unwrap().summary.clone().unwrap();
        assert!((s.mean - est).abs() < 0.01, "{name}: {} vs {est}", s.mean);
        assert!(
            (s.std / se - 1.0).abs() < 0.03,
            "{name}: sd {} vs se {se}",
            s.std
        );
    }
    // Same seed, same draws: deterministic and offline.
    let again = eightball_sim::run(&m, &opts).unwrap();
    assert_eq!(
        r.output("lift_25").unwrap().summary.clone().unwrap().mean,
        again
            .output("lift_25")
            .unwrap()
            .summary
            .clone()
            .unwrap()
            .mean
    );
    let mut bad = m.clone();
    bad.assumptions["display"]
        .from_estimate
        .as_mut()
        .unwrap()
        .parameter = "month[T.13]".into();
    let e = eightball_sim::run(&bad, &opts).unwrap_err().to_string();
    assert!(
        e.contains("assumption 'display'") && e.contains("no parameter 'month[T.13]'"),
        "{e}"
    );
}

#[test]
fn from_estimate_validation() {
    let codes = |yaml: &str| -> Vec<String> {
        eightball_model::validate(&eightball_model::io::from_yaml_str(yaml).unwrap())
            .iter()
            .map(|d| format!("{} {}", d.code, d.path))
            .collect()
    };
    let unknown = MODEL.replace(
        "estimate: mascara, parameter: promotion",
        "estimate: nope, parameter: promotion",
    );
    assert_eq!(
        codes(&unknown),
        ["E012 assumptions.display.from_estimate.estimate"]
    );
    let lift = MODEL.replace("kind: elasticity", "kind: lift");
    assert_eq!(
        codes(&lift),
        [
            "E012 assumptions.e_normal.from_estimate.parameter",
            "E012 assumptions.e_t.from_estimate.parameter",
            "E012 assumptions.display.from_estimate.parameter",
            "E012 estimates.mascara.price",
        ]
    );
    let no_price = MODEL.replace(" price: price,", "");
    assert_eq!(codes(&no_price), ["E012 estimates.mascara.price"]);
    let no_data = MODEL.replace("data: sales, units", "data: nope, units");
    assert_eq!(codes(&no_data), ["E012 estimates.mascara.data"]);
    let both = MODEL.replace(
        "e_t: { from_estimate:",
        "e_t: { dist: { type: normal, mean: 0, sd: 1 }, from_estimate:",
    );
    assert_eq!(codes(&both), ["E006 assumptions.e_t"]);
}
