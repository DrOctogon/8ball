//! Generic URL source: CSV and JSON parsing on recorded files, and a fetch from a loopback
//! server (http:// is allowed only for localhost).

use std::io::{Read, Write};
use std::net::TcpListener;

use eightball_connectors::{
    Request, UrlFormat, fetch, parse_url_csv, parse_url_json, snapshot_meta,
};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn csv_columns_by_header_name() {
    let f = parse_url_csv(
        "year",
        "emissions_total_per_capita",
        &fixture("url-owid.csv"),
    )
    .unwrap();
    assert_eq!(f.labels, ["2020", "2021", "2022", "2023", "2024"]);
    assert_eq!(f.values[0], Some(4.84416));
    assert_eq!(f.name, "emissions_total_per_capita");
    let e = parse_url_csv("Year", "x", &fixture("url-owid.csv"))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("no column 'Year' (columns: entity, code, year, emissions_total_per_capita)"),
        "{e}"
    );
    // Non-numeric values are missing; non-ISO times are refused (they would sort wrongly).
    let f = parse_url_csv("d", "v", "\u{feff}d,v\n2024-01-02,n/a\n2024-01-01,1.5\n").unwrap();
    assert_eq!(f.labels, ["2024-01-01", "2024-01-02"]);
    assert_eq!(f.values, [Some(1.5), None]);
    let e = parse_url_csv("Date", "v", "Date,v\n11/09/2026,4.3\n")
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("'11/09/2026' in 'Date' is not an ISO date"),
        "{e}"
    );
}

#[test]
fn json_items_by_path_with_numeric_strings() {
    let f = parse_url_json(
        None,
        "date",
        "new_york_state_average_gal",
        &fixture("url-ny-gas.json"),
    )
    .unwrap();
    assert_eq!(f.labels.len(), 4);
    assert_eq!(f.labels[0], "2017-01-02T00:00:00.000");
    assert_eq!(f.values[..2], [Some(2.52), Some(2.54)]);
    let body = r#"{"data":{"items":[{"t":2024,"v":1},{"t":2023,"v":"2.5"},{"t":2022,"v":null},{"t":2021,"v":true}]}}"#;
    let f = parse_url_json(Some("data.items[*]"), "t", "v", body).unwrap();
    assert_eq!(f.labels, ["2021", "2022", "2023", "2024"]);
    assert_eq!(f.values, [None, None, Some(2.5), Some(1.0)]);
    let e = parse_url_json(Some("data.items"), "time", "v", body)
        .unwrap_err()
        .to_string();
    assert!(e.contains("item 0 has no 'time' field"), "{e}");
}

#[test]
fn fetch_from_localhost_and_attribution_names_the_url() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://{}/co2.csv?country=GBR",
        listener.local_addr().unwrap()
    );
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut head = Vec::new();
        let mut buf = [0u8; 1024];
        while !head.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = socket.read(&mut buf).unwrap();
            assert!(n > 0);
            head.extend_from_slice(&buf[..n]);
        }
        let body = fixture("url-owid.csv");
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });
    let req = Request::Url {
        url: url.clone(),
        format: UrlFormat::Csv,
        json_path: None,
        time: "year".into(),
        value: "emissions_total_per_capita".into(),
    };
    let f = fetch(&req).unwrap();
    server.join().unwrap();
    assert_eq!(f.values.len(), 5);
    assert_eq!(f.url, url);
    assert_eq!(
        f.description,
        format!("emissions_total_per_capita from {url}")
    );
    let entry: eightball_model::DataSource = serde_json::from_value(serde_json::json!({
        "source": "co2.csv", "fetch": serde_json::to_value(&req).unwrap()
    }))
    .unwrap();
    let meta = snapshot_meta(&req, &f, &entry, f.to_csv().as_bytes(), 0);
    assert_eq!(
        meta.attribution,
        format!("Data from {url} (check the publisher's terms)")
    );
    assert_eq!(meta.cadence_days, None);
}

#[test]
fn credentials_and_plain_http_are_refused_before_any_request() {
    for url in [
        "http://example.org/x.csv",
        "https://example.org/x.csv?token=SECRET1",
        "https://me:SECRET1@example.org/x.csv",
    ] {
        let e = fetch(&Request::Url {
            url: url.into(),
            format: UrlFormat::Csv,
            json_path: None,
            time: "t".into(),
            value: "v".into(),
        })
        .unwrap_err()
        .to_string();
        assert!(!e.contains("SECRET1") && e.contains("URL source"), "{e}");
    }
    let req: Request = serde_json::from_str(
        r#"{"source":"url","url":"https://example.org/x.json","format":"json","json_path":"data.items[*]","time":"date","value":"v"}"#,
    )
    .unwrap();
    assert!(matches!(
        req,
        Request::Url {
            format: UrlFormat::Json,
            ..
        }
    ));
}

#[test]
#[ignore = "live: ourworldindata.org and data.ny.gov (the docs' worked examples)"]
fn live_url_examples() {
    let f = fetch(&Request::Url {
        url: "https://ourworldindata.org/grapher/co2-emissions-per-capita.csv?v=1&csvType=filtered&useColumnShortNames=true&country=~GBR".into(),
        format: UrlFormat::Csv,
        json_path: None,
        time: "year".into(),
        value: "emissions_total_per_capita".into(),
    })
    .unwrap();
    assert!(f.labels.len() > 100, "{}", f.labels.len());
    let f = fetch(&Request::Url {
        url: "https://data.ny.gov/resource/nqur-w4p7.csv?$select=date,new_york_state_average_gal&$order=date&$limit=5000".into(),
        format: UrlFormat::Csv,
        json_path: None,
        time: "date".into(),
        value: "new_york_state_average_gal".into(),
    })
    .unwrap();
    assert!(f.labels.len() > 400, "{}", f.labels.len());
    assert!(f.labels[0].starts_with("2017-01-02"));
}
