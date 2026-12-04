//! U.S. Energy Information Administration API v2: one data column of a route, narrowed by
//! facets to one series, read in pages of 5,000 rows. Needs the free `EIA_API_KEY`.
//! Labels: `2024` → `2024-01-01`, `2024-03` → `2024-03-01`, `2024-Q2` → `2024-04-01`, dates
//! as is, hourly `2024-03-01T05` kept as is.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::{ConnError, Fetched, data_err, encode, fetched, json};

const NAME: &str = "EIA";
const PAGE: usize = 5000;
const MAX_PAGES: usize = 100;
const MAX_LISTED_SERIES: usize = 5;

/// One page: its rows and the total row count of the query.
pub struct EiaPage {
    pub total: usize,
    pub rows: Vec<Map<String, Value>>,
}

/// Facets as a map (`{stateid: CO}`) or a list of pairs (`[[stateid, CO]]`).
pub(crate) fn facets<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Vec<(String, String)>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Facets {
        Map(BTreeMap<String, String>),
        List(Vec<(String, String)>),
    }
    Facets::deserialize(d).map(|f| match f {
        Facets::Map(m) => m.into_iter().collect(),
        Facets::List(l) => l,
    })
}

pub(super) fn fetch(
    route: &str,
    frequency: &str,
    facets: &[(String, String)],
    data_column: &str,
    start: Option<&str>,
    end: Option<&str>,
) -> Result<Fetched, ConnError> {
    let route = route.trim_matches('/');
    let route = route.strip_suffix("/data").unwrap_or(route);
    if route.is_empty()
        || route.contains("//")
        || !route
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'/'))
    {
        return Err(data_err(
            NAME,
            "route must be an API v2 path such as electricity/retail-sales",
        ));
    }
    let key = crate::key(
        "EIA_API_KEY",
        "eia",
        "EIA",
        "https://www.eia.gov/opendata/register.php",
    )?;
    let mut query = format!(
        "frequency={}&data%5B0%5D={}",
        encode(frequency),
        encode(data_column)
    );
    for (k, v) in facets {
        query.push_str(&format!("&facets%5B{}%5D%5B%5D={}", encode(k), encode(v)));
    }
    for (name, value) in [("start", start), ("end", end)] {
        if let Some(value) = value {
            query.push_str(&format!("&{name}={}", encode(value)));
        }
    }
    query.push_str(&format!(
        "&sort%5B0%5D%5Bcolumn%5D=period&sort%5B0%5D%5Bdirection%5D=asc&length={PAGE}"
    ));
    let base = format!("https://api.eia.gov/v2/{route}/data/");
    let shown = format!("{base}?{query}");
    let mut rows = Vec::new();
    for _ in 0..MAX_PAGES {
        let offset = rows.len();
        let url = format!("{base}?api_key={}&{query}&offset={offset}", encode(&key));
        let page = parse_eia_page(&crate::get(
            "eia",
            &url,
            &format!("{shown}&offset={offset}"),
        )?)?;
        let done = page.rows.is_empty() || offset + page.rows.len() >= page.total;
        rows.extend(page.rows);
        if done {
            return eia_fetched(route, frequency, facets, data_column, &rows)
                .map(|f| Fetched { url: shown, ..f });
        }
    }
    Err(data_err(
        NAME,
        format!(
            "more than {} rows; narrow the request with facets, start or end",
            PAGE * MAX_PAGES
        ),
    ))
}

/// Parse one API v2 data page.
pub fn parse_eia_page(body: &str) -> Result<EiaPage, ConnError> {
    let v = json(NAME, body)?;
    if let Some(e) = v.get("error") {
        let message = e["message"]
            .as_str()
            .or(e.as_str())
            .unwrap_or("request failed");
        return Err(data_err(NAME, message.to_string()));
    }
    let response = &v["response"];
    let rows = response["data"]
        .as_array()
        .ok_or_else(|| data_err(NAME, "no data in response"))?
        .iter()
        .map(|r| r.as_object().cloned().unwrap_or_default())
        .collect();
    // `total` is a string in API v2.1 responses.
    let total = response["total"]
        .as_u64()
        .or_else(|| response["total"].as_str().and_then(|t| t.parse().ok()))
        .unwrap_or(0) as usize;
    Ok(EiaPage { total, rows })
}

/// Combine all pages into one series; several rows per period mean the facets leave more
/// than one series, and the error lists them.
pub fn eia_fetched(
    route: &str,
    frequency: &str,
    facets: &[(String, String)],
    data_column: &str,
    rows: &[Map<String, Value>],
) -> Result<Fetched, ConnError> {
    if rows.is_empty() {
        return Err(data_err(
            NAME,
            "no rows (check the route, frequency, facets and dates)",
        ));
    }
    let mut periods = BTreeSet::new();
    if rows.iter().any(|r| !periods.insert(text(&r["period"]))) {
        return Err(several_series(data_column, rows));
    }
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let period = text(&r["period"]);
        let label = eia_period(&period)
            .ok_or_else(|| data_err(NAME, format!("unsupported period '{period}'")))?;
        let value = match &r[data_column] {
            Value::Number(n) => n.as_f64(),
            Value::String(s) => crate::num(s),
            _ => None,
        };
        out.push((label, value));
    }
    let units = rows.iter().find_map(|r| {
        r.get(&format!("{data_column}-units"))
            .or_else(|| r.get("units"))
            .and_then(Value::as_str)
            .filter(|u| !u.is_empty())
            .map(str::to_string)
    });
    let mut description = format!("EIA {route} {data_column}");
    if !facets.is_empty() {
        let list: Vec<String> = facets.iter().map(|(k, v)| format!("{k}={v}")).collect();
        description.push_str(&format!(" ({})", list.join(", ")));
    }
    let mut f = fetched("eia", data_column, description, out);
    f.units = units;
    f.frequency = Some(frequency.to_string());
    Ok(f)
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// List the distinct facet combinations: the id columns (not names, descriptions or units)
/// that vary between rows.
fn several_series(data_column: &str, rows: &[Map<String, Value>]) -> ConnError {
    let is_facet = |k: &str| {
        let k = k.to_ascii_lowercase();
        k != "period"
            && k != data_column.to_ascii_lowercase()
            && !k.ends_with("units")
            && !k.ends_with("name")
            && !k.ends_with("description")
    };
    let varying: Vec<&String> = rows[0]
        .keys()
        .filter(|k| is_facet(k) && rows.iter().any(|r| r.get(*k) != rows[0].get(*k)))
        .collect();
    let mut combos = BTreeSet::new();
    for r in rows {
        let combo: Vec<String> = varying
            .iter()
            .map(|k| format!("{k}={}", text(&r[k.as_str()])))
            .collect();
        combos.insert(combo.join(" "));
    }
    let listed: Vec<&String> = combos.iter().take(MAX_LISTED_SERIES).collect();
    data_err(
        NAME,
        format!(
            "the facets leave {} series per period ({}{}); add facets so one remains",
            combos.len(),
            listed
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join("; "),
            if combos.len() > MAX_LISTED_SERIES {
                "; …"
            } else {
                ""
            }
        ),
    )
}

/// Period start as `YYYY-MM-DD`; hourly periods (`YYYY-MM-DDTHH`) are kept.
fn eia_period(p: &str) -> Option<String> {
    if p.len() > 10 && p.as_bytes()[10] == b'T' {
        return crate::day_number(&p[..10]).map(|_| p.to_string());
    }
    crate::sdmx::sdmx_period(p)
}

#[cfg(test)]
mod tests {
    use super::eia_period;

    #[test]
    fn periods() {
        for (p, want) in [
            ("2024", "2024-01-01"),
            ("2024-03", "2024-03-01"),
            ("2024-03-15", "2024-03-15"),
            ("2024-Q2", "2024-04-01"),
            ("2024-03-01T05", "2024-03-01T05"),
        ] {
            assert_eq!(eia_period(p).as_deref(), Some(want), "{p}");
        }
        for bad in ["", "24", "2024-13", "2024-02-30T05"] {
            assert_eq!(eia_period(bad), None, "{bad}");
        }
    }
}
