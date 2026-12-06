//! Hypothesis tests vs SciPy (oracles/fixtures/stats.json, oracles/gen_stats.py).

use eightball_stats::inference::{
    self, Alternative, PValueMethod, Sample, TestData, TestError, TestKind, TestOptions, TestStat,
};
use serde_json::Value;

const TWO: Alternative = Alternative::TwoSided;

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracles/fixtures/stats.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

/// Statistics: relative 1e-8 with an absolute floor of 1. P-values: relative 1e-8 or
/// absolute 1e-12.
fn close(got: f64, want: f64) -> bool {
    (got - want).abs() <= 1e-8 * want.abs().max(1.0)
}
fn close_p(got: f64, want: f64) -> bool {
    (got - want).abs() <= (1e-8 * want.abs()).max(1e-12)
}

fn method(m: &str) -> PValueMethod {
    match m {
        "exact" => PValueMethod::Exact,
        "permutation" => PValueMethod::Permutation,
        _ => PValueMethod::Asymptotic,
    }
}

fn compute(f: &Value, c: &Value) -> TestStat {
    let s = |k: &str| floats(&f["samples"][c[k].as_str().unwrap()]);
    let groups = || -> Vec<Vec<f64>> {
        c["groups"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| floats(&f["samples"][g.as_str().unwrap()]))
            .collect()
    };
    match c["kind"].as_str().unwrap() {
        "t" => inference::t_test(&s("x"), &s("y"), c["equal_var"].as_bool().unwrap(), TWO),
        "paired_t" => inference::paired_t(&s("x"), &s("y"), TWO),
        "one_sample_t" => inference::one_sample_t(&s("x"), c["mu"].as_f64().unwrap(), TWO),
        "mann_whitney" => inference::mann_whitney(&s("x"), &s("y"), TWO),
        "wilcoxon" => {
            let x = s("x");
            let d: Vec<f64> = match c["y"].as_str() {
                Some(_) => x.iter().zip(s("y")).map(|(a, b)| a - b).collect(),
                None => x.iter().map(|a| a - c["mu"].as_f64().unwrap()).collect(),
            };
            inference::wilcoxon(&d, TWO)
        }
        "anova" | "kruskal" => {
            let g = groups();
            let g: Vec<&[f64]> = g.iter().map(Vec::as_slice).collect();
            if c["kind"] == "anova" {
                inference::anova(&g)
            } else {
                inference::kruskal(&g)
            }
        }
        "chi_square" => {
            let t: Vec<Vec<f64>> = f["tables"][c["table"].as_str().unwrap()]
                .as_array()
                .unwrap()
                .iter()
                .map(floats)
                .collect();
            inference::chi_square(&t)
        }
        "pearson" => inference::pearson(&s("x"), &s("y"), TWO),
        "spearman" => inference::spearman(&s("x"), &s("y"), TWO),
        "kendall" => inference::kendall(&s("x"), &s("y"), TWO),
        k => panic!("unknown kind {k}"),
    }
    .unwrap()
}

#[test]
fn tests_match_scipy() {
    let f = fixture();
    let cases = f["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 57);
    let mut failures = Vec::new();
    for c in cases {
        let got = compute(&f, c);
        let label = format!(
            "{} {}",
            c["kind"],
            c.get("x").or(c.get("groups")).or(c.get("table")).unwrap()
        );
        let mut check = |what: &str, ok: bool, g: f64, w: f64| {
            if !ok {
                failures.push(format!("{label} {what}: got {g}, want {w}"));
            }
        };
        let w = |k: &str| c[k].as_f64().unwrap();
        check(
            "statistic",
            close(got.statistic, w("statistic")),
            got.statistic,
            w("statistic"),
        );
        check(
            "p",
            close_p(got.p_value, w("p_value")),
            got.p_value,
            w("p_value"),
        );
        check(
            "effect",
            close(got.effect_size, w("effect")),
            got.effect_size,
            w("effect"),
        );
        if let Some(df) = c["df"].as_f64() {
            let g = got.df.unwrap_or(f64::NAN);
            check("df", close(g, df), g, df);
        }
        if let Some(df2) = c["df2"].as_f64() {
            let g = got.df2.unwrap_or(f64::NAN);
            check("df2", close(g, df2), g, df2);
        }
        if let Some(m) = c["method"].as_str()
            && got.method != Some(method(m))
        {
            failures.push(format!("{label} method: got {:?}, want {m}", got.method));
        }
    }
    assert!(
        failures.is_empty(),
        "{} mismatches:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn assumption_checks_match_scipy() {
    let f = fixture();
    for c in f["shapiro"].as_array().unwrap() {
        let x = floats(&f["samples"][c["x"].as_str().unwrap()]);
        let (w, p) = inference::shapiro_wilk(&x).unwrap();
        assert!(
            close(w, c["statistic"].as_f64().unwrap()),
            "{} W {w} vs {}",
            c["x"],
            c["statistic"]
        );
        assert!(
            close_p(p, c["p_value"].as_f64().unwrap()),
            "{} p {p} vs {}",
            c["x"],
            c["p_value"]
        );
    }
    for c in f["levene"].as_array().unwrap() {
        let g: Vec<Vec<f64>> = c["groups"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| floats(&f["samples"][n.as_str().unwrap()]))
            .collect();
        let g: Vec<&[f64]> = g.iter().map(Vec::as_slice).collect();
        let (w, p) = inference::levene(&g).unwrap();
        assert!(
            close(w, c["statistic"].as_f64().unwrap()),
            "{} W {w}",
            c["groups"]
        );
        assert!(
            close_p(p, c["p_value"].as_f64().unwrap()),
            "{} p {p}",
            c["groups"]
        );
    }
}

#[test]
fn expected_counts_match_scipy() {
    let f = fixture();
    for c in f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["kind"] == "chi_square")
    {
        let t: Vec<Vec<f64>> = f["tables"][c["table"].as_str().unwrap()]
            .as_array()
            .unwrap()
            .iter()
            .map(floats)
            .collect();
        let want: Vec<Vec<f64>> = c["expected"]
            .as_array()
            .unwrap()
            .iter()
            .map(floats)
            .collect();
        for (g, w) in inference::expected_counts(&t)
            .iter()
            .flatten()
            .zip(want.iter().flatten())
        {
            assert!(close(*g, *w), "{g} vs {w}");
        }
    }
}

fn sample(name: &str, values: &[f64]) -> Sample {
    Sample {
        name: name.into(),
        values: values.to_vec(),
    }
}

#[test]
fn report_carries_checks_effect_and_reading() {
    let a = [5.1, 4.9, 5.6, 5.8, 6.0, 5.2, 5.5, 5.9];
    let b = [6.2, 6.8, 7.1, 6.5, 7.4, 6.9, 7.0];
    let data = TestData::Samples(vec![sample("A", &a), sample("B", &b)]);
    let r = inference::run(TestKind::T, &data, TestOptions::default()).unwrap();
    assert_eq!(r.test, "Welch two-sample t-test");
    assert_eq!(r.effect_size_name, "cohens_d");
    assert_eq!(r.effect_magnitude, "large");
    assert_eq!((r.samples[0].n, r.samples[1].n), (8, 7));
    // Shapiro-Wilk per group and Levene, as information only.
    let kinds: Vec<&str> = r.checks.iter().map(|c| c.check).collect();
    assert_eq!(kinds, ["normality", "normality", "equal_variances"]);
    assert!(
        r.interpretation.contains("statistically significant"),
        "{}",
        r.interpretation
    );
    // Student when asked: same data, different df, never switched silently.
    let s = inference::run(
        TestKind::T,
        &data,
        TestOptions {
            equal_var: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.result.df, Some(13.0));
    assert_ne!(s.result.df, r.result.df);

    let cats = TestData::Categories([
        (
            "x".into(),
            ["a", "a", "b", "b", "a", "b"].map(String::from).to_vec(),
        ),
        (
            "y".into(),
            ["u", "v", "v", "v", "u", "u"].map(String::from).to_vec(),
        ),
    ]);
    let c = inference::run(TestKind::ChiSquare, &cats, TestOptions::default()).unwrap();
    let t = c.table.unwrap();
    assert_eq!(
        (t.rows, t.columns),
        (
            vec!["a".to_string(), "b".into()],
            vec!["u".to_string(), "v".into()]
        )
    );
    assert_eq!(t.counts, [[2.0, 1.0], [1.0, 2.0]]);
    assert!(!c.checks[0].passed, "expected counts below 5 are flagged");
}

#[test]
fn too_small_groups_give_clear_errors() {
    let data = TestData::Samples(vec![sample("A", &[1.0, 2.0, 3.0]), sample("B", &[4.0])]);
    let e = inference::run(TestKind::T, &data, TestOptions::default()).unwrap_err();
    assert!(
        matches!(&e, TestError::TooSmall(m) if m.contains("group 'B' has 1 value")),
        "{e}"
    );
    let one = TestData::Samples(vec![sample("A", &[1.0, 2.0, 3.0])]);
    let e = inference::run(TestKind::Anova, &one, TestOptions::default()).unwrap_err();
    assert!(e.to_string().contains("at least 2"), "{e}");
    let e = inference::wilcoxon(&[0.0, 0.0], TWO).unwrap_err();
    assert!(e.to_string().contains("all differences are zero"), "{e}");
    let e = inference::pearson(&[1.0, 2.0], &[2.0, 1.0], TWO).unwrap_err();
    assert!(e.to_string().contains("at least 3"), "{e}");
}

#[test]
fn edge_cases_found_in_review() {
    use eightball_stats::inference::*;
    // Constant groups whose values are not exactly representable are still constant.
    assert!(t_test(&[0.1; 3], &[0.2; 3], false, TWO).is_err());
    assert!(one_sample_t(&[0.1; 3], 0.0, TWO).is_err());
    assert!(anova(&[&[0.1; 3], &[0.2; 3]]).is_err());
    // One value per group: no within-group information.
    assert!(kruskal(&[&[1.0], &[2.0], &[3.0]]).is_err());
    // Differences below 1e-162 must not underflow into ties: perfect concordance.
    let x = [0.0, 1e-170, 2e-170, 3e-170];
    let r = kendall(&x, &x, TWO).unwrap();
    assert!((r.statistic - 1.0).abs() < 1e-12, "{}", r.statistic);
}

/// Must match `case` in oracles/gen_kendall_large.py (64-bit LCG integers).
fn kendall_large_case(kind: &str, n: usize, seed: u64) -> (Vec<f64>, Vec<f64>) {
    let mut state = seed;
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        state >> 33
    };
    (0..n as u64)
        .map(|i| {
            let (a, b) = match kind {
                "ties" => {
                    let a = next() % 50;
                    (a, (a * 3 + next() % 40) % 60)
                }
                "continuous" => {
                    let a = next();
                    (a, a / 128 + next())
                }
                "independent" => (next(), next()),
                _ => (
                    i,
                    match i {
                        1000 => 1001,
                        1001 => 1000,
                        _ => i,
                    },
                ),
            };
            (a as f64, b as f64)
        })
        .unzip()
}

/// Above the pair-by-pair limit Kendall counts pairs with Knight's O(n log n) algorithm; tau-b
/// and every alternative's p-value match scipy (oracles/gen_kendall_large.py).
#[test]
fn kendall_large_samples_match_scipy() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracles/fixtures/kendall_large.json"
    );
    let f: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for c in f["cases"].as_array().unwrap() {
        let kind = c["kind"].as_str().unwrap();
        let (x, y) = kendall_large_case(
            kind,
            c["n"].as_u64().unwrap() as usize,
            c["seed"].as_u64().unwrap(),
        );
        for (alt, key) in [
            (TWO, "two-sided"),
            (Alternative::Less, "less"),
            (Alternative::Greater, "greater"),
        ] {
            let r = inference::kendall(&x, &y, alt).unwrap();
            let tau = c["tau"].as_f64().unwrap();
            assert!(
                close(r.statistic, tau),
                "{kind}: tau {} vs {tau}",
                r.statistic
            );
            let p = c[key].as_f64().unwrap();
            assert!(
                (r.p_value - p).abs() <= 1e-8 * p.abs() || (r.p_value - p).abs() <= 1e-12,
                "{kind} {key}: p {} vs {p}",
                r.p_value
            );
        }
    }
}
