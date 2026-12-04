//! Bounded, read-only query_range evaluations. No redirects or response text in errors:
//! a server (including an error response) can echo the Authorization header.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::time::Duration;

use serde::Deserialize;

use crate::{ConnError, Fetched, data_err};

const MAX_RESPONSE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_SERIES: usize = 1_000;
const MAX_SAMPLES: usize = 100_000;
// Repeating a large label map per row must not amplify a small response without bound.
const MAX_CSV_BYTES: usize = 32 * 1024 * 1024;

fn err(message: &str) -> ConnError {
    data_err("prometheus", message)
}

pub(super) fn fetch(
    endpoint: &str,
    query: &str,
    start: f64,
    end: f64,
    step: f64,
    bearer_token_env: Option<&str>,
) -> Result<Fetched, ConnError> {
    if !start.is_finite() || !end.is_finite() || !step.is_finite() || step <= 0.0 || start > end {
        return Err(err(
            "start/end must be finite ordered Unix seconds; step must be finite positive seconds",
        ));
    }
    if ((end - start) / step).floor() >= MAX_SAMPLES as f64 {
        return Err(err("range exceeds 100000 evaluations per series"));
    }
    if query.trim().is_empty() {
        return Err(err("query must not be empty"));
    }
    let url = range_url(endpoint, bearer_token_env.is_some())?;
    let token = bearer_token_env.map(credential).transpose()?;
    let mut config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .max_redirects(0)
        .http_status_as_error(false);
    if bearer_token_env.is_some()
        && url
            .get(..7)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("http://"))
    {
        // range_url permits plaintext auth only to literal loopback; keep it local.
        config = config.proxy(None);
    }
    let agent: ureq::Agent = config.build().into();
    crate::wait_turn("prometheus");
    let mut request = agent
        .get(&url)
        .header("User-Agent", crate::user_agent())
        .query("query", query)
        .query("start", start.to_string())
        .query("end", end.to_string())
        .query("step", step.to_string());
    if let Some(token) = token {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    let mut response = request
        .call()
        .map_err(|_| err("HTTP request failed (transport or timeout)"))?;
    if !response.status().is_success() {
        return Err(err(&format!("HTTP status {}", response.status().as_u16())));
    }
    let mut body = String::new();
    // ureq's limit applies before decompression; bound decoded bytes separately too.
    response
        .body_mut()
        .with_config()
        .limit(MAX_RESPONSE_BYTES)
        .reader()
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_string(&mut body)
        .map_err(|_| err("response unreadable or exceeds 8 MiB"))?;
    if body.len() as u64 > MAX_RESPONSE_BYTES {
        return Err(err("decoded response exceeds 8 MiB"));
    }
    parse(&body, start, end).map(|f| Fetched { url, ..f })
}

fn range_url(endpoint: &str, authenticated: bool) -> Result<String, ConnError> {
    let invalid =
        || err("endpoint must be an http(s) server URL without userinfo, query or fragment");
    if endpoint
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '?' | '#' | '\\'))
    {
        return Err(invalid());
    }
    let uri: ureq::http::Uri = endpoint.parse().map_err(|_| invalid())?;
    let authority = uri.authority().ok_or_else(invalid)?;
    if !matches!(uri.scheme_str(), Some("http" | "https"))
        || uri.host().is_none_or(str::is_empty)
        || authority.as_str().contains(['@', '%'])
        || (authority.as_str() != authority.host() && authority.port_u16().is_none())
    {
        return Err(invalid());
    }
    if authenticated
        && uri.scheme_str() == Some("http")
        && !uri
            .host()
            .and_then(|h| h.trim_matches(['[', ']']).parse::<std::net::IpAddr>().ok())
            .is_some_and(|ip| ip.is_loopback())
    {
        return Err(err(
            "bearer credentials require HTTPS (literal loopback IPs are the only HTTP exception)",
        ));
    }
    Ok(format!(
        "{}/api/v1/query_range",
        endpoint.trim_end_matches('/')
    ))
}

fn credential(name: &str) -> Result<String, ConnError> {
    if name.is_empty()
        || !name
            .bytes()
            .enumerate()
            .all(|(i, b)| b == b'_' || b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit()))
    {
        return Err(err(
            "bearer_token_env must be an environment/keychain identifier",
        ));
    }
    let token = eightball_secrets::get(name)
        .map_err(|_| err("cannot read bearer credential"))?
        .ok_or_else(|| err("bearer credential is not set"))?;
    // RFC 6750 b64token; also excludes header injection and accidental whitespace.
    let core = token.trim_end_matches('=');
    if core.is_empty()
        || !core
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~+/".contains(&b))
    {
        return Err(err("invalid bearer credential"));
    }
    Ok(token)
}

#[derive(Deserialize)]
struct Envelope {
    status: String,
    data: Option<Matrix>,
    #[serde(default)]
    warnings: Vec<String>,
    #[serde(default, rename = "isPartial", alias = "partial", alias = "is_partial")]
    is_partial: bool,
}

#[derive(Deserialize)]
struct Matrix {
    #[serde(rename = "resultType")]
    result_type: String,
    result: Vec<Series>,
    #[serde(default, rename = "isPartial", alias = "partial", alias = "is_partial")]
    is_partial: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Series {
    #[serde(deserialize_with = "labels")]
    metric: BTreeMap<String, String>,
    values: Vec<(f64, String)>,
}

fn labels<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, String>, D::Error> {
    struct Labels;
    impl<'de> serde::de::Visitor<'de> for Labels {
        type Value = BTreeMap<String, String>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("unique string labels")
        }

        fn visit_map<M: serde::de::MapAccess<'de>>(
            self,
            mut map: M,
        ) -> Result<Self::Value, M::Error> {
            let mut labels = BTreeMap::new();
            while let Some((key, value)) = map.next_entry::<String, String>()? {
                if labels.insert(key, value).is_some() {
                    return Err(serde::de::Error::custom("duplicate label name"));
                }
            }
            Ok(labels)
        }
    }
    deserializer.deserialize_map(Labels)
}

fn parse(body: &str, start: f64, end: f64) -> Result<Fetched, ConnError> {
    let response: Envelope =
        serde_json::from_str(body).map_err(|_| err("malformed matrix response"))?;
    if response.status != "success" {
        return Err(err("API query failed"));
    }
    if response.is_partial || !response.warnings.is_empty() {
        return Err(err(
            "query returned warnings or partial results; refusing incomplete data",
        ));
    }
    let matrix = response.data.ok_or_else(|| err("missing matrix data"))?;
    if matrix.is_partial {
        return Err(err(
            "query returned partial results; refusing incomplete data",
        ));
    }
    if matrix.result_type != "matrix" {
        return Err(err("unsupported resultType (expected matrix)"));
    }
    if matrix.result.len() > MAX_SERIES {
        return Err(err("response exceeds 1000 series"));
    }
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    let mut csv_bytes = "id,timestamp,value\n".len();
    for series in matrix.result {
        let id = serde_json::to_string(&series.metric).expect("string map JSON");
        if !seen.insert(id.clone()) {
            return Err(err("duplicate label set"));
        }
        let csv_id_bytes = id.len() + id.bytes().filter(|&b| b == b'"').count();
        let mut values = series.values;
        values.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut previous = None;
        for (timestamp, value) in values {
            if !timestamp.is_finite() || timestamp < start || timestamp > end {
                return Err(err("sample timestamp outside requested range"));
            }
            if previous == Some(timestamp) {
                return Err(err("duplicate timestamp in series"));
            }
            previous = Some(timestamp);
            let value = match value.as_str() {
                "NaN" | "+Inf" | "-Inf" => None,
                s if !s.is_empty() && s.trim() == s => Some(
                    s.parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .ok_or_else(|| err("malformed or nonfinite sample value"))?,
                ),
                _ => return Err(err("malformed sample value")),
            };
            if rows.len() >= MAX_SAMPLES {
                return Err(err("response exceeds 100000 samples"));
            }
            csv_bytes += csv_id_bytes
                + timestamp.to_string().len()
                + value.map_or(0, |v| v.to_string().len())
                + 5;
            if csv_bytes > MAX_CSV_BYTES {
                return Err(err("expanded CSV exceeds 32 MiB"));
            }
            rows.push((id.clone(), timestamp, value));
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut result = Fetched {
        source: "prometheus",
        name: "value".into(),
        description: "Prometheus query_range evaluations (not raw samples)".into(),
        labels: Vec::with_capacity(rows.len()),
        values: Vec::with_capacity(rows.len()),
        series_ids: Some(Vec::with_capacity(rows.len())),
        url: String::new(),
        units: None,
        adjustment: None,
        currency: None,
        frequency: None,
    };
    for (id, timestamp, value) in rows {
        result.series_ids.as_mut().expect("long format").push(id);
        result.labels.push(timestamp.to_string());
        result.values.push(value);
    }
    Ok(result)
}
