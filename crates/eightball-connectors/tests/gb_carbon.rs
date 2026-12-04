//! GB carbon intensity daily means on a recorded response (today's half hours have no
//! actual yet, so they fall back to the forecast).

use eightball_connectors::{Request, fetch, parse_gb_carbon};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn daily_mean_falls_back_to_forecast_and_counts_it() {
    let body = fixture("gb-carbon.json");
    let f = parse_gb_carbon("2026-12-03", "2026-12-04", &[&body]).unwrap();
    // The 2026-12-02 23:30 half hour that opens the response is outside the range.
    assert_eq!(f.labels, ["2026-12-03", "2026-12-04"]);
    let means: Vec<f64> = f.values.iter().map(|v| v.unwrap()).collect();
    assert!(
        (means[0] - 238.104_166_666_666_66).abs() < 1e-9,
        "{means:?}"
    );
    assert!(
        (means[1] - 211.645_833_333_333_34).abs() < 1e-9,
        "{means:?}"
    );
    assert_eq!(f.units.as_deref(), Some("gCO2/kWh"));
    assert!(
        f.description
            .ends_with("(46 of 96 half hours use the forecast: no actual yet)"),
        "{}",
        f.description
    );
    // The same response twice (overlapping chunks) counts each half hour once.
    let again = parse_gb_carbon("2026-12-03", "2026-12-04", &[&body, &body]).unwrap();
    assert_eq!(again.values, f.values);
}

#[test]
fn nulls_and_errors() {
    let body = r#"{"data":[
        {"from":"2024-01-01T00:00Z","to":"2024-01-01T00:30Z","intensity":{"forecast":100,"actual":null,"index":"low"}},
        {"from":"2024-01-01T00:30Z","to":"2024-01-01T01:00Z","intensity":{"forecast":null,"actual":null,"index":"low"}},
        {"from":"2024-01-02T00:00Z","to":"2024-01-02T00:30Z","intensity":{"forecast":null,"actual":null,"index":"low"}}]}"#;
    let f = parse_gb_carbon("2024-01-01", "2024-01-02", &[body]).unwrap();
    assert_eq!(f.values, [Some(100.0), None]);
    assert!(
        f.description.contains("1 of 1 half hours"),
        "{}",
        f.description
    );
    let e = parse_gb_carbon(
        "2024-01-01",
        "2024-02-01",
        &[r#"{"error": {"code": "400 Bad Request", "message": "The date range you have specified is greater than 31 days."}}"#],
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("greater than 31 days"), "{e}");
}

#[test]
#[ignore = "live: api.carbonintensity.org.uk"]
fn live_gb_carbon_chunks_a_month() {
    let f = fetch(&Request::GbCarbon {
        from: "2024-01-01".into(),
        to: "2024-01-31".into(),
    })
    .unwrap();
    assert_eq!(f.labels.len(), 31);
    assert_eq!(f.labels[0], "2024-01-01");
    assert!(f.values.iter().all(Option::is_some));
    assert!(!f.description.contains("forecast"), "{}", f.description);
}
