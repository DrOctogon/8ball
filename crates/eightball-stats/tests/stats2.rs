//! e17 statistics vs SciPy/statsmodels (oracles/fixtures/stats2.json, oracles/gen_stats2.py).

use eightball_stats::inference::{
    self, Alternative, PAdjust, PValueMethod, Sample, TestData, TestKind, TestOptions,
};
use eightball_stats::regress::{self, Coefficient, Predictor};
use eightball_stats::studentized_range;
use serde_json::Value;

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracles/fixtures/stats2.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Relative 1e-8 with an absolute floor of 1.
fn close(got: f64, want: f64) -> bool {
    (got - want).abs() <= 1e-8 * want.abs().max(1.0)
}
/// P-values: relative 1e-8 or absolute 1e-12.
fn close_p(got: f64, want: f64) -> bool {
    (got - want).abs() <= (1e-8 * want.abs()).max(1e-12)
}

#[test]
fn studentized_range_matches_scipy() {
    let f = fixture();
    let mut bad = Vec::new();
    for c in f["studentized_range"].as_array().unwrap() {
        let (k, df) = (c["k"].as_f64().unwrap(), c["df"].as_f64().unwrap());
        if let Some(want) = c["sf"].as_f64() {
            let got = studentized_range::sf(c["q"].as_f64().unwrap(), k, df);
            if !close_p(got, want) {
                bad.push(format!("sf q={} k={k} df={df}: {got} vs {want}", c["q"]));
            }
        } else {
            let want = c["ppf"].as_f64().unwrap();
            let got = studentized_range::ppf(c["p"].as_f64().unwrap(), k, df);
            if !close(got, want) {
                bad.push(format!("ppf p={} k={k} df={df}: {got} vs {want}", c["p"]));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} mismatches:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

fn samples(f: &Value, names: &Value) -> Vec<Sample> {
    names
        .as_array()
        .unwrap()
        .iter()
        .map(|n| Sample {
            name: n.as_str().unwrap().into(),
            values: floats(&f["samples"][n.as_str().unwrap()]),
        })
        .collect()
}

#[test]
fn tukey_and_dunn_match_scipy() {
    let f = fixture();
    let mut bad = Vec::new();
    for c in f["posthoc"].as_array().unwrap() {
        let s = samples(&f, &c["groups"]);
        let got = match c["kind"].as_str().unwrap() {
            "tukey" => inference::tukey_hsd(&s).unwrap(),
            _ => {
                let adjust = match c["p_adjust"].as_str().unwrap() {
                    "holm" => PAdjust::Holm,
                    _ => PAdjust::Bonferroni,
                };
                inference::dunn(&s, adjust).unwrap()
            }
        };
        let want = c["pairs"].as_array().unwrap();
        assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(want) {
            let label = format!("{} {}-{}", c["kind"], g.a, g.b);
            assert_eq!(
                (g.a.as_str(), g.b.as_str()),
                (
                    c["groups"][w["i"].as_u64().unwrap() as usize]
                        .as_str()
                        .unwrap(),
                    c["groups"][w["j"].as_u64().unwrap() as usize]
                        .as_str()
                        .unwrap()
                )
            );
            let mut check = |what: &str, ok: bool, gv: f64, wv: &Value| {
                if !ok {
                    bad.push(format!("{label} {what}: got {gv}, want {wv}"));
                }
            };
            check(
                "difference",
                close(g.difference, w["difference"].as_f64().unwrap()),
                g.difference,
                &w["difference"],
            );
            check(
                "p",
                close_p(g.p_value, w["p_value"].as_f64().unwrap()),
                g.p_value,
                &w["p_value"],
            );
            if let Some(z) = w["z"].as_f64() {
                check("z", close(g.statistic, z), g.statistic, &w["z"]);
                let pu = g.p_unadjusted.unwrap();
                let wu = w["p_unadjusted"].as_f64().unwrap();
                check("p unadjusted", close_p(pu, wu), pu, &w["p_unadjusted"]);
            }
            if let Some(lo) = w["ci_low"].as_f64() {
                let (gl, gh) = (g.ci_low.unwrap(), g.ci_high.unwrap());
                check("ci low", close(gl, lo), gl, &w["ci_low"]);
                let hi = w["ci_high"].as_f64().unwrap();
                check("ci high", close(gh, hi), gh, &w["ci_high"]);
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} mismatches:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn posthoc_reports_name_the_pairs_that_differ() {
    let f = fixture();
    let s = samples(&f, &serde_json::json!(["g1", "g2", "g3"]));
    let data = TestData::Samples(s);
    let r = inference::run(TestKind::Tukey, &data, TestOptions::default()).unwrap();
    assert_eq!(r.statistic_name, "F");
    let pairs = r.pairwise.as_ref().unwrap();
    assert_eq!(pairs.len(), 3);
    assert!(pairs[0].significant && !pairs[1].significant);
    assert!(
        r.interpretation.contains("1 of 3 pairs differ")
            && r.interpretation.contains("'g1' vs 'g2'"),
        "{}",
        r.interpretation
    );
    let d = inference::run(
        TestKind::Dunn,
        &data,
        TestOptions {
            p_adjust: PAdjust::Bonferroni,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(d.test.contains("Bonferroni"), "{}", d.test);
    assert!(d.pairwise.unwrap().iter().all(|c| c.p_unadjusted.is_some()));
    // Too-small groups name the group, as for ANOVA.
    let small = TestData::Samples(vec![
        Sample {
            name: "A".into(),
            values: vec![1.0, 2.0],
        },
        Sample {
            name: "B".into(),
            values: vec![3.0],
        },
    ]);
    let e = inference::run(TestKind::Tukey, &small, TestOptions::default()).unwrap_err();
    assert!(e.to_string().contains("group 'B' has 1 value"), "{e}");
}

#[test]
fn one_sided_tests_match_scipy() {
    let f = fixture();
    let mut bad = Vec::new();
    let cases = f["one_sided"].as_array().unwrap();
    assert_eq!(cases.len(), 46);
    for c in cases {
        let s = |k: &str| floats(&f["samples"][c[k].as_str().unwrap()]);
        let alt = match c["alternative"].as_str().unwrap() {
            "less" => Alternative::Less,
            _ => Alternative::Greater,
        };
        let got = match c["kind"].as_str().unwrap() {
            "t" => inference::t_test(&s("x"), &s("y"), c["equal_var"].as_bool().unwrap(), alt),
            "paired_t" => inference::paired_t(&s("x"), &s("y"), alt),
            "one_sample_t" => inference::one_sample_t(&s("x"), c["mu"].as_f64().unwrap(), alt),
            "mann_whitney" => inference::mann_whitney(&s("x"), &s("y"), alt),
            "wilcoxon" => {
                let d: Vec<f64> = s("x").iter().zip(s("y")).map(|(a, b)| a - b).collect();
                inference::wilcoxon(&d, alt)
            }
            "pearson" => inference::pearson(&s("x"), &s("y"), alt),
            "spearman" => inference::spearman(&s("x"), &s("y"), alt),
            "kendall" => inference::kendall(&s("x"), &s("y"), alt),
            k => panic!("unknown kind {k}"),
        }
        .unwrap();
        let label = format!("{} {} {} {}", c["kind"], c["x"], c["y"], c["alternative"]);
        let (ws, wp) = (
            c["statistic"].as_f64().unwrap(),
            c["p_value"].as_f64().unwrap(),
        );
        if !close(got.statistic, ws) {
            bad.push(format!(
                "{label} statistic: got {}, want {ws}",
                got.statistic
            ));
        }
        if !close_p(got.p_value, wp) {
            bad.push(format!("{label} p: got {}, want {wp}", got.p_value));
        }
        if let Some(m) = c["method"].as_str() {
            let want = match m {
                "exact" => PValueMethod::Exact,
                "permutation" => PValueMethod::Permutation,
                _ => PValueMethod::Asymptotic,
            };
            if got.method != Some(want) {
                bad.push(format!("{label} method: got {:?}, want {m}", got.method));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} mismatches:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn one_sided_reports_state_the_alternative() {
    let data = TestData::Samples(vec![
        Sample {
            name: "A".into(),
            values: vec![5.1, 4.9, 5.6, 5.8, 6.0, 5.2],
        },
        Sample {
            name: "B".into(),
            values: vec![6.2, 6.8, 7.1, 6.5, 7.4, 6.9],
        },
    ]);
    let opts = |alternative| TestOptions {
        alternative,
        ..Default::default()
    };
    let less = inference::run(TestKind::T, &data, opts(Alternative::Less)).unwrap();
    let two = inference::run(TestKind::T, &data, TestOptions::default()).unwrap();
    assert!((less.result.p_value - two.result.p_value / 2.0).abs() < 1e-15);
    assert!(
        less.interpretation
            .contains("the alternative is that the mean of 'A' is less than that of 'B'"),
        "{}",
        less.interpretation
    );
    let e = inference::run(TestKind::Anova, &data, opts(Alternative::Greater)).unwrap_err();
    assert!(e.to_string().contains("one-sided"), "{e}");
}

fn predictors(data: &Value, x: &Value, reference: &Value) -> Vec<Predictor> {
    x.as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let name = c.as_str().unwrap().to_string();
            let col = &data[&name];
            if col[0].is_string() {
                Predictor::Categorical {
                    values: col
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap().to_string())
                        .collect(),
                    reference: reference[&name].as_str().map(String::from),
                    name,
                }
            } else {
                Predictor::Numeric {
                    values: floats(col),
                    name,
                }
            }
        })
        .collect()
}

fn check_coefficients(label: &str, got: &[Coefficient], want: &Value, bad: &mut Vec<String>) {
    let want = want.as_array().unwrap();
    assert_eq!(got.len(), want.len(), "{label}");
    for (g, w) in got.iter().zip(want) {
        assert_eq!(g.term, w["term"].as_str().unwrap(), "{label}");
        for (what, gv) in [
            ("estimate", g.estimate),
            ("std_error", g.std_error),
            ("statistic", g.statistic),
            ("ci_low", g.ci_low),
            ("ci_high", g.ci_high),
        ] {
            let wv = w[what].as_f64().unwrap();
            if !close(gv, wv) {
                bad.push(format!("{label} {} {what}: got {gv}, want {wv}", g.term));
            }
        }
        let wp = w["p_value"].as_f64().unwrap();
        if !close_p(g.p_value, wp) {
            bad.push(format!(
                "{label} {} p: got {}, want {wp}",
                g.term, g.p_value
            ));
        }
    }
}

#[test]
fn ols_matches_statsmodels() {
    let f = fixture();
    let data = &f["regression_data"];
    let y = floats(&data["y"]);
    let mut bad = Vec::new();
    for c in f["ols"].as_array().unwrap() {
        let label = format!("ols {} {}", c["x"], c["reference"]);
        let fit = regress::linear("y", &y, &predictors(data, &c["x"], &c["reference"])).unwrap();
        check_coefficients(&label, &fit.coefficients, &c["coefficients"], &mut bad);
        assert_eq!(fit.n, c["n"].as_u64().unwrap() as usize);
        let bp = fit
            .checks
            .iter()
            .find(|k| k.check == "constant_variance")
            .unwrap();
        let sw = fit.checks.iter().find(|k| k.check == "normality").unwrap();
        for (what, gv, wv) in [
            ("r2", fit.r2, &c["r2"]),
            ("adj_r2", fit.adj_r2, &c["adj_r2"]),
            ("f", fit.f, &c["f"]),
            ("df_model", fit.df_model, &c["df_model"]),
            ("df_resid", fit.df_resid, &c["df_resid"]),
            ("sigma", fit.sigma, &c["sigma"]),
            ("shapiro W", sw.statistic, &c["shapiro"][0]),
            ("breusch-pagan LM", bp.statistic, &c["breusch_pagan"][0]),
        ] {
            if !close(gv, wv.as_f64().unwrap()) {
                bad.push(format!("{label} {what}: got {gv}, want {wv}"));
            }
        }
        for (what, gv, wv) in [
            ("f p", fit.f_p_value, &c["f_p_value"]),
            ("shapiro p", sw.p_value.unwrap(), &c["shapiro"][1]),
            (
                "breusch-pagan p",
                bp.p_value.unwrap(),
                &c["breusch_pagan"][1],
            ),
        ] {
            if !close_p(gv, wv.as_f64().unwrap()) {
                bad.push(format!("{label} {what}: got {gv}, want {wv}"));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} mismatches:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn ols_reports_references_and_clear_errors() {
    let f = fixture();
    let data = &f["regression_data"];
    let y = floats(&data["y"]);
    let preds = predictors(data, &serde_json::json!(["x1", "region"]), &Value::Null);
    let fit = regress::linear("y", &y, &preds).unwrap();
    assert_eq!(fit.references[0].level, "east");
    assert!(
        fit.interpretation
            .contains("Significant at the 5% level: x1"),
        "{}",
        fit.interpretation
    );
    // A duplicated column makes the design singular; the error names it.
    let x1 = floats(&data["x1"]);
    let dup = [
        Predictor::Numeric {
            name: "x1".into(),
            values: x1.clone(),
        },
        Predictor::Numeric {
            name: "x1_copy".into(),
            values: x1.iter().map(|v| 2.0 * v).collect(),
        },
    ];
    let e = regress::linear("y", &y, &dup).unwrap_err();
    assert!(e.to_string().contains("singular: 'x1_copy'"), "{e}");
    let e = regress::linear(
        "y",
        &y[..2],
        &dup[..1]
            .iter()
            .map(|p| match p {
                Predictor::Numeric { name, values } => Predictor::Numeric {
                    name: name.clone(),
                    values: values[..2].to_vec(),
                },
                p => p.clone(),
            })
            .collect::<Vec<_>>(),
    )
    .unwrap_err();
    assert!(e.to_string().contains("more rows than coefficients"), "{e}");
    let bad_ref = predictors(
        data,
        &serde_json::json!(["region"]),
        &serde_json::json!({"region": "south"}),
    );
    let e = regress::linear("y", &y, &bad_ref).unwrap_err();
    assert!(e.to_string().contains("reference level 'south'"), "{e}");
}

#[test]
fn logit_matches_statsmodels() {
    let f = fixture();
    let data = &f["logit_data"];
    let y: Vec<String> = floats(&data["churn"])
        .iter()
        .map(|v| format!("{v}"))
        .collect();
    let mut bad = Vec::new();
    for c in f["logit"].as_array().unwrap() {
        let label = format!("logit {} {}", c["x"], c["reference"]);
        let fit =
            regress::logistic("churn", &y, &predictors(data, &c["x"], &c["reference"])).unwrap();
        assert_eq!(fit.event, "1");
        check_coefficients(&label, &fit.coefficients, &c["coefficients"], &mut bad);
        for (g, w) in fit
            .coefficients
            .iter()
            .zip(c["odds_ratios"].as_array().unwrap())
        {
            if !close(g.odds_ratio.unwrap(), w.as_f64().unwrap()) {
                bad.push(format!(
                    "{label} {} odds ratio: got {:?}, want {w}",
                    g.term, g.odds_ratio
                ));
            }
        }
        for (what, gv, wv) in [
            ("log_likelihood", fit.log_likelihood, &c["log_likelihood"]),
            ("ll_null", fit.ll_null, &c["ll_null"]),
            ("pseudo_r2", fit.pseudo_r2, &c["pseudo_r2"]),
            ("lr", fit.lr, &c["lr"]),
        ] {
            if !close(gv, wv.as_f64().unwrap()) {
                bad.push(format!("{label} {what}: got {gv}, want {wv}"));
            }
        }
        if !close_p(fit.lr_p_value, c["lr_p_value"].as_f64().unwrap()) {
            bad.push(format!(
                "{label} lr p: got {}, want {}",
                fit.lr_p_value, c["lr_p_value"]
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "{} mismatches:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn logit_errors_for_separation_singular_and_non_binary() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let x = Predictor::Numeric {
        name: "dose".into(),
        values: vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
    };
    // Complete separation: dose ≤ 3 → no, dose ≥ 4 → yes.
    let e = regress::logistic(
        "ok",
        &s(&["no", "no", "no", "yes", "yes", "yes"]),
        std::slice::from_ref(&x),
    )
    .unwrap_err();
    assert!(e.to_string().contains("perfect separation"), "{e}");
    // Quasi-complete separation: dose ≤ 3 only "no"; overlap at 4.
    let q = Predictor::Numeric {
        name: "dose".into(),
        values: vec![1.0, 2.0, 3.0, 4.0, 4.0, 5.0, 6.0],
    };
    let e = regress::logistic(
        "ok",
        &s(&["no", "no", "no", "no", "yes", "yes", "yes"]),
        &[q],
    )
    .unwrap_err();
    assert!(e.to_string().contains("separation"), "{e}");
    let e = regress::logistic(
        "ok",
        &s(&["a", "b", "c", "a", "b", "c"]),
        std::slice::from_ref(&x),
    )
    .unwrap_err();
    assert!(
        e.to_string()
            .contains("binary outcome; 'ok' has 3 distinct value(s) (a, b, c)"),
        "{e}"
    );
    let twice = Predictor::Numeric {
        name: "dose2".into(),
        values: vec![2.0, 4.0, 6.0, 8.0, 10.0, 12.0],
    };
    let e = regress::logistic(
        "ok",
        &s(&["0", "1", "0", "1", "1", "0"]),
        &[x.clone(), twice],
    )
    .unwrap_err();
    assert!(e.to_string().contains("singular: 'dose2'"), "{e}");
    // Overlapping outcomes fit; text outcomes take the later level as the event.
    let fit = regress::logistic("ok", &s(&["no", "yes", "no", "yes", "yes", "no"]), &[x]).unwrap();
    assert_eq!((fit.event.as_str(), fit.non_event.as_str()), ("yes", "no"));
    assert!(fit.iterations > 1 && fit.iterations < 20);
}
