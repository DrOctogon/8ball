//! BLS parsing on a recorded response.

use eightball_connectors::{Request, fetch, parse_bls};

#[test]
fn bls_monthly_cpi() {
    let body = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/bls.json"
    ))
    .unwrap();
    let f = parse_bls("CUUR0000SA0", &body).unwrap();
    assert_eq!(f.labels.len(), 12);
    assert_eq!(f.labels[0], "2024-01-01");
    assert_eq!(f.labels[11], "2024-12-01");
    assert_eq!(f.values[0], Some(308.417));
    assert_eq!(f.name, "CUUR0000SA0");
}

#[test]
fn bls_annual_averages_missing_values_and_errors() {
    let body = r#"{"status":"REQUEST_SUCCEEDED","message":[],"Results":{"series":[{"seriesID":"X","data":[
      {"year":"2023","period":"M13","value":"304.702"},
      {"year":"2023","period":"M02","value":"-"},
      {"year":"2023","period":"M01","value":"299.170"}]}]}}"#;
    let f = parse_bls("X", body).unwrap();
    assert_eq!(f.labels, ["2023-01-01", "2023-02-01"]);
    assert_eq!(f.values, [Some(299.17), None]);
    let refused = r#"{"status":"REQUEST_NOT_PROCESSED","responseTime":0,"message":["Request could not be serviced, as the daily threshold for total number of requests allocated to the user has been reached."],"Results":{}}"#;
    let e = parse_bls("X", refused).unwrap_err().to_string();
    assert!(
        e.contains("REQUEST_NOT_PROCESSED") && e.contains("daily threshold"),
        "{e}"
    );
    let unknown = r#"{"status":"REQUEST_SUCCEEDED","message":["Invalid Series for Series NOPE123"],"Results":{"series":[{"seriesID":"NOPE123","data":[]}]}}"#;
    let e = parse_bls("NOPE123", unknown).unwrap_err().to_string();
    assert!(e.contains("Invalid Series"), "{e}");
}

#[test]
fn bls_request_json() {
    let req: Request =
        serde_json::from_str(r#"{"source":"bls","series":"CUUR0000SA0","start_year":2000}"#)
            .unwrap();
    assert_eq!(
        req,
        Request::Bls {
            series: "CUUR0000SA0".into(),
            start_year: Some(2000),
            end_year: None,
        }
    );
}

#[test]
#[ignore = "live: api.bls.gov (keyless limit 25 requests a day)"]
fn live_bls_chunks_long_ranges() {
    let f = fetch(&Request::Bls {
        series: "CUUR0000SA0".into(),
        start_year: Some(2000),
        end_year: Some(2024),
    })
    .unwrap();
    assert_eq!(f.labels.len(), 25 * 12);
    assert_eq!(f.labels[0], "2000-01-01");
    assert_eq!(f.labels.last().unwrap(), "2024-12-01");
    assert!(f.values.iter().all(Option::is_some));
}
