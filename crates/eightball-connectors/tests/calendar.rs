//! FX (Frankfurter), holiday calendars (Nager.Date, gov.uk) and ALFRED vintages on recorded
//! responses; live tests run by hand with `--ignored`.

use eightball_connectors::{
    HolidayProvider, Request, fetch, holidays_fetched, parse_alfred_csv, parse_frankfurter,
    parse_govuk, parse_nager,
};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .unwrap()
}

#[test]
fn frankfurter_business_day_rates() {
    let f = parse_frankfurter("eur", "usd", &fixture("frankfurter.json")).unwrap();
    // Frankfurter starts at the last business day on or before `from` (2024-01-01).
    assert_eq!(f.labels[0], "2023-12-29");
    assert_eq!(f.labels[1], "2024-01-02");
    assert_eq!(f.labels.len(), 8, "weekends and holidays have no rate");
    assert_eq!(f.values[1], Some(1.0956));
    assert_eq!(f.name, "EUR_USD");
    assert_eq!(f.currency.as_deref(), Some("USD"));
    assert!(f.to_csv().starts_with("date,EUR_USD\n2023-12-29,1.105\n"));
    let e = parse_frankfurter("EUR", "XXX", r#"{"message":"not found"}"#)
        .unwrap_err()
        .to_string();
    assert!(e.contains("not found"), "{e}");
    let e = parse_frankfurter("EUR", "GBP", &fixture("frankfurter.json"))
        .unwrap_err()
        .to_string();
    assert!(e.contains("no EUR/GBP rates"), "{e}");
}

#[test]
fn nager_national_and_regional_holidays() {
    let body = fixture("nager-us-2024.json");
    let national = parse_nager(&body, "US", None).unwrap();
    assert_eq!(national.len(), 11, "global holidays only");
    assert!(national.iter().all(|(_, n)| n != "Lincoln's Birthday"));
    let ca = parse_nager(&body, "US", Some("CA")).unwrap();
    assert!(ca.contains(&("2024-02-12".into(), "Lincoln's Birthday".into())));
    assert_eq!(parse_nager(&body, "US", Some("us-ca")).unwrap(), ca);
    let f = holidays_fetched(HolidayProvider::Nager, "us", None, 2024, 2024, national).unwrap();
    assert_eq!(f.labels[0], "2024-01-01");
    assert_eq!(f.labels.len(), 11);
    assert!(f.values.iter().all(|v| *v == Some(1.0)));
    assert!(f.to_csv().starts_with("date,holiday\n2024-01-01,1\n"));
    assert!(f.description.contains("2024-12-25 Christmas Day"));
    // Two holidays on one date are one row with both names.
    let tx = parse_nager(&body, "US", Some("TX")).unwrap();
    let f = holidays_fetched(HolidayProvider::Nager, "US", Some("TX"), 2024, 2024, tx).unwrap();
    assert_eq!(f.labels.iter().filter(|d| *d == "2024-10-14").count(), 1);
    assert!(
        f.description
            .contains("2024-10-14 Columbus Day / Indigenous Peoples' Day"),
        "{}",
        f.description
    );
}

#[test]
fn govuk_divisions_and_years() {
    let body = fixture("govuk-bank-holidays.json");
    let ew = parse_govuk(&body, None, 2024, 2024).unwrap();
    assert_eq!(ew.len(), 8);
    let scot = parse_govuk(&body, Some("scotland"), 2024, 2024).unwrap();
    assert!(scot.contains(&("2024-12-02".into(), "St Andrew’s Day".into())));
    assert!(parse_govuk(&body, None, 2030, 2031).unwrap().is_empty());
    let e = parse_govuk(&body, Some("wales"), 2024, 2024)
        .unwrap_err()
        .to_string();
    assert!(e.contains("no division 'wales'"), "{e}");
    let e = holidays_fetched(HolidayProvider::Govuk, "GB", None, 2030, 2031, vec![])
        .unwrap_err()
        .to_string();
    assert!(e.contains("no holidays"), "{e}");
}

#[test]
fn holiday_and_fx_requests_and_catalog_rows() {
    let req: Request = serde_json::from_str(
        r#"{"source":"holidays","country":"GB","from_year":2023,"to_year":2026,"provider":"govuk","region":"scotland"}"#,
    )
    .unwrap();
    assert_eq!(req.catalog_name(), "holidays_govuk");
    let req: Request = serde_json::from_str(
        r#"{"source":"holidays","country":"US","from_year":2024,"to_year":2024}"#,
    )
    .unwrap();
    assert_eq!(req.catalog_name(), "holidays_nager");
    assert_eq!(req.source_name(), "holidays");
    let fred: Request = serde_json::from_str(r#"{"source":"fred","series":"GDP"}"#).unwrap();
    assert_eq!(fred.catalog_name(), "fred");
    assert_eq!(
        serde_json::to_string(&fred).unwrap(),
        r#"{"source":"fred","series":"GDP"}"#,
        "no vintage key unless set"
    );
    let alfred: Request =
        serde_json::from_str(r#"{"source":"fred","series":"GDPC1","vintage":"2019-12-31"}"#)
            .unwrap();
    assert_eq!(alfred.catalog_name(), "alfred");
}

#[test]
fn alfred_vintage_csv() {
    let f = parse_alfred_csv(
        "GDPC1",
        "2019-12-31",
        &fixture("alfred-gdpc1-2019-12-31.csv"),
    )
    .unwrap();
    assert_eq!(f.source, "alfred");
    assert_eq!(f.labels.last().unwrap(), "2019-07-01");
    // The 2019-12-20 release (third estimate of 2019 Q3), not today's revised value.
    assert_eq!(f.values.last().unwrap(), &Some(19121.112));
    assert!(parse_alfred_csv("NOPE", "2019-12-31", "").is_err());
}

#[test]
#[ignore = "live: api.frankfurter.dev"]
fn live_fx() {
    let f = fetch(&Request::Fx {
        base: "EUR".into(),
        quote: "USD".into(),
        from: "2024-01-01".into(),
        to: "2024-03-31".into(),
    })
    .unwrap();
    assert_eq!(f.labels[1], "2024-01-02");
    assert_eq!(f.values[1], Some(1.0956));
    assert!(f.labels.len() > 55);
}

#[test]
#[ignore = "live: date.nager.at and www.gov.uk"]
fn live_holidays() {
    let us = fetch(&Request::Holidays {
        country: "US".into(),
        from_year: 2023,
        to_year: 2026,
        provider: HolidayProvider::Nager,
        region: None,
    })
    .unwrap();
    assert!(us.labels.contains(&"2025-07-04".to_string()));
    assert!(us.labels.len() >= 40);
    let scot = fetch(&Request::Holidays {
        country: "GB".into(),
        from_year: 2024,
        to_year: 2024,
        provider: HolidayProvider::Govuk,
        region: Some("scotland".into()),
    })
    .unwrap();
    assert!(scot.labels.contains(&"2024-12-02".to_string()));
}

#[test]
#[ignore = "live: alfred.stlouisfed.org (api.stlouisfed.org real-time period with FRED_API_KEY)"]
fn live_alfred_vintage_matches_the_release() {
    // 2019-12-31 falls between releases: ALFRED answers with the 2019-12-20 vintage.
    let f = fetch(&Request::Fred {
        series: "GDPC1".into(),
        vintage: Some("2019-12-31".into()),
    })
    .unwrap();
    if std::env::var_os("FRED_API_KEY").is_some_and(|k| !k.is_empty()) {
        assert!(f.url.contains("realtime_start=2019-12-31"), "{}", f.url);
    }
    assert!(!f.url.contains("api_key"), "{}", f.url);
    let i = f.labels.iter().position(|d| d == "2019-07-01").unwrap();
    assert_eq!(f.values[i], Some(19121.112));
    assert_eq!(f.labels.last().unwrap(), "2019-07-01");
}

#[test]
#[ignore = "live: fred.stlouisfed.org (api.stlouisfed.org with FRED_API_KEY)"]
fn live_fred_latest() {
    let f = fetch(&Request::Fred {
        series: "GDPC1".into(),
        vintage: None,
    })
    .unwrap();
    let keyed = std::env::var_os("FRED_API_KEY").is_some_and(|k| !k.is_empty());
    let host = if keyed {
        "https://api.stlouisfed.org/"
    } else {
        "https://fred.stlouisfed.org/"
    };
    assert!(
        f.url.starts_with(host) && !f.url.contains("api_key"),
        "{}",
        f.url
    );
    assert_eq!(f.labels[0], "1947-01-01");
    assert!(f.labels.len() > 300);
}

#[test]
fn vintage_cutoffs_and_rows() {
    let m = eightball_model::io::from_yaml_str(
        "schema: 8ball/v0\nname: v\ndata:\n  gdp: { source: gdp.csv, time: date, value: gdp, fetch: { source: fred, series: GDPC1 } }\n\
         forecasts:\n  a: { series: gdp, horizon: 2, validation: { kind: rolling_windows, size: 4, stride: 2, vintages: true } }\n  \
         b: { series: gdp, horizon: 1, validation: { kind: holdout, size: 1, vintages: true } }\n  \
         c: { series: gdp, horizon: 1, validation: { kind: holdout, size: 3 } }\n\
         assumptions:\n  x: { dist: { type: uniform, min: 0, max: 1 } }\noutputs:\n  x: {}\n",
    )
    .unwrap();
    let labels: Vec<String> = (0..10)
        .map(|q| format!("{}-{:02}-01", 2017 + q / 4, 3 * (q % 4) + 1))
        .collect();
    // a: windows from periods 6 and 8; b: period 9; c is not a vintage backtest.
    assert_eq!(
        eightball_connectors::backtest_cutoffs(&m, "gdp", &labels),
        ["2018-07-01", "2019-01-01", "2019-04-01"]
    );
    assert!(eightball_connectors::backtest_cutoffs(&m, "other", &labels).is_empty());
    let v = parse_alfred_csv(
        "GDPC1",
        "2019-12-31",
        &fixture("alfred-gdpc1-2019-12-31.csv"),
    )
    .unwrap();
    let rows = eightball_connectors::vintage_rows("2019-12-31", &v);
    assert!(rows.starts_with("2019-12-31,2018-01-01,18438.254\n"));
    assert!(rows.ends_with("2019-12-31,2019-07-01,19121.112\n"));
}
