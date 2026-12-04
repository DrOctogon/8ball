//! The source catalog matches the request variants and `docs/data-sources.md`.

use eightball_connectors::{Request, catalog, source_info};
use serde_json::json;

/// One request per `Request` variant (a new variant must be added here).
fn one_of_each() -> Vec<Request> {
    [
        json!({"source": "prometheus", "endpoint": "http://127.0.0.1:9090", "query": "up", "start": 0, "end": 60, "step": 15}),
        json!({"source": "fred", "series": "GDP"}),
        json!({"source": "fred", "series": "GDPC1", "vintage": "2020-01-30"}),
        json!({"source": "world_bank", "country": "US", "indicator": "NY.GDP.MKTP.CD"}),
        json!({"source": "edgar", "company": "AAPL", "concept": "Revenues"}),
        json!({"source": "alpha_vantage", "symbol": "IBM"}),
        json!({"source": "polygon", "symbol": "IBM", "from": "2024-01-01", "to": "2024-02-01"}),
        json!({"source": "tiingo", "symbol": "IBM", "from": "2024-01-01", "to": "2024-02-01"}),
        json!({"source": "sdmx", "agency": "ecb", "flow": "EXR", "key": "D.USD.EUR.SP00.A"}),
        json!({"source": "sdmx", "agency": "eurostat", "flow": "prc_hicp_manr", "key": "M.RCH_A.CP00.EA"}),
        json!({"source": "sdmx", "agency": "imf", "flow": "IMF.STA,CPI", "key": "USA.CPI._T.IX.M"}),
        json!({"source": "sdmx", "agency": "bis", "flow": "WS_CBPOL", "key": "M.US"}),
        json!({"source": "bls", "series": "CUUR0000SA0"}),
        json!({"source": "treasury", "dataset": "v2/accounting/od/debt_to_penny", "field": "tot_pub_debt_out_amt"}),
        json!({"source": "fx", "base": "EUR", "quote": "USD", "from": "2024-01-01", "to": "2024-03-31"}),
        json!({"source": "holidays", "country": "US", "from_year": 2023, "to_year": 2026}),
        json!({"source": "holidays", "country": "GB", "from_year": 2024, "to_year": 2024, "provider": "govuk", "region": "scotland"}),
        json!({"source": "nasa_power", "lat": 51.5, "lon": -0.1, "parameter": "T2M", "start": "2024-01-01", "end": "2024-01-31"}),
        json!({"source": "open_meteo", "lat": 51.5, "lon": -0.1, "variable": "temperature_2m_mean", "start": "2024-01-01", "end": "2024-01-31", "kind": "forecast"}),
        json!({"source": "eia", "route": "electricity/retail-sales", "frequency": "monthly", "facets": {"stateid": "CO", "sectorid": "RES"}, "data_column": "price"}),
        json!({"source": "gb_carbon", "from": "2024-01-01", "to": "2024-01-31"}),
        json!({"source": "url", "url": "https://ourworldindata.org/grapher/co2.csv", "format": "csv", "time": "year", "value": "co2"}),
        json!({"source": "pageviews", "article": "Monte_Carlo_method", "from": "2024-01-01", "to": "2024-01-31"}),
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
            source_info(req.catalog_name()).is_some(),
            "no catalog row for {}",
            req.catalog_name()
        );
    }
}

#[test]
fn every_catalog_example_is_a_request_for_its_row() {
    for s in catalog() {
        let req: Request = serde_json::from_str(s.example)
            .unwrap_or_else(|e| panic!("{}: example does not parse: {e}", s.name));
        assert_eq!(req.catalog_name(), s.name);
        assert!(!s.key_required || s.key_env.is_some(), "{}", s.name);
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
