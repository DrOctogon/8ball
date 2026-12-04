//! EIA API v2 parsing on recorded pages (two pages; several series per period).

use eightball_connectors::{Request, eia_fetched, fetch, parse_eia_page};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

const ROUTE: &str = "electricity/retail-sales";

fn co_res() -> Vec<(String, String)> {
    vec![
        ("stateid".into(), "CO".into()),
        ("sectorid".into(), "RES".into()),
    ]
}

#[test]
fn two_pages_combine_with_units() {
    let p1 = parse_eia_page(&fixture("eia-page1.json")).unwrap();
    let p2 = parse_eia_page(&fixture("eia-page2.json")).unwrap();
    assert_eq!((p1.total, p1.rows.len()), (3, 2));
    assert_eq!((p2.total, p2.rows.len()), (3, 1));
    let rows: Vec<_> = p1.rows.into_iter().chain(p2.rows).collect();
    let f = eia_fetched(ROUTE, "monthly", &co_res(), "price", &rows).unwrap();
    assert_eq!(f.labels, ["2024-01-01", "2024-02-01", "2024-03-01"]);
    assert_eq!(f.values, [Some(14.22), Some(14.48), Some(14.41)]);
    assert_eq!(f.units.as_deref(), Some("cents per kilowatt-hour"));
    assert_eq!(f.frequency.as_deref(), Some("monthly"));
    assert_eq!(
        f.description,
        "EIA electricity/retail-sales price (stateid=CO, sectorid=RES)"
    );
}

#[test]
fn several_series_per_period_list_the_facets() {
    let page = parse_eia_page(&fixture("eia-multi.json")).unwrap();
    let facets = vec![("stateid".to_string(), "CO".to_string())];
    let e = eia_fetched(ROUTE, "monthly", &facets, "price", &page.rows)
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("6 series per period")
            && e.contains("sectorid=ALL; sectorid=COM")
            && e.contains("add facets"),
        "{e}"
    );
    assert!(!e.contains("sectorName"), "{e}");
}

#[test]
fn api_errors_and_hourly_periods() {
    let e = parse_eia_page(
        r#"{"error":{"code":"API_KEY_INVALID","message":"An invalid api_key was supplied."}}"#,
    )
    .err()
    .unwrap()
    .to_string();
    assert!(e.contains("invalid api_key"), "{e}");
    let page = parse_eia_page(
        r#"{"response":{"total":2,"data":[{"period":"2024-03-01T05","respondent":"CISO","value":21000,"value-units":"megawatthours"},{"period":"2024-03-01T06","respondent":"CISO","value":null}]}}"#,
    )
    .unwrap();
    let f = eia_fetched(
        "electricity/rto/region-data",
        "hourly",
        &[],
        "value",
        &page.rows,
    )
    .unwrap();
    assert_eq!(f.labels, ["2024-03-01T05", "2024-03-01T06"]);
    assert_eq!(f.values, [Some(21000.0), None]);
    assert_eq!(f.units.as_deref(), Some("megawatthours"));
}

#[test]
fn facets_as_map_or_list_and_default_column() {
    let from_map: Request = serde_json::from_str(
        r#"{"source":"eia","route":"electricity/retail-sales","frequency":"monthly","facets":{"stateid":"CO"}}"#,
    )
    .unwrap();
    let from_list: Request = serde_json::from_str(
        r#"{"source":"eia","route":"electricity/retail-sales","frequency":"monthly","facets":[["stateid","CO"]]}"#,
    )
    .unwrap();
    assert_eq!(from_map, from_list);
    let Request::Eia {
        facets,
        data_column,
        ..
    } = &from_map
    else {
        panic!()
    };
    assert_eq!(facets, &[("stateid".to_string(), "CO".to_string())]);
    assert_eq!(data_column, "value");
    // Round trip through snapshot metadata.
    let back: Request = serde_json::from_value(serde_json::to_value(&from_map).unwrap()).unwrap();
    assert_eq!(back, from_map);
}

#[test]
fn a_missing_key_names_the_signup_page() {
    // Skip when a key is set or the keychain cannot be read (e.g. Linux CI without DBus).
    if !matches!(eightball_secrets::get("EIA_API_KEY"), Ok(None)) {
        return;
    }
    let e = fetch(&Request::Eia {
        route: ROUTE.into(),
        frequency: "monthly".into(),
        facets: co_res(),
        data_column: "price".into(),
        start: None,
        end: None,
    })
    .unwrap_err()
    .to_string();
    assert!(
        e.contains("EIA_API_KEY") && e.contains("https://www.eia.gov/opendata/register.php"),
        "{e}"
    );
}

#[test]
#[ignore = "live: api.eia.gov (needs EIA_API_KEY)"]
fn live_eia() {
    let f = fetch(&Request::Eia {
        route: ROUTE.into(),
        frequency: "monthly".into(),
        facets: co_res(),
        data_column: "price".into(),
        start: Some("2020-01".into()),
        end: Some("2023-12".into()),
    })
    .unwrap();
    assert_eq!(f.labels.len(), 48);
    assert_eq!(f.labels[0], "2020-01-01");
    let e = fetch(&Request::Eia {
        route: ROUTE.into(),
        frequency: "monthly".into(),
        facets: vec![("stateid".into(), "CO".into())],
        data_column: "price".into(),
        start: Some("2024-01".into()),
        end: Some("2024-01".into()),
    })
    .unwrap_err()
    .to_string();
    assert!(e.contains("series per period"), "{e}");
}
