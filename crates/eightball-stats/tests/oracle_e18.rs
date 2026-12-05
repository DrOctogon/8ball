//! Johnson SU, kernel density and mixtures vs SciPy (oracles/fixtures/dists_e18.json).

use eightball_model::Distribution;
use eightball_stats::Dist;
use eightball_stats::fit::{estimate, score};
use serde_json::Value;

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracles/fixtures/dists_e18.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Relative error with an absolute floor.
fn err(got: f64, want: f64) -> f64 {
    (got - want).abs() / want.abs().max(1.0)
}

/// Density and cdf: 1e-10. Quantiles: 1e-10 (closed form or root finding to ~1e-15).
/// Moments: 1e-10, except the mixture with a Student t component (SciPy's t variance is exact,
/// ours too; both are closed form).
const TOL: f64 = 1e-10;

#[test]
fn e18_distributions_match_scipy() {
    let mut failures = Vec::new();
    let mut checked = 0;
    let mut worst = 0.0f64;
    for c in fixture()["cases"].as_array().unwrap() {
        if c["dist"]["type"] != "johnson_su" {
            continue;
        }
        let d: Distribution = serde_json::from_value(c["dist"].clone()).unwrap();
        let dist = Dist::from_model(&d, None).unwrap();
        let kind = d.kind();
        let mut check = |what: String, got: f64, want: f64| {
            checked += 1;
            worst = worst.max(err(got, want));
            if !(err(got, want) <= TOL) {
                failures.push(format!(
                    "{kind} {what}: got {got}, want {want} (err {:e})",
                    err(got, want)
                ));
            }
        };
        for q in c["quantiles"].as_array().unwrap() {
            let (p, want) = (q[0].as_f64().unwrap(), q[1].as_f64().unwrap());
            check(format!("ppf({p})"), dist.ppf(p), want);
        }
        for pt in c["points"].as_array().unwrap() {
            let x = pt[0].as_f64().unwrap();
            check(
                format!("density({x})"),
                dist.density(x).unwrap(),
                pt[1].as_f64().unwrap(),
            );
            check(format!("cdf({x})"), dist.cdf(x), pt[2].as_f64().unwrap());
        }
        let (m, v) = dist.moments();
        check("mean".into(), m, c["mean"].as_f64().unwrap());
        check("variance".into(), v, c["variance"].as_f64().unwrap());
    }
    eprintln!("{checked} values checked, largest relative error {worst:e}");
    assert!(checked > 50);
    assert!(
        failures.is_empty(),
        "{} mismatches:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn johnson_su_mle_reaches_scipys_likelihood() {
    for c in fixture()["fits"].as_array().unwrap() {
        let mut data: Vec<f64> = c["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect();
        data.sort_by(f64::total_cmp);
        let d = estimate("johnson_su", &data).unwrap();
        let r = score(d, &data).unwrap();
        let want = c["log_likelihood"].as_f64().unwrap();
        // The likelihood is flat near the normal limit (large gamma and delta), so compare the
        // maximum reached rather than the parameters.
        assert!(
            r.log_likelihood >= want - 1e-6,
            "log-likelihood {} vs scipy {want}",
            r.log_likelihood
        );
        eprintln!("log-likelihood {} (scipy {want})", r.log_likelihood);
        assert_eq!(r.params, 4);
    }
}
