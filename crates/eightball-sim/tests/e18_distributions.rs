//! Johnson SU, kernel density and mixture assumptions in simulations (e18).

use eightball_model::{Severity, io, validate};
use eightball_sim::{RunOptions, SimResult, run};

fn simulate(yaml: &str, base_dir: Option<std::path::PathBuf>) -> SimResult {
    let m = io::from_yaml_str(yaml).unwrap();
    run(
        &m,
        &RunOptions {
            trials: Some(20_000),
            seed: Some(7),
            base_dir,
            ..Default::default()
        },
    )
    .unwrap()
}

fn codes(yaml: &str) -> Vec<(&'static str, String)> {
    validate(&io::from_yaml_str(yaml).unwrap())
        .into_iter()
        .map(|d| (d.code, d.path))
        .collect()
}

#[test]
fn kde_from_a_data_entry_matches_kde_from_its_values() {
    let dir = std::env::temp_dir().join(format!("8ball-kde-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let values = [3.1, 4.7, 5.2, 5.9, 6.4, 7.7, 8.1, 9.6, 10.2, 12.5];
    let mut csv = String::from("day,delay\n");
    for (i, v) in values.iter().enumerate() {
        csv.push_str(&format!("2026-01-{:02},{v}\n", i + 1));
    }
    csv.push_str("2026-01-11,\n"); // missing values are skipped
    std::fs::write(dir.join("delays.csv"), csv).unwrap();
    let model = |dist: &str| {
        format!(
            "schema: 8ball/v0\nname: k\ndata:\n  delays: {{ source: delays.csv, time: day, value: delay }}\nassumptions:\n  delay: {{ dist: {dist} }}\noutputs:\n  delay: {{}}\n"
        )
    };
    let from_data = simulate(
        &model("{ type: kde, data: delays, bandwidth: silverman }"),
        Some(dir.clone()),
    );
    let list = values.map(|v| v.to_string()).join(", ");
    let from_values = simulate(
        &model(&format!(
            "{{ type: kde, values: [{list}], bandwidth: silverman }}"
        )),
        None,
    );
    std::fs::remove_dir_all(&dir).ok();
    let (a, b) = (
        &from_data.assumptions[0].values,
        &from_values.assumptions[0].values,
    );
    assert_eq!(a, b, "same values, same draws");
    // Mean of a KDE is the sample mean; its variance adds h² to the sample variance.
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let s = from_data.assumptions[0].summary.as_ref().unwrap();
    assert!((s.mean - mean).abs() < 0.05, "{} vs {mean}", s.mean);
    // Seeded and deterministic.
    let again = simulate(
        &model(&format!(
            "{{ type: kde, values: [{list}], bandwidth: silverman }}"
        )),
        None,
    );
    assert_eq!(
        again.assumptions[0].values,
        from_values.assumptions[0].values
    );
}

#[test]
fn kde_is_validated() {
    let model = |dist: &str| {
        format!(
            "schema: 8ball/v0\nname: k\nassumptions:\n  x: {{ dist: {dist} }}\noutputs:\n  x: {{}}\n"
        )
    };
    let has = |dist: &str, code: &str, path: &str| {
        let c = codes(&model(dist));
        assert!(
            c.iter().any(|(k, p)| *k == code && p == path),
            "{dist}: {c:?}"
        );
    };
    has(
        "{ type: kde, data: nowhere }",
        "E012",
        "assumptions.x.dist.data",
    );
    has("{ type: kde }", "E005", "assumptions.x.dist.values");
    has(
        "{ type: kde, data: d, values: [1, 2] }",
        "E005",
        "assumptions.x.dist.values",
    );
    has(
        "{ type: kde, values: [1] }",
        "E005",
        "assumptions.x.dist.values",
    );
    has(
        "{ type: kde, values: [1, 2], bandwidth: 0 }",
        "E005",
        "assumptions.x.dist.bandwidth",
    );
    has(
        "{ type: kde, values: [2, 2, 2] }",
        "E005",
        "assumptions.x.dist.bandwidth",
    );
    // A fixed width works for repeated values.
    assert!(codes(&model("{ type: kde, values: [2, 2, 2], bandwidth: 0.5 }")).is_empty());
    // Large inline data warns that sampling may be slow.
    let big: Vec<String> = (0..5001).map(|i| (i % 97).to_string()).collect();
    let m = io::from_yaml_str(&model(&format!(
        "{{ type: kde, values: [{}] }}",
        big.join(",")
    )))
    .unwrap();
    let w: Vec<_> = validate(&m)
        .into_iter()
        .filter(|d| d.code == "W013")
        .collect();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].severity, Severity::Warning);
}

/// Spearman rank correlation.
fn rank_corr(a: &[f64], b: &[f64]) -> f64 {
    let ranks = |v: &[f64]| {
        let mut idx: Vec<usize> = (0..v.len()).collect();
        idx.sort_by(|&i, &j| v[i].total_cmp(&v[j]));
        let mut r = vec![0.0; v.len()];
        for (k, &i) in idx.iter().enumerate() {
            r[i] = k as f64;
        }
        r
    };
    let (ra, rb) = (ranks(a), ranks(b));
    let n = a.len() as f64;
    let m = (n - 1.0) / 2.0;
    let cov: f64 = ra.iter().zip(&rb).map(|(x, y)| (x - m) * (y - m)).sum();
    let var: f64 = ra.iter().map(|x| (x - m).powi(2)).sum();
    cov / var
}

#[test]
fn new_distributions_are_correlated_through_the_copula() {
    let r = simulate(
        "schema: 8ball/v0\nname: c\nassumptions:\n  m: { dist: { type: mixture, components: [ { weight: 2, dist: { type: normal, mean: 0, sd: 1 } }, { weight: 6, dist: { type: lognormal, mean: 5, sd: 2 } } ] } }\n  j: { dist: { type: johnson_su, gamma: -1.2, delta: 2.5, xi: 10, lambda: 3 } }\n  k: { dist: { type: kde, values: [1, 2, 2.5, 4, 7, 7.5, 8, 12], bandwidth: 0.8 } }\n  n: { dist: { type: normal, mean: 0, sd: 1 } }\ncorrelations:\n  pairs: [ [m, n, 0.7], [j, n, -0.5], [k, m, 0.4] ]\nformulas:\n  total: m + j + k + n\noutputs:\n  total: {}\n",
        None,
    );
    let v = |name: &str| {
        &r.assumptions
            .iter()
            .find(|a| a.name == name)
            .unwrap()
            .values
    };
    for (a, b, want) in [("m", "n", 0.7), ("j", "n", -0.5), ("k", "m", 0.4)] {
        let got = rank_corr(v(a), v(b));
        assert!((got - want).abs() < 0.03, "{a}-{b}: {got} vs {want}");
    }
    // Mixture mean: (2·0 + 6·5) / 8.
    let m = r.assumptions.iter().find(|a| a.name == "m").unwrap();
    let mean = m.summary.as_ref().unwrap().mean;
    assert!((mean - 3.75).abs() < 0.05, "{mean}");
}

#[test]
fn mixture_components_take_expression_parameters() {
    let r = simulate(
        "schema: 8ball/v0\nname: e\ninputs: { centre: 50 }\nassumptions:\n  m: { dist: { type: mixture, components: [ { weight: 1, dist: { type: normal, mean: centre, sd: 1 } }, { weight: 1, dist: { type: uniform, min: 0, max: 10 } } ] } }\noutputs:\n  m: {}\n",
        None,
    );
    let s = r.assumptions[0].summary.as_ref().unwrap();
    assert!((s.mean - 27.5).abs() < 0.3, "{}", s.mean);
    let values = &r.assumptions[0].values;
    let near_centre = values.iter().filter(|v| (**v - 50.0).abs() < 5.0).count();
    assert!((near_centre as f64 / values.len() as f64 - 0.5).abs() < 0.02);
}

#[test]
fn mixture_is_validated() {
    let model = |dist: &str| {
        format!(
            "schema: 8ball/v0\nname: m\nassumptions:\n  x: {{ dist: {dist} }}\noutputs:\n  x: {{}}\n"
        )
    };
    let path = "assumptions.x.dist.components";
    for bad in [
        "{ type: mixture, components: [] }",
        "{ type: mixture, components: [ { weight: -1, dist: { type: normal, mean: 0, sd: 1 } } ] }",
        "{ type: mixture, components: [ { weight: 0, dist: { type: normal, mean: 0, sd: 1 } } ] }",
        "{ type: mixture, components: [ { weight: 1, dist: { type: normal, mean: 0, sd: -1 } } ] }",
        "{ type: mixture, components: [ { weight: 1, dist: { type: mixture, components: [ { weight: 1, dist: { type: normal, mean: 0, sd: 1 } } ] } } ] }",
    ] {
        let c = codes(&model(bad));
        assert!(
            c.iter().any(|(k, p)| *k == "E005" && p == path),
            "{bad}: {c:?}"
        );
    }
    let c = codes(&model(
        "{ type: mixture, components: [ { weight: 1, dist: { type: kde, data: missing } } ] }",
    ));
    assert!(
        c.contains(&("E012", "assumptions.x.dist.components.0.dist.data".into())),
        "{c:?}"
    );
}
