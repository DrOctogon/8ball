//! `Options::chronos_model` routes `Method::ChronosBolt` to the requested foundation model.

use eightball_forecast::{ChronosModel, Method, Options, forecast};

#[test]
fn chronos_model_option_selects_small() {
    if !eightball_tsfm::installed(ChronosModel::ChronosBoltSmall) {
        eprintln!("skipped: chronos-bolt-small is not installed");
        return;
    }
    let y: Vec<Option<f64>> = (0..48)
        .map(|t| Some(100.0 + 5.0 * (f64::from(t) / 2.0).sin()))
        .collect();
    let opts = Options {
        horizon: 6,
        methods: Some(vec![Method::ChronosBolt]),
        chronos_model: ChronosModel::ChronosBoltSmall,
        paths: 10,
        ..Options::default()
    };
    let f = forecast(&y, &opts).unwrap();
    assert_eq!(f.best.label, "Chronos-Bolt Small");
    assert!(
        f.notes
            .iter()
            .any(|n| n.contains("amazon/chronos-bolt-small"))
    );
    assert_eq!(f.forecast.len(), 6);
}
