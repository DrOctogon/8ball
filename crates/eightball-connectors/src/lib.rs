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
//!
//! Keys are the user's own (bring your own key); nothing is sent anywhere else. Publisher, terms,
//! rate limits and attribution per source: [`catalog`] and `docs/data-sources.md`.

mod catalog;
mod prometheus;
mod refresh;

pub use catalog::{SourceInfo, catalog, source_info};
pub use refresh::{Refreshed, refresh, snapshot_meta};

use std::time::Duration;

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
    Fred { series: String },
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

fn get(url: &str, shown: &str) -> Result<String, ConnError> {
    let contact =
        std::env::var("EIGHTBALL_CONTACT").unwrap_or_else(|_| "unknown@example.com".into());
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut resp = agent
        .get(url)
        .header(
            "User-Agent",
            &format!("8ball/{} ({contact})", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|e| ConnError::Http {
            url: shown.into(),
            message: e.to_string(),
        })?;
    let status = resp.status();
    let body = resp
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| ConnError::Http {
            url: shown.into(),
            message: e.to_string(),
        })?;
    if !status.is_success() {
        let snippet: String = body.chars().take(300).collect();
        return Err(ConnError::Http {
            url: shown.into(),
            message: format!("HTTP {status}: {snippet}"),
        });
    }
    Ok(body)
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

/// Fetch a series.
pub fn fetch(req: &Request) -> Result<Fetched, ConnError> {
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
        Request::Fred { series } => {
            let id = encode(series);
            match eightball_secrets::get("FRED_API_KEY")
                .map_err(|e| ConnError::Secret(e.to_string()))?
            {
                Some(k) => {
                    let base = format!(
                        "https://api.stlouisfed.org/fred/series/observations?series_id={id}&file_type=json"
                    );
                    parse_fred_json(
                        series,
                        &get(&format!("{base}&api_key={}", encode(&k)), &base)?,
                    )
                    .map(|f| Fetched { url: base, ..f })
                }
                None => {
                    let url = format!("https://fred.stlouisfed.org/graph/fredgraph.csv?id={id}");
                    parse_fred_csv(series, &get(&url, &url)?).map(|f| Fetched { url, ..f })
                }
            }
        }
        Request::WorldBank { country, indicator } => {
            let url = format!(
                "https://api.worldbank.org/v2/country/{}/indicator/{}?format=json&per_page=20000",
                encode(country),
                encode(indicator)
            );
            parse_worldbank(&get(&url, &url)?).map(|f| Fetched { url, ..f })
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
                    find_cik(&get(url, url)?, company)?
                }
            };
            let url = format!(
                "https://data.sec.gov/api/xbrl/companyconcept/CIK{cik:010}/{}/{}.json",
                encode(taxonomy),
                encode(concept)
            );
            parse_edgar(&get(&url, &url)?, *period).map(|f| Fetched { url, ..f })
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
                &get(&format!("{base}&apikey={}", encode(&k)), &base)?,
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
                &get(&format!("{base}&apiKey={}", encode(&k)), &base)?,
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
                &get(&format!("{base}&token={}", encode(&k)), &base)?,
            )
            .map(|f| Fetched { url: base, ..f })
        }
    }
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
    #[test]
    fn dates_and_encoding() {
        assert_eq!(super::date_from_millis(1_704_153_600_000), "2024-01-02");
        assert_eq!(super::date_from_millis(0), "1970-01-01");
        assert_eq!(super::encode("NY.GDP MKTP&x"), "NY.GDP%20MKTP%26x");
    }
}
