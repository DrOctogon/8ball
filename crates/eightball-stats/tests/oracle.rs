//! Distributions vs SciPy (oracles/fixtures/distributions.json).

use eightball_model::Distribution;
use eightball_stats::Dist;
use serde_json::Value;

fn fixtures() -> Vec<Value> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracles/fixtures/distributions.json"
    );
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    v["cases"].as_array().unwrap().clone()
}

/// Relative error with an absolute floor.
fn err(got: f64, want: f64) -> f64 {
    (got - want).abs() / want.abs().max(1.0)
}

const TOL: f64 = 1e-8;

#[test]
fn distributions_match_scipy() {
    let mut failures = Vec::new();
    for c in fixtures() {
        let d: Distribution = serde_json::from_value(c["dist"].clone()).unwrap();
        let dist = Dist::from_model(&d, None).unwrap();
        let kind = d.kind();
        let mut check = |what: String, got: f64, want: f64, tol: f64| {
            if !(err(got, want) <= tol) {
                failures.push(format!("{kind} {what}: got {got}, want {want}"));
            }
        };
        for q in c["quantiles"].as_array().unwrap() {
            let (p, want) = (q[0].as_f64().unwrap(), q[1].as_f64().unwrap());
            check(format!("ppf({p})"), dist.ppf(p), want, TOL);
        }
        for pt in c["points"].as_array().unwrap() {
            let x = pt[0].as_f64().unwrap();
            check(
                format!("density({x})"),
                dist.density(x).unwrap(),
                pt[1].as_f64().unwrap(),
                TOL,
            );
            check(
                format!("cdf({x})"),
                dist.cdf(x),
                pt[2].as_f64().unwrap(),
                TOL,
            );
        }
        let (m, v) = dist.moments();
        check("mean".into(), m, c["mean"].as_f64().unwrap(), TOL);
        check("variance".into(), v, c["variance"].as_f64().unwrap(), TOL);
    }
    assert!(
        failures.is_empty(),
        "{} mismatches:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
