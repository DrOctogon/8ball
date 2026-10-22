use eightball_model::{Bounds, CustomEntry, Distribution, Param, Sampling};
use eightball_stats::{Dist, DistError, UniformSource, rng::stream_id};

fn normal(mean: f64, sd: f64) -> Distribution {
    Distribution::Normal {
        mean: mean.into(),
        sd: sd.into(),
    }
}

/// Kolmogorov–Smirnov statistic of `xs` against `dist`.
fn ks(xs: &mut [f64], dist: &Dist) -> f64 {
    xs.sort_by(f64::total_cmp);
    let n = xs.len() as f64;
    xs.iter()
        .enumerate()
        .map(|(i, &x)| {
            let f = dist.cdf(x);
            (f - i as f64 / n).abs().max(((i + 1) as f64 / n - f).abs())
        })
        .fold(0.0, f64::max)
}

#[test]
fn sampled_values_follow_the_distribution_for_every_method() {
    let dists = [
        normal(15000.0, 1000.0),
        Distribution::Gamma {
            shape: 0.5.into(),
            scale: 2.0.into(),
            location: 0.0.into(),
        },
        Distribution::BetaPert {
            min: 1.0.into(),
            mode: 2.0.into(),
            max: 10.0.into(),
        },
        Distribution::Lognormal {
            mean: 4.5.into(),
            sd: 0.6.into(),
        },
    ];
    let n = 20_000;
    // KS critical value at alpha = 0.001 is about 1.95 / sqrt(n).
    let crit = 1.95 / (n as f64).sqrt();
    for d in &dists {
        let dist = Dist::from_model(d, None).unwrap();
        for method in [
            Sampling::MonteCarlo,
            Sampling::LatinHypercube,
            Sampling::Sobol,
        ] {
            let src = UniformSource {
                method,
                seed: 7,
                stream: stream_id("a"),
                dimension: 3,
                total: n,
            };
            let mut u = vec![0.0; n as usize];
            src.fill(0, &mut u);
            let mut xs: Vec<f64> = u.iter().map(|&u| dist.ppf(u)).collect();
            let d_stat = ks(&mut xs, &dist);
            assert!(
                d_stat < crit,
                "{} {method:?}: KS {d_stat} >= {crit}",
                d.kind()
            );
            if method != Sampling::MonteCarlo {
                // Stratified methods should be far closer than the MC bound.
                assert!(d_stat < crit / 5.0, "{} {method:?}: KS {d_stat}", d.kind());
            }
        }
    }
}

#[test]
fn truncation_restricts_and_renormalizes() {
    let t = Dist::from_model(
        &normal(0.0, 1.0),
        Some(&Bounds {
            min: Some(0.0),
            max: Some(1.0),
        }),
    )
    .unwrap();
    for i in 1..100 {
        let x = t.ppf(i as f64 / 100.0);
        assert!((0.0..=1.0).contains(&x));
    }
    assert!((t.cdf(1.0) - 1.0).abs() < 1e-12 && t.cdf(0.0) == 0.0);
    // Truncated standard normal on [0, 1]: mean = (φ(0) − φ(1)) / (Φ(1) − Φ(0)) ≈ 0.459862.
    assert!((t.mean() - 0.459_862).abs() < 1e-5, "{}", t.mean());

    // Discrete truncation is inclusive on integer bounds.
    let p = Dist::from_model(
        &Distribution::Poisson { rate: 3.0.into() },
        Some(&Bounds {
            min: Some(2.0),
            max: Some(4.0),
        }),
    )
    .unwrap();
    let vals: std::collections::BTreeSet<i64> =
        (1..1000).map(|i| p.ppf(i as f64 / 1000.0) as i64).collect();
    assert_eq!(vals.into_iter().collect::<Vec<_>>(), vec![2, 3, 4]);

    let empty = Dist::from_model(
        &normal(0.0, 1.0),
        Some(&Bounds {
            min: Some(50.0),
            max: Some(60.0),
        }),
    );
    assert!(matches!(empty, Err(DistError::EmptyTruncation { .. })));
}

#[test]
fn custom_mixes_values_and_ranges() {
    let d = Distribution::Custom {
        entries: vec![
            CustomEntry::Value {
                value: 1.0,
                weight: 1.0,
            },
            CustomEntry::Range {
                min: 2.0,
                max: 4.0,
                weight: 1.0,
                step: None,
            },
            CustomEntry::Range {
                min: 10.0,
                max: 12.0,
                weight: 2.0,
                step: Some(1.0),
            },
        ],
    };
    let c = Dist::from_model(&d, None).unwrap();
    assert_eq!(c.ppf(0.1), 1.0);
    assert!((c.ppf(0.375) - 3.0).abs() < 1e-12);
    for u in [0.51, 0.7, 0.99] {
        assert!([10.0, 11.0, 12.0].contains(&c.ppf(u)));
    }
    // mean = 0.25·1 + 0.25·3 + 0.5·11 = 6.5
    assert!((c.mean() - 6.5).abs() < 1e-12);
    assert!((c.cdf(3.0) - 0.375).abs() < 1e-12);
}

#[test]
fn metalog_via_model() {
    let d = Distribution::Metalog {
        quantiles: vec![(0.1, 0.02), (0.5, 0.05), (0.9, 0.12)],
        lower: Some(0.0),
        upper: None,
        terms: None,
    };
    let m = Dist::from_model(&d, None).unwrap();
    assert!((m.ppf(0.5) - 0.05).abs() < 1e-9);
    assert!(m.mean() > 0.05); // right-skewed
}

#[test]
fn expression_params_must_be_resolved() {
    let d = Distribution::Normal {
        mean: Param::Expr("base * 2".into()),
        sd: 1.0.into(),
    };
    assert!(matches!(
        Dist::from_model(&d, None),
        Err(DistError::Unresolved { field: "mean", .. })
    ));
    let resolved = Dist::with_params(&d, &[10.0, 1.0], None).unwrap();
    assert!((resolved.ppf(0.5) - 10.0).abs() < 1e-12);
}

#[test]
fn invalid_params_are_errors_not_panics() {
    for d in [
        normal(0.0, -1.0),
        Distribution::Binomial {
            p: 0.5.into(),
            trials: 2.5.into(),
        },
        Distribution::Triangular {
            min: 3.0.into(),
            mode: 1.0.into(),
            max: 2.0.into(),
        },
        Distribution::Gamma {
            shape: (-1.0).into(),
            scale: 1.0.into(),
            location: 0.0.into(),
        },
    ] {
        assert!(Dist::from_model(&d, None).is_err(), "{}", d.kind());
    }
}
