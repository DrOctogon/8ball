//! Parsers on recorded/representative responses; live fetches run with EIGHTBALL_LIVE=1.

use eightball_connectors::*;

#[test]
fn fred_csv_and_json() {
    let f = parse_fred_csv(
        "GDP",
        "observation_date,GDP\n1947-01-01,243.164\n1947-04-01,.\n1947-07-01,249.585\n",
    )
    .unwrap();
    assert_eq!(f.labels, ["1947-01-01", "1947-04-01", "1947-07-01"]);
    assert_eq!(f.values, [Some(243.164), None, Some(249.585)]);
    assert_eq!(
        f.to_csv(),
        "date,GDP\n1947-01-01,243.164\n1947-04-01,\n1947-07-01,249.585\n"
    );
    let j = parse_fred_json("UNRATE", r#"{"observations":[{"date":"2024-02-01","value":"3.9"},{"date":"2024-01-01","value":"3.7"}]}"#).unwrap();
    assert_eq!(
        j.labels,
        ["2024-01-01", "2024-02-01"],
        "sorted oldest first"
    );
    assert!(
        parse_fred_json("X", r#"{"error_code":400,"error_message":"Bad Request."}"#)
            .unwrap_err()
            .to_string()
            .contains("Bad Request")
    );
    assert!(parse_fred_csv("NOPE", "<html>").is_err());
}

#[test]
fn world_bank() {
    let body = r#"[{"page":1,"pages":1,"per_page":20000,"total":2},[
      {"indicator":{"id":"NY.GDP.MKTP.CD","value":"GDP (current US$)"},"country":{"id":"US","value":"United States"},"date":"2024","value":29184890000000},
      {"indicator":{"id":"NY.GDP.MKTP.CD","value":"GDP (current US$)"},"country":{"id":"US","value":"United States"},"date":"2023","value":null}]]"#;
    let f = parse_worldbank(body).unwrap();
    assert_eq!(f.labels, ["2023", "2024"]);
    assert_eq!(f.values, [None, Some(29184890000000.0)]);
    assert!(f.description.contains("United States"));
    let err = r#"[{"message":[{"id":"120","key":"Invalid value","value":"The provided parameter value is not valid"}]}]"#;
    assert!(
        parse_worldbank(err)
            .unwrap_err()
            .to_string()
            .contains("not valid")
    );
}

#[test]
fn edgar_frames_and_tickers() {
    let tickers = r#"{"0":{"cik_str":320193,"ticker":"AAPL","title":"Apple Inc."},"1":{"cik_str":789019,"ticker":"MSFT","title":"MICROSOFT CORP"}}"#;
    assert_eq!(find_cik(tickers, "msft").unwrap(), 789019);
    assert!(find_cik(tickers, "ZZZZ").is_err());
    let body = r#"{"tag":"Revenues","label":"Revenues","entityName":"Apple Inc.","units":{"USD":[
      {"end":"2022-09-24","val":394328000000,"fy":2022,"fp":"FY","form":"10-K","frame":"CY2022"},
      {"end":"2022-09-24","val":394328000000,"fy":2023,"fp":"FY","form":"10-K"},
      {"end":"2023-09-30","val":383285000000,"fy":2023,"fp":"FY","form":"10-K","frame":"CY2023"},
      {"end":"2023-12-30","val":119575000000,"fy":2024,"fp":"Q1","form":"10-Q","frame":"CY2023Q4"}]}}"#;
    let a = parse_edgar(body, EdgarPeriod::Annual).unwrap();
    assert_eq!(a.labels, ["2022-09-24", "2023-09-30"]);
    assert_eq!(a.values[1], Some(383285000000.0));
    let q = parse_edgar(body, EdgarPeriod::Quarterly).unwrap();
    assert_eq!(q.values, [Some(119575000000.0)]);
}

#[test]
fn market_data() {
    let av = r#"{"Meta Data":{},"Monthly Adjusted Time Series":{"2024-02-29":{"4. close":"180.0","5. adjusted close":"179.5"},"2024-01-31":{"4. close":"184.4","5. adjusted close":"183.9"}}}"#;
    let f = parse_alphavantage("AAPL", av).unwrap();
    assert_eq!(f.labels, ["2024-01-31", "2024-02-29"]);
    assert_eq!(f.values, [Some(183.9), Some(179.5)]);
    assert!(
        parse_alphavantage(
            "X",
            r#"{"Note":"Thank you for using Alpha Vantage! rate limit"}"#
        )
        .is_err()
    );
    let pg = r#"{"ticker":"AAPL","status":"OK","results":[{"c":185.64,"t":1704171600000},{"c":184.25,"t":1704258000000}]}"#;
    let f = parse_polygon("AAPL", pg).unwrap();
    assert_eq!(f.labels, ["2024-01-02", "2024-01-03"]);
    assert!(
        parse_polygon("X", r#"{"status":"ERROR","error":"Unknown API Key"}"#)
            .unwrap_err()
            .to_string()
            .contains("API Key")
    );
    let ti = r#"[{"date":"2024-01-02T00:00:00.000Z","close":185.64,"adjClose":184.94},{"date":"2024-01-03T00:00:00.000Z","close":184.25,"adjClose":183.56}]"#;
    assert_eq!(
        parse_tiingo("AAPL", ti).unwrap().values,
        [Some(184.94), Some(183.56)]
    );
}

#[test]
fn missing_keys_are_explained() {
    // Skipped when the developer has a key set.
    if std::env::var("POLYGON_API_KEY").is_err() {
        let e = fetch(&Request::Polygon {
            symbol: "AAPL".into(),
            from: "2024-01-01".into(),
            to: "2024-02-01".into(),
        })
        .unwrap_err();
        assert!(e.to_string().contains("POLYGON_API_KEY"), "{e}");
    }
}

#[test]
fn live_sources() {
    if std::env::var("EIGHTBALL_LIVE").is_err() {
        return;
    }
    let wb = fetch(&Request::WorldBank {
        country: "US".into(),
        indicator: "NY.GDP.MKTP.CD".into(),
    })
    .unwrap();
    assert!(wb.labels.len() > 50);
    let fred = fetch(&Request::Fred {
        series: "GDP".into(),
        vintage: None,
    })
    .unwrap();
    assert_eq!(fred.labels[0], "1947-01-01");
    let sec = fetch(&Request::Edgar {
        company: "AAPL".into(),
        concept: "NetIncomeLoss".into(),
        taxonomy: "us-gaap".into(),
        period: EdgarPeriod::Annual,
    })
    .unwrap();
    assert!(sec.values.len() > 5);
}
