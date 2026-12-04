//! US Bureau of Labor Statistics public API v2. Without `BLS_API_KEY` a request covers at
//! most 10 years (20 with a key), so longer ranges are fetched in chunks. Labels are period
//! starts (`M03` → `YYYY-03-01`, `Q02` → `YYYY-04-01`, `A01` → `YYYY-01-01`); annual averages
//! (`M13`, `Q05`, `S03`) are dropped.

use serde_json::Value;

use crate::{ConnError, Fetched, data_err, encode, fetched, json};

const URL: &str = "https://api.bls.gov/publicAPI/v2/timeseries/data/";

pub(super) fn fetch(
    series: &str,
    start_year: Option<u16>,
    end_year: Option<u16>,
) -> Result<Fetched, ConnError> {
    let key =
        eightball_secrets::get("BLS_API_KEY").map_err(|e| ConnError::Secret(e.to_string()))?;
    let shown = format!("{URL}{}", encode(series));
    let chunk: u16 = if key.is_some() { 20 } else { 10 };
    // Without years BLS returns its default window (the latest three years).
    let ranges: Vec<Option<(u16, u16)>> = if start_year.is_none() && end_year.is_none() {
        vec![None]
    } else {
        let end = end_year.unwrap_or_else(current_year);
        // An end year alone gets BLS's default three-year window.
        let start = start_year.unwrap_or(end.saturating_sub(2));
        if start > end {
            return Err(data_err("BLS", "start_year is after end_year"));
        }
        (start..=end)
            .step_by(chunk.into())
            .map(|s| Some((s, end.min(s.saturating_add(chunk - 1)))))
            .collect()
    };
    let mut rows = Vec::new();
    let mut messages = Vec::new();
    for range in ranges {
        let body = match &key {
            None => {
                let url = match range {
                    Some((s, e)) => format!("{shown}?startyear={s}&endyear={e}"),
                    None => shown.clone(),
                };
                crate::get("bls", &url, &url)?
            }
            Some(k) => {
                let mut payload = serde_json::json!({"seriesid": [series], "registrationkey": k});
                if let Some((s, e)) = range {
                    payload["startyear"] = s.to_string().into();
                    payload["endyear"] = e.to_string().into();
                }
                // The key travels only in the POST body; keep it out of any echoed error text.
                crate::send("bls", URL, &shown, &[], Some(&payload.to_string())).map_err(|e| {
                    match e {
                        ConnError::Http { url, message } => ConnError::Http {
                            url,
                            message: message.replace(k.as_str(), "***"),
                        },
                        other => other,
                    }
                })?
            }
        };
        let (chunk_rows, chunk_messages) = bls_rows(&body)?;
        rows.extend(chunk_rows);
        messages.extend(chunk_messages);
    }
    finish(series, rows, &messages).map(|f| Fetched { url: shown, ..f })
}

/// Parse one BLS v2 JSON response for a single series.
pub fn parse_bls(series: &str, body: &str) -> Result<Fetched, ConnError> {
    let (rows, messages) = bls_rows(body)?;
    finish(series, rows, &messages)
}

fn finish(
    series: &str,
    rows: Vec<(String, Option<f64>)>,
    messages: &[String],
) -> Result<Fetched, ConnError> {
    if rows.is_empty() {
        let why = if messages.is_empty() {
            "no data".to_string()
        } else {
            messages.join("; ")
        };
        return Err(data_err("BLS", format!("series {series}: {why}")));
    }
    Ok(fetched("bls", series, format!("BLS series {series}"), rows))
}

type Rows = Vec<(String, Option<f64>)>;

fn bls_rows(body: &str) -> Result<(Rows, Vec<String>), ConnError> {
    let v = json("BLS", body)?;
    let messages: Vec<String> = v["message"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    if v["status"].as_str() != Some("REQUEST_SUCCEEDED") {
        let status = v["status"].as_str().unwrap_or("unexpected response");
        return Err(data_err(
            "BLS",
            format!("{status}: {}", messages.join("; ")),
        ));
    }
    let mut rows = Vec::new();
    for o in v["Results"]["series"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|s| s["data"].as_array().into_iter().flatten())
    {
        let year = o["year"].as_str().unwrap_or_default();
        let period = o["period"].as_str().unwrap_or_default();
        let Some(label) = bls_period(year, period)? else {
            continue;
        };
        rows.push((label, o["value"].as_str().and_then(crate::num)));
    }
    Ok((rows, messages))
}

/// Period start as `YYYY-MM-DD`; `None` for annual averages.
fn bls_period(year: &str, period: &str) -> Result<Option<String>, ConnError> {
    let bad = || data_err("BLS", format!("unsupported period {year} {period}"));
    if year.len() != 4 || !year.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad());
    }
    let n: u32 = period
        .get(1..)
        .and_then(|n| n.parse().ok())
        .ok_or_else(bad)?;
    let month = match (period.as_bytes().first(), n) {
        (Some(b'M'), 1..=12) => n,
        (Some(b'Q'), 1..=4) => 3 * n - 2,
        (Some(b'S'), 1..=2) => 6 * n - 5,
        (Some(b'A'), 1) => 1,
        (Some(b'M'), 13) | (Some(b'Q'), 5) | (Some(b'S'), 3) => return Ok(None),
        _ => return Err(bad()),
    };
    Ok(Some(format!("{year}-{month:02}-01")))
}

fn current_year() -> u16 {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    crate::date_from_millis(ms)[..4].parse().unwrap_or(2000)
}

#[cfg(test)]
mod tests {
    use super::bls_period;

    #[test]
    fn periods() {
        let p = |y, p| bls_period(y, p).unwrap();
        assert_eq!(p("2024", "M01").as_deref(), Some("2024-01-01"));
        assert_eq!(p("2024", "M12").as_deref(), Some("2024-12-01"));
        assert_eq!(p("2024", "Q03").as_deref(), Some("2024-07-01"));
        assert_eq!(p("2024", "S02").as_deref(), Some("2024-07-01"));
        assert_eq!(p("2024", "A01").as_deref(), Some("2024-01-01"));
        for avg in ["M13", "Q05", "S03"] {
            assert_eq!(p("2024", avg), None);
        }
        assert!(bls_period("2024", "X01").is_err());
        assert!(bls_period("2024", "M14").is_err());
    }
}
