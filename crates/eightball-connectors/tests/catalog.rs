//! The source catalog matches the request variants and `docs/data-sources.md`.

use eightball_connectors::{Request, catalog, source_info};
use serde_json::json;

/// One request per `Request` variant (a new variant must be added here).
fn one_of_each() -> Vec<Request> {
    [
        json!({"source": "prometheus", "endpoint": "http://127.0.0.1:9090", "query": "up", "start": 0, "end": 60, "step": 15}),
        json!({"source": "fred", "series": "GDP"}),
        json!({"source": "world_bank", "country": "US", "indicator": "NY.GDP.MKTP.CD"}),
        json!({"source": "edgar", "company": "AAPL", "concept": "Revenues"}),
        json!({"source": "alpha_vantage", "symbol": "IBM"}),
        json!({"source": "polygon", "symbol": "IBM", "from": "2024-01-01", "to": "2024-02-01"}),
        json!({"source": "tiingo", "symbol": "IBM", "from": "2024-01-01", "to": "2024-02-01"}),
    ]
    .into_iter()
    .map(|v| serde_json::from_value(v).unwrap())
    .collect()
}

#[test]
fn every_request_variant_has_a_catalog_row() {
    for req in one_of_each() {
        let tag = serde_json::to_value(&req).unwrap()["source"].clone();
        assert_eq!(tag, req.source_name(), "source_name matches the serde tag");
        assert!(
            source_info(req.source_name()).is_some(),
            "no catalog row for {}",
            req.source_name()
        );
    }
}

#[test]
fn catalog_rows_are_complete_and_documented() {
    let doc = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/data-sources.md"),
    )
    .unwrap();
    for s in catalog() {
        assert!(s.terms_url.starts_with("https://"), "{}", s.name);
        assert!(!s.publisher.is_empty() && !s.attribution.is_empty() && !s.licence.is_empty());
        assert!(
            doc.contains(&format!("| `{}` |", s.name)),
            "docs/data-sources.md has no row for `{}`",
            s.name
        );
        assert!(
            doc.contains(s.terms_url),
            "docs/data-sources.md lacks {}",
            s.terms_url
        );
    }
}
