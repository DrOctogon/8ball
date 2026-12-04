//! US Treasury Fiscal Data (`api.fiscaldata.treasury.gov`): one numeric field by date,
//! following `links.next` pagination.

use crate::{ConnError, Fetched, data_err, encode, fetched, json};

const BASE: &str = "https://api.fiscaldata.treasury.gov/services/api/fiscal_service/";
const MAX_PAGES: usize = 100;

/// One page of rows and the relative `links.next` query (e.g. `&page%5Bnumber%5D=2&…`).
pub struct TreasuryPage {
    pub rows: Vec<(String, Option<f64>)>,
    pub label: Option<String>,
    pub next: Option<String>,
}

pub(super) fn fetch(
    dataset: &str,
    field: &str,
    date_field: &str,
    filter: Option<&str>,
) -> Result<Fetched, ConnError> {
    let dataset = dataset.trim_matches('/');
    if dataset.is_empty()
        || dataset.contains("//")
        || !dataset
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'/')
    {
        return Err(data_err(
            "US Treasury",
            "dataset must be an endpoint path such as v2/accounting/od/avg_interest_rates",
        ));
    }
    let mut base = format!(
        "{BASE}{dataset}?fields={},{}",
        encode(date_field),
        encode(field)
    );
    if let Some(f) = filter {
        base.push_str("&filter=");
        base.push_str(&encode_filter(f));
    }
    let mut url = format!("{base}&page%5Bsize%5D=10000");
    let mut rows = Vec::new();
    let mut label = None;
    for _ in 0..MAX_PAGES {
        let page = parse_treasury_page(field, date_field, &crate::get("treasury", &url, &url)?)?;
        rows.extend(page.rows);
        label = label.or(page.label);
        match page.next {
            None => {
                return treasury_fetched(dataset, field, date_field, filter.is_some(), label, rows)
                    .map(|f| Fetched { url: base, ..f });
            }
            Some(next) => url = format!("{base}{next}"),
        }
    }
    Err(data_err(
        "US Treasury",
        format!("more than {MAX_PAGES} pages; add a filter to narrow the request"),
    ))
}

/// Keep Fiscal Data filter syntax (`field:eq:value,field:gte:value`, `in:(a,b)`) and
/// already-encoded `%20`; encode anything else (spaces, `&`, `#`, …).
fn encode_filter(f: &str) -> String {
    f.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' => (b as char).to_string(),
            b'-' | b'.' | b'_' | b'~' | b':' | b',' | b'%' | b'(' | b')' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Parse one Fiscal Data JSON page. Values are strings; `"null"` is missing.
pub fn parse_treasury_page(
    field: &str,
    date_field: &str,
    body: &str,
) -> Result<TreasuryPage, ConnError> {
    let v = json("US Treasury", body)?;
    if let Some(m) = v["message"].as_str().or(v["error"].as_str()) {
        return Err(data_err("US Treasury", m.to_string()));
    }
    let data = v["data"]
        .as_array()
        .ok_or_else(|| data_err("US Treasury", "no data in response"))?;
    let rows = data
        .iter()
        .map(|r| {
            let date = r[date_field].as_str().ok_or_else(|| {
                data_err("US Treasury", format!("row without a '{date_field}' value"))
            })?;
            Ok((date.to_string(), r[field].as_str().and_then(crate::num)))
        })
        .collect::<Result<_, ConnError>>()?;
    Ok(TreasuryPage {
        rows,
        label: v["meta"]["labels"][field].as_str().map(str::to_string),
        next: v["links"]["next"]
            .as_str()
            .filter(|n| !n.is_empty())
            .map(str::to_string),
    })
}

/// Combine all pages; several rows on one date mean the filter does not pick one series.
pub fn treasury_fetched(
    dataset: &str,
    field: &str,
    date_field: &str,
    filtered: bool,
    label: Option<String>,
    mut rows: Vec<(String, Option<f64>)>,
) -> Result<Fetched, ConnError> {
    if rows.is_empty() {
        return Err(data_err(
            "US Treasury",
            "no rows (check the dataset and filter)",
        ));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    if let Some(w) = rows.windows(2).find(|w| w[0].0 == w[1].0) {
        let n = rows.iter().filter(|r| r.0 == w[0].0).count();
        return Err(data_err(
            "US Treasury",
            format!(
                "{n} rows share {date_field} {}: {} the filter so one row remains per date \
                 (e.g. security_desc:eq:Treasury%20Bills)",
                w[0].0,
                if filtered { "narrow" } else { "add" }
            ),
        ));
    }
    let description = format!(
        "{} (US Treasury {dataset})",
        label.as_deref().unwrap_or(field)
    );
    Ok(fetched("us_treasury", field, description, rows))
}

#[cfg(test)]
mod tests {
    #[test]
    fn filter_encoding_keeps_syntax() {
        assert_eq!(
            super::encode_filter("security_desc:eq:Treasury Bills,record_date:gte:2024-01-01"),
            "security_desc:eq:Treasury%20Bills,record_date:gte:2024-01-01"
        );
        assert_eq!(
            super::encode_filter("security_desc:in:(Treasury%20Bills,A&B)"),
            "security_desc:in:(Treasury%20Bills,A%26B)"
        );
    }
}
