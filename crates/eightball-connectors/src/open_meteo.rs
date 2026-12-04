//! Open-Meteo daily weather (historical archive or forecast) for one variable, e.g.
//! `temperature_2m_mean`. The free API is for non-commercial use; with `OPEN_METEO_API_KEY`
//! the customer endpoints are used (the key never appears in the reported URL).

use serde::{Deserialize, Serialize};

use crate::{ConnError, Fetched, data_err, encode, fetched, json};

const NAME: &str = "Open-Meteo";
const OPEN_METEO_KEY: &str = "OPEN_METEO_API_KEY";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenMeteoKind {
    /// Historical reanalysis (from 1940).
    #[default]
    Archive,
    /// Weather forecast (up to 16 days ahead, a few months back).
    Forecast,
}

pub(super) fn fetch(
    lat: f64,
    lon: f64,
    variable: &str,
    start: &str,
    end: &str,
    kind: OpenMeteoKind,
) -> Result<Fetched, ConnError> {
    crate::date_range(NAME, start, end)?;
    let key =
        eightball_secrets::get(OPEN_METEO_KEY).map_err(|e| ConnError::Secret(e.to_string()))?;
    let shown = format!(
        "{}?latitude={lat}&longitude={lon}&start_date={start}&end_date={end}&daily={}&timezone=UTC",
        endpoint(kind, key.is_some()),
        encode(variable)
    );
    let body = match &key {
        Some(k) => crate::get(
            "open_meteo",
            &format!("{shown}&apikey={}", encode(k)),
            &shown,
        )?,
        None => crate::get("open_meteo", &shown, &shown)?,
    };
    parse_open_meteo(variable, kind, lat, lon, &body).map(|f| Fetched { url: shown, ..f })
}

/// Paid keys only work on the `customer-` hosts.
fn endpoint(kind: OpenMeteoKind, keyed: bool) -> &'static str {
    match (kind, keyed) {
        (OpenMeteoKind::Archive, false) => "https://archive-api.open-meteo.com/v1/archive",
        (OpenMeteoKind::Archive, true) => "https://customer-archive-api.open-meteo.com/v1/archive",
        (OpenMeteoKind::Forecast, false) => "https://api.open-meteo.com/v1/forecast",
        (OpenMeteoKind::Forecast, true) => "https://customer-api.open-meteo.com/v1/forecast",
    }
}

/// Parse an Open-Meteo response with one `daily` variable (`null` is missing).
pub fn parse_open_meteo(
    variable: &str,
    kind: OpenMeteoKind,
    lat: f64,
    lon: f64,
    body: &str,
) -> Result<Fetched, ConnError> {
    let v = json(NAME, body)?;
    if v["error"].as_bool() == Some(true) {
        return Err(data_err(
            NAME,
            v["reason"].as_str().unwrap_or("request failed").to_string(),
        ));
    }
    let times = v["daily"]["time"]
        .as_array()
        .ok_or_else(|| data_err(NAME, "no daily data in response"))?;
    let values = v["daily"][variable]
        .as_array()
        .ok_or_else(|| data_err(NAME, format!("no daily '{variable}' in response")))?;
    if times.len() != values.len() {
        return Err(data_err(NAME, "daily time and values differ in length"));
    }
    let rows = times
        .iter()
        .zip(values)
        .map(|(t, x)| {
            let t = t
                .as_str()
                .ok_or_else(|| data_err(NAME, "daily time is not a date"))?;
            Ok((t.to_string(), x.as_f64()))
        })
        .collect::<Result<_, ConnError>>()?;
    let description = format!(
        "{variable} at {lat},{lon} (Open-Meteo {})",
        match kind {
            OpenMeteoKind::Archive => "archive",
            OpenMeteoKind::Forecast => "forecast",
        }
    );
    let mut f = fetched("open_meteo", variable, description, rows);
    f.units = v["daily_units"][variable].as_str().map(str::to_string);
    f.frequency = Some("daily".into());
    Ok(f)
}

/// Whether a paid Open-Meteo key is available (without it, the free tier is non-commercial).
pub fn open_meteo_has_key() -> bool {
    matches!(eightball_secrets::get(OPEN_METEO_KEY), Ok(Some(_)))
}

#[cfg(test)]
mod tests {
    use super::{OpenMeteoKind, endpoint};

    #[test]
    fn a_key_selects_the_customer_endpoints() {
        assert_eq!(
            endpoint(OpenMeteoKind::Archive, true),
            "https://customer-archive-api.open-meteo.com/v1/archive"
        );
        assert_eq!(
            endpoint(OpenMeteoKind::Forecast, true),
            "https://customer-api.open-meteo.com/v1/forecast"
        );
        assert_eq!(
            endpoint(OpenMeteoKind::Forecast, false),
            "https://api.open-meteo.com/v1/forecast"
        );
    }
}
