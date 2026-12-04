//! FX reference rates from Frankfurter (`api.frankfurter.dev`), an open-source service over the
//! ECB's daily euro foreign exchange reference rates: business days only, and the series starts
//! at the last business day on or before `from`.

use crate::{ConnError, Fetched, data_err, encode, fetched, json};

// api.frankfurter.app answers 301 to this host.
const URL: &str = "https://api.frankfurter.dev/v1/";

pub(super) fn fetch(base: &str, quote: &str, from: &str, to: &str) -> Result<Fetched, ConnError> {
    let url = format!(
        "{URL}{}..{}?from={}&to={}",
        encode(from),
        encode(to),
        encode(base),
        encode(quote)
    );
    parse_frankfurter(base, quote, &crate::get("fx", &url, &url)?).map(|f| Fetched { url, ..f })
}

/// Parse a Frankfurter time-series response (`rates: {date: {QUOTE: rate}}`).
pub fn parse_frankfurter(base: &str, quote: &str, body: &str) -> Result<Fetched, ConnError> {
    let v = json("Frankfurter", body)?;
    if let Some(m) = v["message"].as_str() {
        return Err(data_err("Frankfurter", m.to_string()));
    }
    let (base, quote) = (base.to_ascii_uppercase(), quote.to_ascii_uppercase());
    let rates = v["rates"]
        .as_object()
        .ok_or_else(|| data_err("Frankfurter", "no rates in response"))?;
    let rows: Vec<(String, Option<f64>)> = rates
        .iter()
        .map(|(d, r)| (d.clone(), r[quote.as_str()].as_f64()))
        .collect();
    if rows.is_empty() || rows.iter().all(|(_, v)| v.is_none()) {
        return Err(data_err(
            "Frankfurter",
            format!("no {base}/{quote} rates (check the currency codes and dates)"),
        ));
    }
    let mut f = fetched(
        "fx",
        &format!("{base}_{quote}"),
        format!("{quote} per {base}, ECB reference rate (Frankfurter)"),
        rows,
    );
    f.units = Some(format!("{quote} per {base}"));
    f.currency = Some(quote);
    f.frequency = Some("daily (business days)".into());
    Ok(f)
}
