//! Numerical oracles for the pinned Chronos ONNX exports.

use eightball_tsfm::ChronosModel;

/// Upstream export oracle: TSFM-ai/chronos-bolt-tiny-onnx-browser/reference-cases.json.
#[test]
#[ignore = "downloads ~35 MB; run for release validation"]
fn seasonal_case_matches_export_reference() {
    let input: Vec<f64> = (0..512)
        .map(|t| 100.0 + 0.1 * f64::from(t) + 10.0 * (f64::from(t) / 8.0).sin())
        .collect();
    let expected = [
        161.18226623535156,
        161.25201416015625,
        161.3186492919922,
        161.34104919433594,
        161.21331787109375,
        161.01116943359375,
        160.881591796875,
        160.59097290039062,
        160.02145385742188,
        159.31321716308594,
        158.4408721923828,
        157.70787048339844,
    ];
    let forecast = eightball_tsfm::forecast(
        ChronosModel::ChronosBoltTiny,
        &input,
        &[],
        expected.len(),
        10,
        1,
    )
    .unwrap();
    for (actual, expected) in forecast.median.iter().zip(expected) {
        assert!((actual - expected).abs() < 5e-5, "{actual} != {expected}");
    }
}

/// chronos-forecasting `predict_quantiles` at the pinned revision (oracles/gen_chronos_bolt_small.py).
/// Skips unless `8ball models install chronos-bolt-small` has been run.
#[test]
fn small_matches_chronos_forecasting() {
    if !eightball_tsfm::installed(ChronosModel::ChronosBoltSmall) {
        eprintln!("skipped: chronos-bolt-small is not installed");
        return;
    }
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../oracles/fixtures/chronos_bolt_small.json"
    ))
    .unwrap();
    let horizon = fixture["horizon"].as_u64().unwrap() as usize;
    for (name, case) in fixture["cases"].as_object().unwrap() {
        let input: Vec<f64> = case["input"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap_or(f64::NAN))
            .collect();
        let observed: Vec<f64> = input.iter().copied().filter(|v| v.is_finite()).collect();
        let mean = observed.iter().sum::<f64>() / observed.len() as f64;
        let sd = (observed.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / observed.len() as f64)
            .sqrt();
        let forecast =
            eightball_tsfm::forecast(ChronosModel::ChronosBoltSmall, &input, &[], horizon, 10, 1)
                .unwrap();
        let mut worst = 0.0_f64;
        for (row, expected) in forecast
            .quantiles
            .iter()
            .zip(case["quantiles"].as_array().unwrap())
        {
            for (actual, expected) in row.iter().zip(expected.as_array().unwrap()) {
                worst = worst.max((actual - expected.as_f64().unwrap()).abs() / sd);
            }
        }
        eprintln!("{name}: max |8ball - upstream| / sd = {worst:.2e}");
        assert!(worst < 5e-5, "{name}: {worst:.2e} x SD");
    }
}

fn numbers(value: &serde_json::Value) -> Vec<f64> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap_or(f64::NAN))
        .collect()
}

/// chronos-forecasting `Chronos2Pipeline.predict_quantiles` at the pinned revision, with and
/// without known-future covariates (oracles/gen_chronos2_small.py).
/// Skips unless `8ball models install chronos-2-small` has been run.
#[test]
fn chronos2_small_matches_chronos_forecasting() {
    if !eightball_tsfm::installed(ChronosModel::Chronos2Small) {
        eprintln!("skipped: chronos-2-small is not installed");
        return;
    }
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../oracles/fixtures/chronos2_small.json"
    ))
    .unwrap();
    let horizon = fixture["horizon"].as_u64().unwrap() as usize;
    for (name, case) in fixture["cases"].as_object().unwrap() {
        let input = numbers(&case["input"]);
        // the oracle's order (sorted by name; serde_json preserves file order here)
        let covariates: Vec<Vec<f64>> = case["covariates"]
            .as_object()
            .unwrap()
            .values()
            .map(numbers)
            .collect();
        let observed: Vec<f64> = input.iter().copied().filter(|v| v.is_finite()).collect();
        let mean = observed.iter().sum::<f64>() / observed.len() as f64;
        let sd = (observed.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / observed.len() as f64)
            .sqrt();
        let forecast = eightball_tsfm::forecast(
            ChronosModel::Chronos2Small,
            &input,
            &covariates,
            horizon,
            10,
            1,
        )
        .unwrap();
        let mut worst = 0.0_f64;
        for (row, expected) in forecast
            .quantiles
            .iter()
            .zip(case["quantiles"].as_array().unwrap())
        {
            for (actual, expected) in row.iter().zip(expected.as_array().unwrap()) {
                worst = worst.max((actual - expected.as_f64().unwrap()).abs() / sd);
            }
        }
        eprintln!("{name}: max |8ball - upstream| / sd = {worst:.2e}");
        assert!(worst < 1e-4, "{name}: {worst:.2e} x SD");
    }
}
