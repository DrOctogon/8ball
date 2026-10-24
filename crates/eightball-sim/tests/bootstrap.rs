use eightball_model::io;
use eightball_sim::{
    RunOptions,
    bootstrap::{Method, bootstrap},
};

#[test]
fn bootstrap_standard_error_of_the_mean_matches_theory() {
    // Mean of N(100, 20) over 2,000 trials: standard error 20/√2000 ≈ 0.447.
    let m = io::from_yaml_str("schema: 8ball/v0\nname: b\nassumptions:\n  x: { dist: { type: normal, mean: 100, sd: 20 } }\noutputs:\n  x: {}\n").unwrap();
    let o = RunOptions {
        trials: Some(2000),
        seed: Some(4),
        ..Default::default()
    };
    for method in [Method::Resample, Method::MultiSim] {
        let r = bootstrap(&m, &o, "x", method, 300, 0.95).unwrap();
        let mean = &r.stats[0];
        assert_eq!(mean.stat, "mean");
        assert!(
            (mean.std_error - 0.447).abs() < 0.07,
            "{method:?}: {}",
            mean.std_error
        );
        assert!(
            mean.lower < 100.5 && mean.upper > 99.5 && mean.lower < mean.upper,
            "{mean:?}"
        );
        let sd = r.stats.iter().find(|s| s.stat == "std").unwrap();
        assert!(
            (sd.std_error - 20.0 / (2.0f64 * 2000.0).sqrt()).abs() < 0.1,
            "{}",
            sd.std_error
        );
    }
    assert!(bootstrap(&m, &o, "nope", Method::Resample, 100, 0.95).is_err());
}
