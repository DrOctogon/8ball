use eightball_model::Distribution;
use eightball_stats::fit::{FitError, RankBy, estimate, fit, score};
use serde_json::Value;

fn fixtures() -> Vec<Value> {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracles/fixtures/fits.json"
    );
    let v: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    v["cases"].as_array().unwrap().clone()
}

#[test]
fn mle_parameters_and_ks_match_scipy() {
    for c in fixtures() {
        let family = c["family"].as_str().unwrap();
        let mut data: Vec<f64> = c["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect();
        data.sort_by(f64::total_cmp);
        let d = estimate(family, &data).unwrap();
        let got = serde_json::to_value(&d).unwrap();
        for (k, want) in c["params"].as_object().unwrap() {
            let (g, w) = (got[k].as_f64().unwrap(), want.as_f64().unwrap());
            // SciPy's numeric optimizers stop at ~1e-5 relative; ours solve the score equations.
            assert!(
                (g - w).abs() / w.abs() < 1e-4,
                "{family}.{k}: {g} vs scipy {w}"
            );
        }
        let r = score(d, &data).unwrap();
        let want_ks = c["ks"].as_f64().unwrap();
        if r.dist.is_discrete() {
            // scipy.stats.kstest treats the cdf as continuous and overstates D for discrete data;
            // we use the step-aware statistic, which is never larger.
            assert!(
                r.ks <= want_ks + 1e-12,
                "{family} KS {} vs scipy {want_ks}",
                r.ks
            );
        } else {
            assert!(
                (r.ks - want_ks).abs() < 1e-4,
                "{family} KS {} vs scipy {want_ks}",
                r.ks
            );
        }
    }
}

#[test]
fn ranking_recovers_the_generating_family() {
    for c in fixtures() {
        let family = c["family"].as_str().unwrap();
        if family == "exponential" {
            continue; // exponential ⊂ gamma/weibull; any of the three is a correct answer
        }
        let data: Vec<f64> = c["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect();
        let ranked = fit(&data, None, RankBy::Aic).unwrap();
        let top: Vec<&str> = ranked.iter().take(3).map(|r| r.dist.kind()).collect();
        assert!(
            top.contains(&family),
            "{family} not in top 3 by AIC: {top:?}"
        );
    }
}

#[test]
fn fit_rejects_degenerate_input_and_respects_candidates() {
    assert_eq!(
        fit(&[1.0, 2.0], None, RankBy::Aic).unwrap_err(),
        FitError::TooFewValues(2)
    );
    assert_eq!(
        fit(&[3.0; 10], None, RankBy::Aic).unwrap_err(),
        FitError::Constant
    );
    let data = [1.0, 2.5, 3.1, 4.7, 2.2, 3.3, 5.9, 2.8];
    let r = fit(
        &data,
        Some(&["normal", "uniform"]),
        RankBy::KolmogorovSmirnov,
    )
    .unwrap();
    assert_eq!(r.len(), 2);
    assert!(r[0].ks <= r[1].ks);
    // Negative data excludes positive-only families from the defaults.
    let r = fit(
        &[-1.0, 0.5, 2.0, -3.0, 1.1, 0.2],
        None,
        RankBy::AndersonDarling,
    )
    .unwrap();
    assert!(r.iter().all(|f| !matches!(
        f.dist,
        Distribution::Lognormal { .. } | Distribution::Gamma { .. }
    )));
}

#[test]
fn kernel_density_is_listed_last_and_not_ranked() {
    let data: Vec<f64> = (0..60)
        .map(|i| 10.0 + (i as f64 * 0.37).sin() * 3.0 + i as f64 * 0.01)
        .collect();
    for rank in [RankBy::AndersonDarling, RankBy::Aic] {
        let fits = fit(&data, None, rank).unwrap();
        let last = fits.last().unwrap();
        assert!(matches!(last.dist, Distribution::Kde { .. }) && !last.ranked);
        assert!(last.aic.is_nan() && last.bic.is_nan() && last.ks.is_finite());
        assert!(fits[..fits.len() - 1].iter().all(|f| f.ranked));
        assert!(fits.iter().any(|f| f.dist.kind() == "johnson_su"));
    }
}
