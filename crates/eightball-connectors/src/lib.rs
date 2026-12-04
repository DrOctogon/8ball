//! # eightball-connectors
//!
//! Fetch public economic and market time series into a dated series (and CSV), so models can
//! use real data while staying reproducible: the fetched CSV is what the model reads.
//!
//! | Source | Key |
//! |---|---|
//! | FRED (St. Louis Fed) | optional `FRED_API_KEY` (without it, the public CSV download) |
//! | World Bank indicators | none |
//! | SEC EDGAR XBRL company facts | none; set `EIGHTBALL_CONTACT` (SEC asks for a contact in the User-Agent) |
//! | Alpha Vantage | `ALPHAVANTAGE_API_KEY` |
//! | Polygon | `POLYGON_API_KEY` |
//! | Tiingo | `TIINGO_API_KEY` |
//! | SDMX: ECB, Eurostat, IMF, BIS (not OECD) | none |
//! | US BLS | optional `BLS_API_KEY` (raises the 10-year and daily limits) |
//! | US Treasury Fiscal Data | none |
//! | FX: ECB reference rates via Frankfurter | none |
//! | Public holidays: Nager.Date, gov.uk bank holidays | none |
//! | Wikimedia pageviews | none |
//! | Any CSV/JSON file at an `https://` URL (user-chosen; no credentials in the URL) | none |
//! | NASA POWER (weather and solar) | none |
//! | U.S. EIA (energy) | `EIA_API_KEY` (free) |
//! | GB grid carbon intensity (NESO) | none |
//! | Open-Meteo (weather archive and forecast) | optional `OPEN_METEO_API_KEY` (free tier is non-commercial) |
//!
//! Keys are the user's own (bring your own key); nothing is sent anywhere else. Publisher, terms,
//! rate limits and attribution per source: [`catalog`] and `docs/data-sources.md`.

mod bls;
mod catalog;
mod eia;
mod fx;
mod gb_carbon;
mod holidays;
mod nasa_power;
mod open_meteo;
mod pageviews;
mod prometheus;
mod refresh;
mod sdmx;
mod treasury;
mod url_source;

pub use bls::parse_bls;
pub use eia::{EiaPage, eia_fetched, parse_eia_page};
pub use fx::parse_frankfurter;
pub use gb_carbon::parse_gb_carbon;
pub use holidays::{HolidayProvider, holidays_fetched, parse_govuk, parse_nager};
pub use nasa_power::{PowerTemporal, parse_nasa_power};
pub use open_meteo::{OpenMeteoKind, open_meteo_has_key, parse_open_meteo};
pub use pageviews::parse_pageviews;
pub use sdmx::{SdmxAgency, parse_sdmx_csv};
pub use treasury::{TreasuryPage, parse_treasury_page, treasury_fetched};
pub use url_source::{UrlFormat, check_source_url, parse_url_csv, parse_url_json};

pub use catalog::{SourceInfo, catalog, source_info};
pub use refresh::{Refreshed, backtest_cutoffs, refresh, snapshot_meta, vintage_rows};

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, thiserror::Error)]
pub enum ConnError {
    #[error(
        "{0} needs an API key: store {1} with `8ball credentials set {3}` or set the environment variable (free key at {2})"
    )]
    MissingKey(&'static str, &'static str, &'static str, &'static str),
    #[error("credential store: {0}")]
    Secret(String),
    #[error("request to {url} failed: {message}")]
    Http { url: String, message: String },
    #[error("{source_name}: {message}")]
    Data {
        source_name: &'static str,
        message: String,
    },
}

/// What to fetch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum Request {
    /// Prometheus-compatible range query evaluations (not raw metric exports).
    Prometheus {
        /// HTTP(S) server URL, optionally including a path prefix; no query or credentials.
        endpoint: String,
        query: String,
        /// Unix seconds, inclusive; fractional seconds are retained.
        start: f64,
        end: f64,
        /// Evaluation interval in seconds, strictly positive.
        step: f64,
        /// Optional environment/keychain credential name, never an inline bearer token.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bearer_token_env: Option<String>,
    },
    /// FRED series id, e.g. `GDP`, `CPIAUCSL`, `UNRATE`.
    Fred {
        series: String,
        /// `YYYY-MM-DD`: the values as published on that date (the latest ALFRED vintage on or
        /// before it) instead of today's.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vintage: Option<String>,
    },
    /// World Bank indicator for a country (ISO code), e.g. `US` + `NY.GDP.MKTP.CD`.
    WorldBank { country: String, indicator: String },
    /// SEC EDGAR XBRL concept for a company (ticker or CIK), e.g. `AAPL` + `Revenues`.
    Edgar {
        company: String,
        concept: String,
        #[serde(default = "us_gaap")]
        taxonomy: String,
        /// `annual` (default) or `quarterly`.
        #[serde(default)]
        period: EdgarPeriod,
    },
    /// Daily/weekly/monthly prices (adjusted close where available).
    AlphaVantage {
        symbol: String,
        #[serde(default)]
        interval: Interval,
    },
    /// Daily closes between two dates (YYYY-MM-DD).
    Polygon {
        symbol: String,
        from: String,
        to: String,
    },
    /// Daily adjusted closes between two dates (YYYY-MM-DD).
    Tiingo {
        symbol: String,
        from: String,
        to: String,
    },
    /// One SDMX series by dataflow and key, e.g. ECB `EXR` + `D.USD.EUR.SP00.A`.
    /// Labels are period starts (`2024-Q2` → `2024-04-01`).
    Sdmx {
        agency: SdmxAgency,
        flow: String,
        key: String,
        /// SDMX startPeriod/endPeriod, e.g. `2020`, `2020-01`, `2020-Q1`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end: Option<String>,
    },
    /// US BLS series id, e.g. `CUUR0000SA0` (CPI-U); without years, the latest three years.
    Bls {
        series: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start_year: Option<u16>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end_year: Option<u16>,
    },
    /// US Treasury Fiscal Data field by date, e.g. `v2/accounting/od/avg_interest_rates` +
    /// `avg_interest_rate_amt`. `filter` uses the API syntax (`security_desc:eq:Treasury%20Bills`)
    /// and must leave one row per date.
    Treasury {
        dataset: String,
        field: String,
        #[serde(default = "record_date")]
        date_field: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filter: Option<String>,
    },
    /// ECB reference rate (`quote` per unit of `base`, business days) between two dates
    /// (YYYY-MM-DD), via Frankfurter.
    Fx {
        base: String,
        quote: String,
        from: String,
        to: String,
    },
    /// Public holiday dates (value 1) for a country (ISO code) and years, inclusive.
    Holidays {
        country: String,
        from_year: i32,
        to_year: i32,
        #[serde(default)]
        provider: HolidayProvider,
        /// Nager.Date: a subdivision (`US-CA`); gov.uk: england-and-wales (default), scotland
        /// or northern-ireland.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        region: Option<String>,
    },
    /// NASA POWER point data for one parameter, e.g. `T2M`; dates `YYYY-MM-DD` (monthly
    /// covers the whole years).
    NasaPower {
        lat: f64,
        lon: f64,
        parameter: String,
        start: String,
        end: String,
        #[serde(default)]
        temporal: PowerTemporal,
    },
    /// Open-Meteo daily variable, e.g. `temperature_2m_mean`, between two `YYYY-MM-DD` dates.
    /// Free tier non-commercial; `OPEN_METEO_API_KEY` uses the customer endpoints.
    OpenMeteo {
        lat: f64,
        lon: f64,
        variable: String,
        start: String,
        end: String,
        #[serde(default)]
        kind: OpenMeteoKind,
    },
    /// EIA API v2 route data column, e.g. `electricity/retail-sales` + `price`, narrowed by
    /// facets (`{stateid: CO, sectorid: RES}` or `[[stateid, CO], …]`) to one series.
    Eia {
        route: String,
        /// `annual`, `quarterly`, `monthly`, `weekly`, `daily`, `hourly`, … as the route offers.
        frequency: String,
        #[serde(
            default,
            deserialize_with = "eia::facets",
            skip_serializing_if = "Vec::is_empty"
        )]
        facets: Vec<(String, String)>,
        #[serde(default = "eia_value")]
        data_column: String,
        /// Periods in the route's format, e.g. `2020`, `2020-01`, `2020-01-01`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end: Option<String>,
    },
    /// Great Britain grid carbon intensity (gCO2/kWh), daily mean between two `YYYY-MM-DD`
    /// dates (UTC days).
    GbCarbon { from: String, to: String },
    /// A CSV or JSON file at an `https://` URL without credentials; `time` and `value` name
    /// the columns (CSV) or fields (JSON items at `json_path`, e.g. `data.items[*]`). Times
    /// must be ISO dates. The user is responsible for the publisher's terms.
    Url {
        url: String,
        format: UrlFormat,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        json_path: Option<String>,
        time: String,
        value: String,
    },
    /// Daily Wikimedia pageviews of one article between two `YYYY-MM-DD` dates.
    Pageviews {
        #[serde(default = "en_wikipedia")]
        project: String,
        /// Article title as in its URL (spaces become `_`), e.g. `Monte_Carlo_method`.
        article: String,
        from: String,
        to: String,
        /// `user` (default), `spider`, `automated` or `all-agents`.
        #[serde(default = "pageviews_user")]
        agent: String,
    },
}

fn en_wikipedia() -> String {
    "en.wikipedia".into()
}

fn pageviews_user() -> String {
    "user".into()
}

fn eia_value() -> String {
    "value".into()
}

fn record_date() -> String {
    "record_date".into()
}

impl Request {
    /// The `source` tag, which names the request's [`catalog`] row.
    pub fn source_name(&self) -> &'static str {
        match self {
            Request::Prometheus { .. } => "prometheus",
            Request::Fred { .. } => "fred",
            Request::WorldBank { .. } => "world_bank",
            Request::Edgar { .. } => "edgar",
            Request::AlphaVantage { .. } => "alpha_vantage",
            Request::Polygon { .. } => "polygon",
            Request::Tiingo { .. } => "tiingo",
            Request::Sdmx { .. } => "sdmx",
            Request::Bls { .. } => "bls",
            Request::Treasury { .. } => "treasury",
            Request::Fx { .. } => "fx",
            Request::Holidays { .. } => "holidays",
            Request::NasaPower { .. } => "nasa_power",
            Request::OpenMeteo { .. } => "open_meteo",
            Request::Eia { .. } => "eia",
            Request::GbCarbon { .. } => "gb_carbon",
            Request::Url { .. } => "url",
            Request::Pageviews { .. } => "pageviews",
        }
    }

    /// The request's [`catalog`] row: the `source` tag, except SDMX and holidays, whose rows are
    /// per publisher (`sdmx_ecb`, `holidays_govuk`, …) so attribution and rate limits follow
    /// it, and FRED vintages (`alfred`).
    pub fn catalog_name(&self) -> &'static str {
        match self {
            Request::Sdmx { agency, .. } => agency.catalog_name(),
            Request::Holidays { provider, .. } => provider.catalog_name(),
            Request::Fred {
                vintage: Some(_), ..
            } => "alfred",
            other => other.source_name(),
        }
    }
}

fn us_gaap() -> String {
    "us-gaap".into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgarPeriod {
    #[default]
    Annual,
    Quarterly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interval {
    #[default]
    Daily,
    Weekly,
    Monthly,
}

/// A fetched series, oldest first.
#[derive(Debug, Clone, Serialize)]
pub struct Fetched {
    pub source: &'static str,
    pub name: String,
    pub description: String,
    pub labels: Vec<String>,
    pub values: Vec<Option<f64>>,
    /// Per-row canonical label maps for long-format results; aligned with labels/values.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_ids: Option<Vec<String>>,
    /// URL without credentials.
    pub url: String,
    /// Units, seasonal adjustment, currency and frequency when the connector knows them
    /// (copied into snapshot metadata; a data entry's own fields override them).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub units: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adjustment: Option<eightball_model::Adjustment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frequency: Option<String>,
}

impl Fetched {
    /// Two-column CSV (`date,<name>`), or `id,timestamp,value` for range queries.
    /// Missing/nonfinite range samples are empty cells; absent evaluations are not filled.
    pub fn to_csv(&self) -> String {
        if let Some(ids) = &self.series_ids {
            assert_eq!(ids.len(), self.labels.len(), "series_ids/labels mismatch");
            assert_eq!(ids.len(), self.values.len(), "series_ids/values mismatch");
            let mut s = String::from("id,timestamp,value\n");
            for ((id, timestamp), value) in ids.iter().zip(&self.labels).zip(&self.values) {
                s.push('"');
                s.push_str(&id.replace('"', "\"\""));
                s.push_str("\",");
                s.push_str(timestamp);
                s.push(',');
                if let Some(value) = value {
                    s.push_str(&value.to_string());
                }
                s.push('\n');
            }
            return s;
        }
        let col = self.name.replace([',', '"', '\n'], "_");
        let mut s = format!("date,{col}\n");
        for (l, v) in self.labels.iter().zip(&self.values) {
            s.push_str(l);
            s.push(',');
            if let Some(v) = v {
                s.push_str(&v.to_string());
            }
            s.push('\n');
        }
        s
    }
}

fn key(
    var: &'static str,
    alias: &'static str,
    source: &'static str,
    signup: &'static str,
) -> Result<String, ConnError> {
    eightball_secrets::get(var)
        .map_err(|e| ConnError::Secret(e.to_string()))?
        .ok_or(ConnError::MissingKey(source, var, signup, alias))
}

/// Identifying User-Agent sent on every request (the SEC requires a contact).
pub(crate) fn user_agent() -> String {
    let contact =
        std::env::var("EIGHTBALL_CONTACT").unwrap_or_else(|_| "unknown@example.com".into());
    format!("8ball/{} ({contact})", env!("CARGO_PKG_VERSION"))
}

/// Next allowed request time per source, process-wide.
static NEXT_SLOT: Mutex<BTreeMap<&'static str, Instant>> = Mutex::new(BTreeMap::new());

/// Sleep until `source` may be called again (its catalog `min_interval_ms` after the last call).
pub(crate) fn wait_turn(source: &'static str) {
    let gap = Duration::from_millis(source_info(source).map_or(0, |s| s.min_interval_ms));
    let now = Instant::now();
    let at = {
        let mut next = NEXT_SLOT.lock().unwrap_or_else(|e| e.into_inner());
        let at = next.get(source).map_or(now, |t| (*t).max(now));
        next.insert(source, at + gap);
        at
    };
    std::thread::sleep(at.saturating_duration_since(now));
}

const TRIES: u32 = 3;

/// Wait before retry `attempt` (1-based) after a 429/503: `Retry-After` seconds (at most 60),
/// else 1 s, 2 s, ….
// shortcut: an HTTP-date Retry-After falls back to the backoff; parse dates if a source sends them.
fn retry_delay(retry_after: Option<&str>, attempt: u32) -> Duration {
    retry_after
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map_or(Duration::from_secs(1 << (attempt - 1)), |s| {
            Duration::from_secs(s.min(60))
        })
}

/// GET with the source's minimum interval and up to [`TRIES`] tries on 429/503.
/// `shown` is the URL without credentials, used in errors.
fn get(source: &'static str, url: &str, shown: &str) -> Result<String, ConnError> {
    send(source, url, shown, &[], None)
}

/// [`get`] with extra headers; a JSON `post_body` makes it a POST.
fn send(
    source: &'static str,
    url: &str,
    shown: &str,
    headers: &[(&str, &str)],
    post_body: Option<&str>,
) -> Result<String, ConnError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .into();
    let http_err = |message: String| ConnError::Http {
        url: shown.into(),
        message,
    };
    for attempt in 1.. {
        wait_turn(source);
        let ua = user_agent();
        let response = match post_body {
            None => headers
                .iter()
                .fold(agent.get(url).header("User-Agent", &ua), |r, (k, v)| {
                    r.header(*k, *v)
                })
                .call(),
            Some(body) => headers
                .iter()
                .fold(
                    agent
                        .post(url)
                        .header("User-Agent", &ua)
                        .header("Content-Type", "application/json"),
                    |r, (k, v)| r.header(*k, *v),
                )
                .send(body),
        };
        let mut resp = response.map_err(|e| http_err(e.to_string()))?;
        let status = resp.status();
        if matches!(status.as_u16(), 429 | 503) && attempt < TRIES {
            let after = resp
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok());
            std::thread::sleep(retry_delay(after, attempt));
            continue;
        }
        let body = resp
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_string()
            .map_err(|e| http_err(e.to_string()))?;
        if !status.is_success() {
            let snippet: String = body.chars().take(300).collect();
            return Err(http_err(format!("HTTP {status}: {snippet}")));
        }
        return Ok(body);
    }
    unreachable!("the last try returns")
}

impl ConnError {
    /// Replace every occurrence of `secret` (raw or percent-encoded) in the message.
    fn redact(self, secret: &str) -> ConnError {
        if secret.is_empty() {
            return self;
        }
        let clean = |s: String| {
            s.replace(secret, "[redacted]")
                .replace(&encode(secret), "[redacted]")
        };
        match self {
            ConnError::Http { url, message } => ConnError::Http {
                url: clean(url),
                message: clean(message),
            },
            ConnError::Data {
                source_name,
                message,
            } => ConnError::Data {
                source_name,
                message: clean(message),
            },
            ConnError::Secret(m) => ConnError::Secret(clean(m)),
            other => other,
        }
    }
}

/// Keep the source's API key out of error text (a server may echo the request URL).
fn redacted(req: &Request, result: Result<Fetched, ConnError>) -> Result<Fetched, ConnError> {
    result.map_err(|e| {
        match source_info(req.catalog_name())
            .and_then(|s| s.key_env)
            .and_then(|k| eightball_secrets::get(k).ok().flatten())
        {
            Some(key) => e.redact(&key),
            None => e,
        }
    })
}

fn data_err(source_name: &'static str, message: impl Into<String>) -> ConnError {
    ConnError::Data {
        source_name,
        message: message.into(),
    }
}

fn json(source_name: &'static str, body: &str) -> Result<Value, ConnError> {
    serde_json::from_str(body)
        .map_err(|e| data_err(source_name, format!("unexpected response: {e}")))
}

/// Fetch a series. Errors never contain the source's API key.
pub fn fetch(req: &Request) -> Result<Fetched, ConnError> {
    redacted(req, fetch_unredacted(req))
}

fn fetch_unredacted(req: &Request) -> Result<Fetched, ConnError> {
    match req {
        Request::Prometheus {
            endpoint,
            query,
            start,
            end,
            step,
            bearer_token_env,
        } => prometheus::fetch(
            endpoint,
            query,
            *start,
            *end,
            *step,
            bearer_token_env.as_deref(),
        ),
        Request::Fred { series, vintage } => {
            let id = encode(series);
            let key = eightball_secrets::get("FRED_API_KEY")
                .map_err(|e| ConnError::Secret(e.to_string()))?;
            if let (Some(v), None) = (vintage, &key) {
                return fetch_alfred(series, v);
            }
            match key {
                Some(k) => {
                    // A one-day real-time period gives the values as known on that day.
                    let realtime = vintage.as_ref().map_or(String::new(), |v| {
                        format!("&realtime_start={0}&realtime_end={0}", encode(v))
                    });
                    let base = format!(
                        "https://api.stlouisfed.org/fred/series/observations?series_id={id}&file_type=json{realtime}"
                    );
                    parse_fred_json(
                        series,
                        &get("fred", &format!("{base}&api_key={}", encode(&k)), &base)?,
                    )
                    .map(|f| Fetched { url: base, ..f })
                }
                None => {
                    let url = format!("https://fred.stlouisfed.org/graph/fredgraph.csv?id={id}");
                    parse_fred_csv(series, &get("fred", &url, &url)?).map(|f| Fetched { url, ..f })
                }
            }
        }
        Request::WorldBank { country, indicator } => {
            let url = format!(
                "https://api.worldbank.org/v2/country/{}/indicator/{}?format=json&per_page=20000",
                encode(country),
                encode(indicator)
            );
            parse_worldbank(&get("world_bank", &url, &url)?).map(|f| Fetched { url, ..f })
        }
        Request::Edgar {
            company,
            concept,
            taxonomy,
            period,
        } => {
            let cik = match company.trim().parse::<u64>() {
                Ok(n) => n,
                Err(_) => {
                    let url = "https://www.sec.gov/files/company_tickers.json";
                    find_cik(&get("edgar", url, url)?, company)?
                }
            };
            let url = format!(
                "https://data.sec.gov/api/xbrl/companyconcept/CIK{cik:010}/{}/{}.json",
                encode(taxonomy),
                encode(concept)
            );
            parse_edgar(&get("edgar", &url, &url)?, *period).map(|f| Fetched { url, ..f })
        }
        Request::AlphaVantage { symbol, interval } => {
            let k = key(
                "ALPHAVANTAGE_API_KEY",
                "alphavantage",
                "Alpha Vantage",
                "https://www.alphavantage.co/support/#api-key",
            )?;
            let func = match interval {
                Interval::Daily => "TIME_SERIES_DAILY",
                Interval::Weekly => "TIME_SERIES_WEEKLY_ADJUSTED",
                Interval::Monthly => "TIME_SERIES_MONTHLY_ADJUSTED",
            };
            let base = format!(
                "https://www.alphavantage.co/query?function={func}&symbol={}&outputsize=full",
                encode(symbol)
            );
            parse_alphavantage(
                symbol,
                &get(
                    "alpha_vantage",
                    &format!("{base}&apikey={}", encode(&k)),
                    &base,
                )?,
            )
            .map(|f| Fetched { url: base, ..f })
        }
        Request::Polygon { symbol, from, to } => {
            let k = key(
                "POLYGON_API_KEY",
                "polygon",
                "Polygon",
                "https://polygon.io/dashboard/signup",
            )?;
            let base = format!(
                "https://api.polygon.io/v2/aggs/ticker/{}/range/1/day/{}/{}?adjusted=true&sort=asc&limit=50000",
                encode(symbol),
                encode(from),
                encode(to)
            );
            parse_polygon(
                symbol,
                &get("polygon", &format!("{base}&apiKey={}", encode(&k)), &base)?,
            )
            .map(|f| Fetched { url: base, ..f })
        }
        Request::Tiingo { symbol, from, to } => {
            let k = key(
                "TIINGO_API_KEY",
                "tiingo",
                "Tiingo",
                "https://www.tiingo.com/account/api/token",
            )?;
            let base = format!(
                "https://api.tiingo.com/tiingo/daily/{}/prices?startDate={}&endDate={}",
                encode(symbol),
                encode(from),
                encode(to)
            );
            parse_tiingo(
                symbol,
                &get("tiingo", &format!("{base}&token={}", encode(&k)), &base)?,
            )
            .map(|f| Fetched { url: base, ..f })
        }
        Request::Sdmx {
            agency,
            flow,
            key,
            start,
            end,
        } => sdmx::fetch(*agency, flow, key, start.as_deref(), end.as_deref()),
        Request::Bls {
            series,
            start_year,
            end_year,
        } => bls::fetch(series, *start_year, *end_year),
        Request::Treasury {
            dataset,
            field,
            date_field,
            filter,
        } => treasury::fetch(dataset, field, date_field, filter.as_deref()),
        Request::Fx {
            base,
            quote,
            from,
            to,
        } => fx::fetch(base, quote, from, to),
        Request::Holidays {
            country,
            from_year,
            to_year,
            provider,
            region,
        } => holidays::fetch(country, *from_year, *to_year, *provider, region.as_deref()),
        Request::NasaPower {
            lat,
            lon,
            parameter,
            start,
            end,
            temporal,
        } => nasa_power::fetch(*lat, *lon, parameter, start, end, *temporal),
        Request::OpenMeteo {
            lat,
            lon,
            variable,
            start,
            end,
            kind,
        } => open_meteo::fetch(*lat, *lon, variable, start, end, *kind),
        Request::Eia {
            route,
            frequency,
            facets,
            data_column,
            start,
            end,
        } => eia::fetch(
            route,
            frequency,
            facets,
            data_column,
            start.as_deref(),
            end.as_deref(),
        ),
        Request::GbCarbon { from, to } => gb_carbon::fetch(from, to),
        Request::Url {
            url,
            format,
            json_path,
            time,
            value,
        } => url_source::fetch(url, *format, json_path.as_deref(), time, value),
        Request::Pageviews {
            project,
            article,
            from,
            to,
            agent,
        } => pageviews::fetch(project, article, from, to, agent),
    }
}

/// Keyless ALFRED vintage: the latest vintage on or before `vintage` (checked live: a date
/// between releases returns the previous release; one before the first vintage is a 404).
fn fetch_alfred(series: &str, vintage: &str) -> Result<Fetched, ConnError> {
    let url = format!(
        "https://alfred.stlouisfed.org/graph/alfredgraph.csv?id={}&vintage_date={}",
        encode(series),
        encode(vintage)
    );
    let body = get("alfred", &url, &url).map_err(|e| match e {
        ConnError::Http { message, .. } if message.starts_with("HTTP 404") => data_err(
            "ALFRED",
            format!("no vintage of '{series}' on or before {vintage} (or unknown series)"),
        ),
        other => other,
    })?;
    parse_alfred_csv(series, vintage, &body).map(|f| Fetched { url, ..f })
}

/// Percent-encode a URL component.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn num(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

fn fetched(
    source: &'static str,
    name: &str,
    description: String,
    mut rows: Vec<(String, Option<f64>)>,
) -> Fetched {
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows.dedup_by(|a, b| a.0 == b.0);
    let (labels, values) = rows.into_iter().unzip();
    Fetched {
        source,
        name: name.to_string(),
        description,
        labels,
        values,
        series_ids: None,
        url: String::new(),
        units: None,
        adjustment: None,
        currency: None,
        frequency: None,
    }
}

// ---------------------------------------------------------------------------------------------
// Parsers (pure; unit-tested on recorded responses)

pub fn parse_fred_csv(series: &str, body: &str) -> Result<Fetched, ConnError> {
    let mut lines = body.lines();
    let header = lines.next().unwrap_or_default();
    if !header.to_ascii_lowercase().contains("date") {
        return Err(data_err("FRED", format!("no data for series '{series}'")));
    }
    // FRED marks missing observations with "." .
    let rows = lines
        .filter_map(|l| l.split_once(','))
        .map(|(d, v)| (d.trim().to_string(), num(v)))
        .collect();
    Ok(fetched(
        "fred",
        series,
        format!("FRED series {series}"),
        rows,
    ))
}

/// ALFRED vintage CSV (`observation_date,{SERIES}_{YYYYMMDD}`; `.` is missing).
pub fn parse_alfred_csv(series: &str, vintage: &str, body: &str) -> Result<Fetched, ConnError> {
    let f = parse_fred_csv(series, body).map_err(|_| {
        data_err(
            "ALFRED",
            format!("no vintage of '{series}' on or before {vintage}"),
        )
    })?;
    Ok(Fetched {
        source: "alfred",
        description: format!("ALFRED series {series}, vintage as of {vintage}"),
        ..f
    })
}

pub fn parse_fred_json(series: &str, body: &str) -> Result<Fetched, ConnError> {
    let v = json("FRED", body)?;
    if let Some(m) = v.get("error_message").and_then(Value::as_str) {
        return Err(data_err("FRED", m.to_string()));
    }
    let obs = v["observations"]
        .as_array()
        .ok_or_else(|| data_err("FRED", "no observations"))?;
    let rows = obs
        .iter()
        .map(|o| {
            (
                o["date"].as_str().unwrap_or_default().to_string(),
                o["value"].as_str().and_then(num),
            )
        })
        .collect();
    Ok(fetched(
        "fred",
        series,
        format!("FRED series {series}"),
        rows,
    ))
}

pub fn parse_worldbank(body: &str) -> Result<Fetched, ConnError> {
    let v = json("World Bank", body)?;
    if let Some(m) = v[0]["message"][0]["value"].as_str() {
        return Err(data_err("World Bank", m.to_string()));
    }
    let rows_v = v[1].as_array().ok_or_else(|| {
        data_err(
            "World Bank",
            "no data (check the country and indicator codes)",
        )
    })?;
    let first = rows_v
        .first()
        .ok_or_else(|| data_err("World Bank", "no data"))?;
    let indicator = first["indicator"]["id"].as_str().unwrap_or_default();
    let desc = format!(
        "{} — {}",
        first["indicator"]["value"].as_str().unwrap_or(indicator),
        first["country"]["value"].as_str().unwrap_or_default()
    );
    let rows = rows_v
        .iter()
        .map(|r| {
            (
                r["date"].as_str().unwrap_or_default().to_string(),
                r["value"].as_f64(),
            )
        })
        .collect();
    Ok(fetched("world_bank", indicator, desc, rows))
}

pub fn find_cik(tickers_json: &str, ticker: &str) -> Result<u64, ConnError> {
    let v = json("SEC EDGAR", tickers_json)?;
    let t = ticker.trim().to_ascii_uppercase();
    v.as_object()
        .into_iter()
        .flat_map(|o| o.values())
        .find(|e| {
            e["ticker"]
                .as_str()
                .is_some_and(|x| x.eq_ignore_ascii_case(&t))
        })
        .and_then(|e| e["cik_str"].as_u64())
        .ok_or_else(|| data_err("SEC EDGAR", format!("unknown ticker '{ticker}'")))
}

pub fn parse_edgar(body: &str, period: EdgarPeriod) -> Result<Fetched, ConnError> {
    let v = json("SEC EDGAR", body)?;
    let concept = v["tag"].as_str().unwrap_or_default();
    let units = v["units"]
        .as_object()
        .ok_or_else(|| data_err("SEC EDGAR", "no units in response"))?;
    // Prefer USD, else the first unit (shares, USD/shares, pure, …).
    let (unit, facts) = units
        .get_key_value("USD")
        .or_else(|| units.iter().next())
        .ok_or_else(|| data_err("SEC EDGAR", "no facts"))?;
    // SEC "frames" de-duplicate restatements: CY2023 (annual), CY2023Q1 (quarter), …I (instant).
    let want = |frame: &str| {
        let f = frame.trim_end_matches('I');
        match period {
            EdgarPeriod::Annual => f.len() == 6,
            EdgarPeriod::Quarterly => f.len() == 8 && f.as_bytes()[6] == b'Q',
        }
    };
    let rows: Vec<(String, Option<f64>)> = facts
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["frame"].as_str().is_some_and(want))
        .map(|f| {
            (
                f["end"].as_str().unwrap_or_default().to_string(),
                f["val"].as_f64(),
            )
        })
        .collect();
    if rows.is_empty() {
        return Err(data_err(
            "SEC EDGAR",
            format!("no {period:?} values for {concept}").to_lowercase(),
        ));
    }
    let desc = format!(
        "{} ({}) — {}",
        v["label"].as_str().unwrap_or(concept),
        unit,
        v["entityName"].as_str().unwrap_or_default()
    );
    Ok(fetched("sec_edgar", concept, desc, rows))
}

pub fn parse_alphavantage(symbol: &str, body: &str) -> Result<Fetched, ConnError> {
    let v = json("Alpha Vantage", body)?;
    for k in ["Error Message", "Note", "Information"] {
        if let Some(m) = v.get(k).and_then(Value::as_str) {
            return Err(data_err("Alpha Vantage", m.to_string()));
        }
    }
    let (_, ts) = v
        .as_object()
        .and_then(|o| o.iter().find(|(k, _)| k.contains("Time Series")))
        .ok_or_else(|| data_err("Alpha Vantage", "no time series in response"))?;
    let rows = ts
        .as_object()
        .into_iter()
        .flatten()
        .map(|(d, bar)| {
            let px = bar
                .get("5. adjusted close")
                .or_else(|| bar.get("4. close"))
                .and_then(Value::as_str)
                .and_then(num);
            (d.clone(), px)
        })
        .collect();
    Ok(fetched(
        "alpha_vantage",
        symbol,
        format!("{symbol} close (Alpha Vantage)"),
        rows,
    ))
}

pub fn parse_polygon(symbol: &str, body: &str) -> Result<Fetched, ConnError> {
    let v = json("Polygon", body)?;
    if v["status"].as_str() == Some("ERROR") || v.get("error").is_some() {
        let m = v["error"]
            .as_str()
            .or(v["message"].as_str())
            .unwrap_or("request failed");
        return Err(data_err("Polygon", m.to_string()));
    }
    let rows = v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let ms = r["t"].as_i64().unwrap_or_default();
            (date_from_millis(ms), r["c"].as_f64())
        })
        .collect();
    Ok(fetched(
        "polygon",
        symbol,
        format!("{symbol} adjusted close (Polygon)"),
        rows,
    ))
}

pub fn parse_tiingo(symbol: &str, body: &str) -> Result<Fetched, ConnError> {
    let v = json("Tiingo", body)?;
    if let Some(m) = v.get("detail").and_then(Value::as_str) {
        return Err(data_err("Tiingo", m.to_string()));
    }
    let rows = v
        .as_array()
        .ok_or_else(|| data_err("Tiingo", "unexpected response"))?
        .iter()
        .map(|r| {
            let d = r["date"].as_str().unwrap_or_default();
            (
                d.get(..10).unwrap_or(d).to_string(),
                r["adjClose"].as_f64().or(r["close"].as_f64()),
            )
        })
        .collect();
    Ok(fetched(
        "tiingo",
        symbol,
        format!("{symbol} adjusted close (Tiingo)"),
        rows,
    ))
}

/// Days since 1970-01-01 for a valid `YYYY-MM-DD` date.
fn day_number(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let days = sdmx::days_from_civil(n(0..4)?, n(5..7)?, n(8..10)?);
    (date_from_days(days) == s).then_some(days)
}

fn date_from_days(days: i64) -> String {
    date_from_millis(days * 86_400_000)
}

/// Day numbers of an inclusive `YYYY-MM-DD` range.
fn date_range(source_name: &'static str, from: &str, to: &str) -> Result<(i64, i64), ConnError> {
    let day = |s: &str| {
        day_number(s)
            .ok_or_else(|| data_err(source_name, format!("'{s}' is not a YYYY-MM-DD date")))
    };
    let (a, b) = (day(from)?, day(to)?);
    if a > b {
        return Err(data_err(source_name, format!("{from} is after {to}")));
    }
    Ok((a, b))
}

/// `YYYY-MM-DD` for Unix milliseconds (UTC), via the civil-from-days algorithm.
fn date_from_millis(ms: i64) -> String {
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    use super::*;

    /// Serves `responses` to successive connections; returns the request heads it saw.
    fn serve(responses: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            responses
                .into_iter()
                .map(|r| {
                    let (mut socket, _) = listener.accept().unwrap();
                    let mut head = Vec::new();
                    let mut buf = [0u8; 1024];
                    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                        let n = socket.read(&mut buf).unwrap();
                        assert!(n > 0);
                        head.extend_from_slice(&buf[..n]);
                    }
                    socket.write_all(r.as_bytes()).unwrap();
                    String::from_utf8(head).unwrap()
                })
                .collect()
        });
        (base, server)
    }

    fn reply(status: &str, extra: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n{body}",
            body.len()
        )
    }

    #[test]
    fn retries_429_and_503_honouring_retry_after_at_most_three_tries() {
        let (base, server) = serve(vec![
            reply("503 Service Unavailable", "Retry-After: 0\r\n", "busy"),
            reply("429 Too Many Requests", "Retry-After: 0\r\n", "slow down"),
            reply("200 OK", "", "ok"),
        ]);
        assert_eq!(get("prometheus", &base, &base).unwrap(), "ok");
        let heads = server.join().unwrap();
        assert_eq!(heads.len(), 3);
        assert!(heads[0].to_ascii_lowercase().contains("user-agent: 8ball/"));

        let (base, server) = serve(vec![
            reply(
                "429 Too Many Requests",
                "Retry-After: 0\r\n",
                "no"
            );
            3
        ]);
        let e = get("prometheus", &base, &base).unwrap_err().to_string();
        assert!(e.contains("HTTP 429"), "{e}");
        assert_eq!(server.join().unwrap().len(), 3, "gives up after 3 tries");
    }

    #[test]
    fn retry_delay_prefers_retry_after_and_caps_it() {
        assert_eq!(retry_delay(Some("2"), 1), Duration::from_secs(2));
        assert_eq!(retry_delay(Some("3600"), 1), Duration::from_secs(60));
        assert_eq!(retry_delay(None, 1), Duration::from_secs(1));
        assert_eq!(
            retry_delay(Some("Wed, 21 Oct 2015 07:28:00 GMT"), 2),
            Duration::from_secs(2)
        );
    }

    #[test]
    fn requests_to_one_source_keep_its_minimum_interval() {
        // `edgar` asks for 100 ms between requests and no other test uses it.
        let start = Instant::now();
        wait_turn("edgar");
        wait_turn("edgar");
        wait_turn("edgar");
        assert!(start.elapsed() >= Duration::from_millis(200));
    }

    #[test]
    fn api_keys_never_appear_in_errors_or_snapshot_metadata() {
        const KEY: &str = "FAKE-KEY-8ball/123";
        // Subprocess environment avoids unsafe, process-global set_var in parallel tests.
        if std::env::var_os("EIGHTBALL_KEY_REDACTION_CHILD").is_none() {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "tests::api_keys_never_appear_in_errors_or_snapshot_metadata",
                ])
                .env("EIGHTBALL_KEY_REDACTION_CHILD", "1")
                .env("ALPHAVANTAGE_API_KEY", KEY)
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }
        let req = Request::AlphaVantage {
            symbol: "IBM".into(),
            interval: Interval::Daily,
        };
        // A server that echoes the request line (with the key) in its error body.
        let (base, server) = serve(vec![reply(
            "400 Bad Request",
            "",
            &format!("bad call /?apikey={}", encode(KEY)),
        )]);
        let url = format!("{base}/?apikey={}", encode(KEY));
        let raw = get("alpha_vantage", &url, &base).unwrap_err();
        server.join().unwrap();
        assert!(raw.to_string().contains(&encode(KEY)), "the echo is real");
        let shown = redacted(&req, Err(raw)).unwrap_err().to_string();
        assert!(
            !shown.contains(KEY) && !shown.contains(&encode(KEY)),
            "{shown}"
        );
        assert!(shown.contains("[redacted]"));
        let raw = data_err("Alpha Vantage", format!("invalid key {KEY}"));
        assert!(
            !redacted(&req, Err(raw))
                .unwrap_err()
                .to_string()
                .contains(KEY)
        );

        // Metadata: a connector URL that still had the key is cleaned too.
        let mut f = fetched(
            "alpha_vantage",
            "IBM",
            "x".into(),
            vec![("2024-01-02".into(), Some(1.0))],
        );
        f.url = format!(
            "https://www.alphavantage.co/query?symbol=IBM&apikey={}",
            encode(KEY)
        );
        let entry: eightball_model::DataSource =
            serde_json::from_value(serde_json::json!({ "source": "ibm.csv", "fetch": serde_json::to_value(&req).unwrap() })).unwrap();
        let meta = snapshot_meta(&req, &f, &entry, f.to_csv().as_bytes(), 0);
        let text = serde_json::to_string(&meta).unwrap();
        assert!(
            !text.contains(KEY) && !text.contains(&encode(KEY)),
            "{text}"
        );
        assert_eq!(meta.url, "https://www.alphavantage.co/query?symbol=IBM");
        assert_eq!(
            meta.attribution,
            source_info("alpha_vantage").unwrap().attribution
        );
    }

    #[test]
    fn dates_and_encoding() {
        assert_eq!(super::date_from_millis(1_704_153_600_000), "2024-01-02");
        assert_eq!(super::date_from_millis(0), "1970-01-01");
        assert_eq!(super::encode("NY.GDP MKTP&x"), "NY.GDP%20MKTP%26x");
        assert_eq!(super::day_number("2024-03-01"), Some(19_783));
        for bad in [
            "2024-02-30",
            "2024-3-01",
            "20240301",
            "2024-13-01",
            "+024-01-01",
        ] {
            assert_eq!(super::day_number(bad), None, "{bad}");
        }
        assert!(super::date_range("x", "2024-01-02", "2024-01-01").is_err());
    }
}
