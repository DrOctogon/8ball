use eightball_forecast::intermittent::{DemandClass, classify};
use eightball_forecast::methods::{self, Params, Spec};
use eightball_forecast::{ErrorMeasure, Method, Options, Validation, forecast};

fn spec(method: Method, alpha: f64, beta: Option<f64>) -> Spec {
    Spec {
        method,
        params: Params {
            alpha: Some(alpha),
            beta,
            ..Params::default()
        },
        period: 1,
    }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-12, "{a} != {b}");
}

const Y: [f64; 7] = [0.0, 3.0, 0.0, 0.0, 5.0, 0.0, 2.0];

#[test]
fn croston_sba_tsb_match_hand_computed_recursions() {
    // Initial state at the first demand (t = 1): size 3, interval 2, probability 1/2.
    let (fitted, fc) = methods::run(&spec(Method::Croston, 0.5, None), &Y, 2);
    assert!(fitted[..2].iter().all(|v| v.is_nan()));
    for (got, want) in fitted[2..].iter().zip([1.5, 1.5, 1.5, 1.6, 1.6]) {
        close(*got, want);
    }
    // After the demand of 2 at q = 2: z = 3, p = 2.25.
    close(fc[0], 3.0 / 2.25);
    close(fc[1], 3.0 / 2.25);
    let (_, sba) = methods::run(&spec(Method::Sba, 0.5, None), &Y, 1);
    close(sba[0], 0.75 * 3.0 / 2.25);
    let (fitted, tsb) = methods::run(&spec(Method::Tsb, 0.5, Some(0.5)), &Y, 1);
    for (got, want) in fitted[2..].iter().zip([1.5, 0.75, 0.375, 2.25, 1.125]) {
        close(*got, want);
    }
    close(tsb[0], 0.640625 * 3.0);
}

#[test]
fn syntetos_boylan_classes() {
    let smooth = [10.0, 12.0, 11.0, 9.0, 10.0, 11.0];
    assert_eq!(classify(&smooth).unwrap().class, DemandClass::Smooth);
    let erratic = [1.0, 30.0, 2.0, 25.0, 1.0, 40.0];
    assert_eq!(classify(&erratic).unwrap().class, DemandClass::Erratic);
    let intermittent = [0.0, 5.0, 0.0, 0.0, 6.0, 0.0, 5.0, 0.0];
    let p = classify(&intermittent).unwrap();
    assert_eq!(p.class, DemandClass::Intermittent);
    close(p.adi, 8.0 / 3.0);
    let lumpy = [0.0, 1.0, 0.0, 0.0, 30.0, 0.0, 2.0, 0.0];
    assert_eq!(classify(&lumpy).unwrap().class, DemandClass::Lumpy);
    assert!(classify(&[1.0, -1.0, 2.0]).is_none());
}

#[test]
fn intermittent_paths_keep_zero_periods_and_match_the_mean() {
    let s = spec(Method::Croston, 0.5, None); // interval converged to 3
    let y: Vec<f64> = (0..60)
        .map(|t| if t % 3 == 0 { 6.0 } else { 0.0 })
        .collect();
    let point = methods::run(&s, &y, 1).1[0];
    let paths = methods::paths(&s, &y, 1, 20_000, 7);
    let zeros = paths.iter().filter(|p| p[0] == 0.0).count() as f64 / paths.len() as f64;
    assert!((zeros - 2.0 / 3.0).abs() < 0.03, "zero share {zeros}");
    let mean = paths.iter().map(|p| p[0]).sum::<f64>() / paths.len() as f64;
    assert!((mean - point).abs() < 0.05 * point, "{mean} vs {point}");
    assert!(paths.iter().flatten().all(|v| *v >= 0.0));
}

fn spare_parts() -> Vec<Option<f64>> {
    let csv = include_str!("../../../templates/data/spare-parts.csv");
    csv.lines()
        .skip(1)
        .map(|l| l.split(',').nth(1).unwrap().parse().ok())
        .collect()
}

/// ADR-0012 exit check on the shipped spare-parts data: rolling-window MASE, refit at each origin.
#[test]
fn shipped_spare_parts_series_is_lumpy_and_an_intermittent_method_beats_ses_on_mase() {
    let y = spare_parts();
    let f = forecast(
        &y,
        &Options {
            horizon: 3,
            measure: ErrorMeasure::Mase,
            validation: Validation::RollingWindows {
                backtest_length: 36,
                stride: 1,
            },
            methods: Some(vec![
                Method::SingleExponentialSmoothing,
                Method::Croston,
                Method::Sba,
                Method::Tsb,
            ]),
            period: Some(1),
            paths: 0,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(f.demand.as_ref().unwrap().class, DemandClass::Lumpy);
    let bt = f.backtest.unwrap();
    let mase = |m: Method| {
        bt.methods
            .iter()
            .find(|r| r.method == m)
            .unwrap()
            .aggregate
            .mase
    };
    let ses = mase(Method::SingleExponentialSmoothing);
    let best = [Method::Croston, Method::Sba, Method::Tsb]
        .into_iter()
        .map(mase)
        .fold(f64::INFINITY, f64::min);
    eprintln!("SES {ses} best intermittent {best}");
    assert!(best < ses, "intermittent MASE {best} vs SES {ses}");
}

#[test]
fn intermittent_methods_join_default_candidates_only_for_intermittent_series() {
    let y = spare_parts();
    let f = forecast(
        &y,
        &Options {
            horizon: 3,
            paths: 0,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(f.ranking.iter().any(|r| r.method == Method::Sba));
    let smooth: Vec<Option<f64>> = (0..40).map(|t| Some(100.0 + (t % 5) as f64)).collect();
    let f = forecast(
        &smooth,
        &Options {
            horizon: 3,
            paths: 0,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(f.ranking.iter().all(|r| !r.method.is_intermittent()));
}

#[test]
fn abc_xyz_classes_by_value_share_and_variability() {
    use eightball_forecast::classify::{Cutoffs, abc_xyz};
    let item = |id: &str, v: &[f64]| (id.to_string(), v.iter().map(|x| Some(*x)).collect());
    let items = vec![
        item("steady", &[70.0, 70.0, 70.0, 70.0]), // 70% share, 0% before → A; CV 0 → X
        item("mid", &[10.0, 30.0, 10.0, 30.0]),    // 20%, 70% before → A; CV 0.5 → X
        item("lumpy", &[0.0, 0.0, 30.0, 0.0]),     // 7.5%, 90% before → B; CV √3 → Z
        item("tail", &[2.0, 3.0, 2.0, 3.0]),       // 2.5%, 97.5% before → C; CV 0.2 → X
    ];
    let r = abc_xyz(&items, Cutoffs::default()).unwrap();
    let got: Vec<(&str, char, char)> = r.iter().map(|c| (c.id.as_str(), c.abc, c.xyz)).collect();
    assert_eq!(
        got,
        [
            ("steady", 'A', 'X'),
            ("mid", 'A', 'X'),
            ("lumpy", 'B', 'Z'),
            ("tail", 'C', 'X')
        ]
    );
    assert!((r[3].cumulative_share - 1.0).abs() < 1e-12);
    assert!(
        r[2].demand.is_none(),
        "one non-zero demand is not enough to classify"
    );
    assert!(
        abc_xyz(
            &items,
            Cutoffs {
                a: 0.9,
                b: 0.8,
                ..Cutoffs::default()
            }
        )
        .is_err()
    );
}
