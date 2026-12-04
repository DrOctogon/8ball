//! Wikimedia pageviews parsing on a recorded response.

use eightball_connectors::{Request, fetch, parse_pageviews};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn daily_views() {
    let f = parse_pageviews(
        "en.wikipedia",
        "Monte_Carlo_method",
        "user",
        &fixture("pageviews.json"),
    )
    .unwrap();
    assert_eq!(f.labels.len(), 5);
    assert_eq!(f.labels[0], "2024-01-01");
    assert_eq!(f.values[..2], [Some(1118.0), Some(1652.0)]);
    assert_eq!(f.units.as_deref(), Some("views"));
    assert_eq!(
        f.description,
        "Daily pageviews of Monte_Carlo_method (en.wikipedia, user)"
    );
}

#[test]
fn not_found_and_defaults() {
    let e = parse_pageviews(
        "en.wikipedia",
        "Nope",
        "user",
        r#"{"detail":"The date(s) you used are valid, but we either do not have data for those date(s), or the project you asked for is not loaded yet.","status":404,"title":"Not Found"}"#,
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("do not have data"), "{e}");
    let req: Request = serde_json::from_str(
        r#"{"source":"pageviews","article":"Monte Carlo method","from":"2024-01-01","to":"2024-01-31"}"#,
    )
    .unwrap();
    let Request::Pageviews { project, agent, .. } = req else {
        panic!()
    };
    assert_eq!((project.as_str(), agent.as_str()), ("en.wikipedia", "user"));
}

#[test]
#[ignore = "live: wikimedia.org"]
fn live_pageviews_encodes_titles() {
    let f = fetch(&Request::Pageviews {
        project: "en.wikipedia".into(),
        article: "AT&T".into(),
        from: "2024-01-01".into(),
        to: "2024-01-31".into(),
        agent: "user".into(),
    })
    .unwrap();
    assert_eq!(f.labels.len(), 31);
    assert!(
        f.url.contains("/AT%26T/daily/20240101/20240131"),
        "{}",
        f.url
    );
    let f = fetch(&Request::Pageviews {
        project: "en.wikipedia".into(),
        article: "Monte Carlo method".into(),
        from: "2024-01-01".into(),
        to: "2024-01-31".into(),
        agent: "user".into(),
    })
    .unwrap();
    assert_eq!(f.labels.len(), 31);
}
