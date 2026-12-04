//! A CSV or JSON file at a user-chosen HTTPS URL (Our World in Data, open-data portals,
//! one-off files). The user is responsible for the publisher's terms. URLs carrying
//! credentials (userinfo or key-like query parameters) are refused so none reach a snapshot.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{ConnError, Fetched, data_err, fetched, json};

const NAME: &str = "URL source";

/// Query parameter names refused as credentials (after lower-casing, `-` → `_`).
const SECRET_PARAMS: &[&str] = &["key", "sig"];
const SECRET_PARTS: &[&str] = &[
    "token",
    "apikey",
    "api_key",
    "password",
    "secret",
    "signature",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UrlFormat {
    Csv,
    Json,
}

pub(super) fn fetch(
    url: &str,
    format: UrlFormat,
    json_path: Option<&str>,
    time: &str,
    value: &str,
) -> Result<Fetched, ConnError> {
    check_source_url(url)?;
    let body = crate::get("url", url, url)?;
    let f = match format {
        UrlFormat::Csv => parse_url_csv(time, value, &body)?,
        UrlFormat::Json => parse_url_json(json_path, time, value, &body)?,
    };
    Ok(Fetched {
        description: format!("{value} from {url}"),
        url: url.to_string(),
        ..f
    })
}

/// `https://` only (`http://` only for localhost), no userinfo and no credential-like query
/// parameters. Errors never repeat the URL.
pub fn check_source_url(url: &str) -> Result<(), ConnError> {
    let bad = |m: String| Err(data_err(NAME, m));
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return bad("the URL must not contain spaces or control characters".into());
    }
    let lower = url.to_ascii_lowercase();
    let (secure, rest) = match (
        lower.strip_prefix("https://"),
        lower.strip_prefix("http://"),
    ) {
        (Some(rest), _) => (true, rest),
        (None, Some(rest)) => (false, rest),
        _ => return bad("the URL must start with https://".into()),
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return bad("the URL must not contain a user name or password".into());
    }
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    };
    if host.is_empty() {
        return bad("the URL has no host".into());
    }
    if !secure && !matches!(host, "localhost" | "127.0.0.1" | "::1") {
        return bad("the URL must use https:// (http:// is allowed only for localhost)".into());
    }
    let query = rest
        .split_once('?')
        .map_or("", |(_, q)| q.split('#').next().unwrap_or_default());
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let name = percent_decode(pair.split('=').next().unwrap_or_default()).replace('-', "_");
        if SECRET_PARAMS.contains(&name.as_str()) || SECRET_PARTS.iter().any(|p| name.contains(p)) {
            return bad(format!(
                "the URL has a credential-like query parameter '{name}'; snapshots would store it. \
                 Use a source with a key setting, or download the file yourself"
            ));
        }
    }
    Ok(())
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = b
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b[i], hex) {
            (b'%', Some(x)) => {
                out.push(x);
                i += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                i += 1;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Rows of a CSV file with a header, picking the `time` and `value` columns by name.
pub fn parse_url_csv(time: &str, value: &str, body: &str) -> Result<Fetched, ConnError> {
    let err = |m: String| data_err(NAME, m);
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(body.trim_start_matches('\u{feff}').as_bytes());
    let header = reader
        .headers()
        .map_err(|e| err(format!("unreadable CSV: {e}")))?
        .clone();
    let column = |name: &str| {
        header.iter().position(|h| h.trim() == name).ok_or_else(|| {
            let names: Vec<&str> = header.iter().map(str::trim).collect();
            err(format!(
                "no column '{name}' (columns: {})",
                names.join(", ")
            ))
        })
    };
    let (t, v) = (column(time)?, column(value)?);
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| err(format!("unreadable CSV: {e}")))?;
        let label = time_label(time, record.get(t).unwrap_or_default())?;
        rows.push((label, crate::num(record.get(v).unwrap_or_default())));
    }
    finish(time, value, rows)
}

/// Rows of a JSON array of objects (at `json_path`, e.g. `data.items[*]`), reading the
/// `time` and `value` fields. Values may be numbers or numeric strings.
pub fn parse_url_json(
    json_path: Option<&str>,
    time: &str,
    value: &str,
    body: &str,
) -> Result<Fetched, ConnError> {
    let root = json(NAME, body)?;
    let records = select(&root, json_path.unwrap_or_default())?;
    let mut rows = Vec::with_capacity(records.len());
    for (i, r) in records.iter().enumerate() {
        let obj = r
            .as_object()
            .ok_or_else(|| data_err(NAME, format!("item {i} is not an object")))?;
        let t = match obj.get(time) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => return Err(data_err(NAME, format!("item {i} has no '{time}' field"))),
        };
        let x = match obj.get(value) {
            Some(Value::Number(n)) => n.as_f64(),
            Some(Value::String(s)) => crate::num(s),
            _ => None,
        };
        rows.push((time_label(time, &t)?, x));
    }
    finish(time, value, rows)
}

fn finish(time: &str, value: &str, rows: Vec<(String, Option<f64>)>) -> Result<Fetched, ConnError> {
    if rows.is_empty() {
        return Err(data_err(NAME, "no rows"));
    }
    Ok(fetched("url", value, format!("{value} by {time}"), rows))
}

/// Times must be ISO-like (`2024`, `2024-03`, `2024-03-01`, `2024-03-01T05:00`) so rows sort
/// by date.
fn time_label(column: &str, raw: &str) -> Result<String, ConnError> {
    let t = raw.trim();
    let b = t.as_bytes();
    let iso = b.len() >= 4
        && b[..4].iter().all(u8::is_ascii_digit)
        && b.get(4).is_none_or(|c| !c.is_ascii_digit());
    if iso {
        Ok(t.to_string())
    } else {
        Err(data_err(
            NAME,
            format!("time '{t}' in '{column}' is not an ISO date (YYYY, YYYY-MM, YYYY-MM-DD, …)"),
        ))
    }
}

/// Follow a dotted path with `[n]` and `[*]` steps; an array at the end is its items.
fn select<'a>(root: &'a Value, path: &str) -> Result<Vec<&'a Value>, ConnError> {
    let bad = |m: String| data_err(NAME, format!("json_path '{path}': {m}"));
    let mut current = vec![root];
    for segment in path.split('.').filter(|_| !path.is_empty()) {
        let name_end = segment.find('[').unwrap_or(segment.len());
        let (name, mut steps) = segment.split_at(name_end);
        if name.is_empty() && steps.is_empty() {
            return Err(bad("empty step".into()));
        }
        if !name.is_empty() {
            current = current
                .into_iter()
                .map(|v| v.get(name).ok_or_else(|| bad(format!("no field '{name}'"))))
                .collect::<Result<_, _>>()?;
        }
        while !steps.is_empty() {
            let close = steps
                .find(']')
                .filter(|_| steps.starts_with('['))
                .ok_or_else(|| bad(format!("bad step '{segment}'")))?;
            let index = &steps[1..close];
            steps = &steps[close + 1..];
            current = if index == "*" {
                current
                    .into_iter()
                    .map(|v| v.as_array().ok_or_else(|| bad("[*] on a non-array".into())))
                    .collect::<Result<Vec<_>, _>>()?
                    .into_iter()
                    .flatten()
                    .collect()
            } else {
                let n: usize = index
                    .parse()
                    .map_err(|_| bad(format!("bad index '[{index}]'")))?;
                current
                    .into_iter()
                    .map(|v| v.get(n).ok_or_else(|| bad(format!("no item [{n}]"))))
                    .collect::<Result<_, _>>()?
            };
        }
    }
    match current.as_slice() {
        [Value::Array(items)] => Ok(items.iter().collect()),
        _ => Ok(current),
    }
}

#[cfg(test)]
mod tests {
    use super::{check_source_url, select};
    use serde_json::json;

    #[test]
    fn url_safety() {
        for ok in [
            "https://ourworldindata.org/grapher/co2.csv?v=1&csvType=filtered&country=~GBR",
            "https://data.ny.gov/resource/nqur-w4p7.csv?$select=date,x&$limit=5000",
            "http://127.0.0.1:8080/x.csv",
            "http://localhost/x.json",
            "HTTPS://Example.org/Data.csv#top",
            "https://example.org/x.csv?monkey=1&sort_by=date",
        ] {
            assert!(check_source_url(ok).is_ok(), "{ok}");
        }
        for (bad, why) in [
            ("ftp://example.org/x.csv", "https://"),
            ("http://example.org/x.csv", "https://"),
            ("http://127.0.0.1.example.org/x.csv", "https://"),
            ("https://user:pw@example.org/x.csv", "user name"),
            ("https://example.org@evil.test/x.csv", "user name"),
            ("https://example.org/x.csv?api_key=SECRET1", "'api_key'"),
            ("https://example.org/x.csv?a=1&apiKey=SECRET1", "'apikey'"),
            ("https://example.org/x.csv?KEY=SECRET1", "'key'"),
            (
                "https://example.org/x.csv?access_token=SECRET1",
                "'access_token'",
            ),
            ("https://example.org/x.csv?x-api-key=SECRET1", "'x_api_key'"),
            ("https://example.org/x.csv?password=SECRET1", "'password'"),
            (
                "https://example.org/x.csv?client_secret=SECRET1",
                "'client_secret'",
            ),
            ("https://example.org/x.csv?sig=SECRET1", "'sig'"),
            (
                "https://blob.example/x.csv?X-Amz-Signature=SECRET1",
                "'x_amz_signature'",
            ),
            ("https://example.org/x.csv?api%5Fkey=SECRET1", "'api_key'"),
            ("https://example.org/x .csv", "spaces"),
            ("https:///x.csv", "no host"),
        ] {
            let e = check_source_url(bad).unwrap_err().to_string();
            assert!(e.contains(why), "{bad}: {e}");
            assert!(!e.contains("SECRET1"), "{bad}: {e}");
        }
    }

    #[test]
    fn json_paths() {
        let v = json!({"data": {"items": [{"t": 1}, {"t": 2}], "pages": [[{"t": 3}], [{"t": 4}]]}});
        let t = |p: &str| -> Vec<i64> {
            select(&v, p)
                .unwrap()
                .iter()
                .map(|x| x["t"].as_i64().unwrap())
                .collect()
        };
        assert_eq!(t("data.items"), [1, 2]);
        assert_eq!(t("data.items[*]"), [1, 2]);
        assert_eq!(t("data.items[1]"), [2]);
        assert_eq!(t("data.pages[*][*]"), [3, 4]);
        assert_eq!(t("data.pages[1]"), [4]);
        assert_eq!(select(&json!([{"t": 5}]), "").unwrap().len(), 1);
        for bad in [
            "data.nope",
            "data.items[9]",
            "data.items[x]",
            "data..items",
            "data[*]",
            "data.items[0",
        ] {
            assert!(select(&v, bad).is_err(), "{bad}");
        }
    }
}
