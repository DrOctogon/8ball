//! NASA POWER parsing on recorded daily and monthly responses.

use eightball_connectors::{PowerTemporal, Request, fetch, parse_nasa_power};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn daily_fill_values_are_missing() {
    let f = parse_nasa_power(
        "T2M",
        PowerTemporal::Daily,
        &fixture("nasa-power-daily.json"),
    )
    .unwrap();
    assert_eq!(
        f.labels,
        [
            "2026-11-28",
            "2026-11-29",
            "2026-11-30",
            "2026-12-01",
            "2026-12-02"
        ]
    );
    assert_eq!(f.values, [Some(6.12), Some(8.1), Some(10.12), None, None]);
    assert_eq!(f.units.as_deref(), Some("C"));
    assert_eq!(f.frequency.as_deref(), Some("daily"));
    assert_eq!(
        f.description,
        "Temperature at 2 Meters at 51.51,-0.13 (NASA POWER daily)"
    );
}

#[test]
fn monthly_drops_the_annual_mean() {
    let f = parse_nasa_power(
        "T2M",
        PowerTemporal::Monthly,
        &fixture("nasa-power-monthly.json"),
    )
    .unwrap();
    assert_eq!(f.labels.len(), 12);
    assert_eq!(f.labels[0], "2023-01-01");
    assert_eq!(f.labels[11], "2023-12-01");
    assert_eq!(f.values[0], Some(4.41));
}

#[test]
fn errors_and_request_defaults() {
    let e = parse_nasa_power(
        "BOGUS",
        PowerTemporal::Daily,
        r#"{"header":"The POWER Daily API failed","messages":["One of your parameters is incorrect: BOGUS."]}"#,
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("incorrect: BOGUS"), "{e}");
    let req: Request = serde_json::from_str(
        r#"{"source":"nasa_power","lat":51.5,"lon":-0.1,"parameter":"T2M","start":"2024-01-01","end":"2024-01-31"}"#,
    )
    .unwrap();
    assert!(matches!(
        req,
        Request::NasaPower {
            temporal: PowerTemporal::Daily,
            ..
        }
    ));
    let e = fetch(&Request::NasaPower {
        lat: 0.0,
        lon: 0.0,
        parameter: "T2M".into(),
        start: "2024-02-30".into(),
        end: "2024-03-01".into(),
        temporal: PowerTemporal::Daily,
    })
    .unwrap_err()
    .to_string();
    assert!(e.contains("not a YYYY-MM-DD date"), "{e}");
}

#[test]
#[ignore = "live: power.larc.nasa.gov"]
fn live_nasa_power() {
    let f = fetch(&Request::NasaPower {
        lat: 51.51,
        lon: -0.13,
        parameter: "T2M".into(),
        start: "2024-01-01".into(),
        end: "2024-01-31".into(),
        temporal: PowerTemporal::Daily,
    })
    .unwrap();
    assert_eq!(f.labels.len(), 31);
    assert!(f.values.iter().all(Option::is_some));
    let m = fetch(&Request::NasaPower {
        lat: 51.51,
        lon: -0.13,
        parameter: "T2M".into(),
        start: "2022-01-01".into(),
        end: "2023-12-31".into(),
        temporal: PowerTemporal::Monthly,
    })
    .unwrap();
    assert_eq!(m.labels.len(), 24);
}
