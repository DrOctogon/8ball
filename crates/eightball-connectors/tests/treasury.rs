//! US Treasury Fiscal Data parsing on recorded pages.

use eightball_connectors::{Request, fetch, parse_treasury_page, treasury_fetched};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

const FIELD: &str = "avg_interest_rate_amt";
const DATASET: &str = "v2/accounting/od/avg_interest_rates";

#[test]
fn two_pages_combine() {
    let p1 = parse_treasury_page(FIELD, "record_date", &fixture("treasury-page1.json")).unwrap();
    assert_eq!(
        p1.next.as_deref(),
        Some("&page%5Bnumber%5D=2&page%5Bsize%5D=2")
    );
    let p2 = parse_treasury_page(FIELD, "record_date", &fixture("treasury-page2.json")).unwrap();
    assert_eq!(p2.next, None);
    let rows = p2.rows.into_iter().chain(p1.rows).collect();
    let f = treasury_fetched(DATASET, FIELD, "record_date", true, p1.label, rows).unwrap();
    assert_eq!(f.labels, ["2024-01-31", "2024-02-29", "2024-03-31"]);
    assert_eq!(f.values, [Some(5.411), Some(5.384), Some(5.369)]);
    assert_eq!(
        f.description,
        "Average Interest Rate Amount (US Treasury v2/accounting/od/avg_interest_rates)"
    );
}

#[test]
fn shared_dates_need_a_filter_and_null_is_missing() {
    let page = parse_treasury_page(
        FIELD,
        "record_date",
        &fixture("treasury-duplicate-dates.json"),
    )
    .unwrap();
    let e = treasury_fetched(DATASET, FIELD, "record_date", false, None, page.rows)
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("3 rows share record_date 2024-01-31") && e.contains("add the filter"),
        "{e}"
    );
    let page = parse_treasury_page(
        "x",
        "record_date",
        r#"{"data":[{"record_date":"2024-01-31","x":"null"},{"record_date":"2024-02-29","x":"1.5"}],"links":{"next":null}}"#,
    )
    .unwrap();
    assert_eq!(page.rows[0].1, None);
    assert_eq!(page.rows[1].1, Some(1.5));
}

#[test]
fn treasury_request_json_defaults_record_date() {
    let req: Request = serde_json::from_str(
        r#"{"source":"treasury","dataset":"v2/accounting/od/avg_interest_rates","field":"avg_interest_rate_amt","filter":"security_desc:eq:Treasury Bills"}"#,
    )
    .unwrap();
    assert_eq!(
        req,
        Request::Treasury {
            dataset: DATASET.into(),
            field: FIELD.into(),
            date_field: "record_date".into(),
            filter: Some("security_desc:eq:Treasury Bills".into()),
        }
    );
}

#[test]
#[ignore = "live: api.fiscaldata.treasury.gov"]
fn live_treasury() {
    let f = fetch(&Request::Treasury {
        dataset: DATASET.into(),
        field: FIELD.into(),
        date_field: "record_date".into(),
        filter: Some("security_desc:eq:Treasury Bills,record_date:gte:2020-01-01".into()),
    })
    .unwrap();
    assert!(f.labels.len() > 50, "{}", f.labels.len());
    assert_eq!(f.labels[0], "2020-01-31");
    let e = fetch(&Request::Treasury {
        dataset: DATASET.into(),
        field: FIELD.into(),
        date_field: "record_date".into(),
        filter: Some("record_date:eq:2024-01-31".into()),
    })
    .unwrap_err()
    .to_string();
    assert!(e.contains("rows share record_date"), "{e}");
}
