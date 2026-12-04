//! Admitted data sources (the table in `docs/data-sources.md`). One row per source; a new
//! connector adds its row here and in the doc (both are checked by tests).

use serde::Serialize;

/// Facts about an admitted source, copied into every snapshot's metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SourceInfo {
    /// The `source` tag of the request (e.g. `fred`).
    pub name: &'static str,
    pub publisher: &'static str,
    pub terms_url: &'static str,
    /// Credential name (environment variable or `8ball credentials` entry), if any.
    pub key_env: Option<&'static str>,
    /// Minimum gap between two requests to this source in one process.
    pub min_interval_ms: u64,
    pub attribution: &'static str,
    pub licence: &'static str,
    /// Typical update cadence; a snapshot older than twice this warns as stale.
    pub cadence_days: Option<u32>,
}

const CATALOG: &[SourceInfo] = &[
    SourceInfo {
        name: "fred",
        publisher: "Federal Reserve Bank of St. Louis (FRED)",
        terms_url: "https://fred.stlouisfed.org/docs/api/terms_of_use.html",
        key_env: Some("FRED_API_KEY"),
        min_interval_ms: 500,
        attribution: "Source: Federal Reserve Bank of St. Louis, FRED, https://fred.stlouisfed.org/",
        licence: "FRED terms of use; third-party series may carry their own copyright",
        cadence_days: Some(31),
    },
    SourceInfo {
        name: "alfred",
        publisher: "Federal Reserve Bank of St. Louis (ALFRED)",
        terms_url: "https://fred.stlouisfed.org/docs/api/terms_of_use.html",
        key_env: None,
        min_interval_ms: 500,
        attribution: "Source: Federal Reserve Bank of St. Louis, ALFRED, https://alfred.stlouisfed.org/",
        licence: "FRED terms of use; third-party series may carry their own copyright",
        cadence_days: Some(31),
    },
    SourceInfo {
        name: "world_bank",
        publisher: "World Bank",
        terms_url: "https://www.worldbank.org/en/about/legal/terms-of-use-for-datasets",
        key_env: None,
        min_interval_ms: 500,
        attribution: "Source: World Bank, World Development Indicators, https://data.worldbank.org/",
        licence: "CC BY 4.0",
        cadence_days: Some(365),
    },
    SourceInfo {
        name: "edgar",
        publisher: "U.S. Securities and Exchange Commission (EDGAR)",
        terms_url: "https://www.sec.gov/os/accessing-edgar-data",
        key_env: None,
        min_interval_ms: 100,
        attribution: "Source: U.S. Securities and Exchange Commission, EDGAR, https://www.sec.gov/edgar",
        licence: "U.S. government public data",
        cadence_days: Some(92),
    },
    SourceInfo {
        name: "alpha_vantage",
        publisher: "Alpha Vantage",
        terms_url: "https://www.alphavantage.co/terms_of_service/",
        key_env: Some("ALPHAVANTAGE_API_KEY"),
        min_interval_ms: 12_000,
        attribution: "Data provided by Alpha Vantage, https://www.alphavantage.co/",
        licence: "Alpha Vantage terms of service (no redistribution)",
        cadence_days: Some(1),
    },
    SourceInfo {
        name: "polygon",
        publisher: "Polygon.io",
        terms_url: "https://polygon.io/terms",
        key_env: Some("POLYGON_API_KEY"),
        min_interval_ms: 12_000,
        attribution: "Data provided by Polygon.io, https://polygon.io/",
        licence: "Polygon.io terms of service (no redistribution)",
        cadence_days: Some(1),
    },
    SourceInfo {
        name: "tiingo",
        publisher: "Tiingo",
        terms_url: "https://www.tiingo.com/about/terms",
        key_env: Some("TIINGO_API_KEY"),
        min_interval_ms: 1_000,
        attribution: "Data provided by Tiingo, https://www.tiingo.com/",
        licence: "Tiingo terms of service (no redistribution)",
        cadence_days: Some(1),
    },
    SourceInfo {
        name: "prometheus",
        publisher: "Your own Prometheus-compatible server",
        terms_url: "https://prometheus.io/docs/prometheus/latest/querying/api/",
        key_env: None,
        min_interval_ms: 0,
        attribution: "Prometheus query_range evaluations from a user-selected server",
        licence: "Your own data",
        cadence_days: None,
    },
];

/// Every admitted source.
pub fn catalog() -> &'static [SourceInfo] {
    CATALOG
}

/// The catalog row for a request `source` tag.
pub fn source_info(name: &str) -> Option<&'static SourceInfo> {
    CATALOG.iter().find(|s| s.name == name)
}
