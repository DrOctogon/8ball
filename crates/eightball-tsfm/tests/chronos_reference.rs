//! Upstream export oracle: TSFM-ai/chronos-bolt-tiny-onnx-browser/reference-cases.json.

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
    let forecast = eightball_tsfm::forecast(&input, expected.len(), 10, 1).unwrap();
    for (actual, expected) in forecast.median.iter().zip(expected) {
        assert!((actual - expected).abs() < 5e-5, "{actual} != {expected}");
    }
}
