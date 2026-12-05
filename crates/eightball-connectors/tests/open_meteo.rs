//! Open-Meteo parsing on a recorded archive response.

use eightball_connectors::{OpenMeteoKind, Request, fetch, open_meteo_has_key, parse_open_meteo};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn archive_daily_with_units() {
    let f = parse_open_meteo(
        "temperature_2m_mean",
        OpenMeteoKind::Archive,
        51.51,
        -0.13,
        &fixture("open-meteo-archive.json"),
    )
    .unwrap();
    assert_eq!(f.labels.len(), 5);
    assert_eq!(f.labels[0], "2024-01-01");
    assert_eq!(f.values[1], Some(10.9));
    assert_eq!(f.units.as_deref(), Some("°C"));
    assert_eq!(
        f.description,
        "temperature_2m_mean at 51.51,-0.13 (Open-Meteo archive)"
    );
}

#[test]
fn nulls_are_missing_and_errors_explain() {
    let f = parse_open_meteo(
        "rain_sum",
        OpenMeteoKind::Forecast,
        0.0,
        0.0,
        r#"{"daily_units":{"rain_sum":"mm"},"daily":{"time":["2026-12-03","2026-12-04"],"rain_sum":[1.5,null]}}"#,
    )
    .unwrap();
    assert_eq!(f.values, [Some(1.5), None]);
    let e = parse_open_meteo(
        "bogus",
        OpenMeteoKind::Archive,
        0.0,
        0.0,
        r#"{"error":true,"reason":"Invalid value: Cannot initialize ForecastVariableDaily from invalid String value bogus"}"#,
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("invalid String value bogus"), "{e}");
    let req: Request = serde_json::from_str(
        r#"{"source":"open_meteo","lat":51.5,"lon":-0.1,"variable":"temperature_2m_mean","start":"2024-01-01","end":"2024-01-31"}"#,
    )
    .unwrap();
    assert!(matches!(
        req,
        Request::OpenMeteo {
            kind: OpenMeteoKind::Archive,
            ..
        }
    ));
}

#[test]
#[ignore = "live: archive-api.open-meteo.com and api.open-meteo.com (free tier)"]
fn live_open_meteo() {
    let f = fetch(&Request::OpenMeteo {
        lat: 51.51,
        lon: -0.13,
        variable: "temperature_2m_mean".into(),
        start: "2024-01-01".into(),
        end: "2024-01-31".into(),
        kind: OpenMeteoKind::Archive,
    })
    .unwrap();
    assert_eq!(f.labels.len(), 31);
    // With OPEN_METEO_API_KEY (CI job sources-live) the customer endpoint; the key is never shown.
    let host = if open_meteo_has_key() {
        "customer-archive-api"
    } else {
        "archive-api"
    };
    assert!(
        f.url
            .starts_with(&format!("https://{host}.open-meteo.com/")),
        "{}",
        f.url
    );
    assert!(!f.url.contains("apikey"), "{}", f.url);
    let today = std::process::Command::new("date")
        .args(["-u", "+%Y-%m-%d"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap();
    let f = fetch(&Request::OpenMeteo {
        lat: 51.51,
        lon: -0.13,
        variable: "temperature_2m_max".into(),
        start: today.clone(),
        end: today,
        kind: OpenMeteoKind::Forecast,
    })
    .unwrap();
    assert_eq!(f.values.len(), 1);
}
