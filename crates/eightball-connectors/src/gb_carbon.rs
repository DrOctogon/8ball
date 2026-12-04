//! Great Britain grid carbon intensity (National Energy System Operator, Carbon Intensity
//! API): half-hourly `actual` values (the `forecast` where no actual is published yet)
//! averaged per UTC day, read in 14-day requests.

use std::collections::BTreeMap;

use crate::{ConnError, Fetched, data_err, fetched, json};

const NAME: &str = "GB carbon intensity";
const BASE: &str = "https://api.carbonintensity.org.uk/intensity";
const CHUNK_DAYS: i64 = 14;

pub(super) fn fetch(from: &str, to: &str) -> Result<Fetched, ConnError> {
    let (first, last) = crate::date_range(NAME, from, to)?;
    // The API returns the periods ending in [start, end]: start at 00:00Z of the first day
    // and end at 00:00Z after the last so every half hour of the range is included.
    let url = |a: i64, b: i64| {
        format!(
            "{BASE}/{}T00:00Z/{}T00:00Z",
            crate::date_from_days(a),
            crate::date_from_days(b + 1)
        )
    };
    let mut bodies = Vec::new();
    for a in (first..=last).step_by(CHUNK_DAYS as usize) {
        let u = url(a, last.min(a + CHUNK_DAYS - 1));
        bodies.push(crate::get("gb_carbon", &u, &u)?);
    }
    let bodies: Vec<&str> = bodies.iter().map(String::as_str).collect();
    parse_gb_carbon(from, to, &bodies).map(|f| Fetched {
        url: url(first, last),
        ..f
    })
}

/// Daily means for `from..=to` (UTC days) from one or more API responses; a half hour
/// present in two responses counts once.
pub fn parse_gb_carbon(from: &str, to: &str, bodies: &[&str]) -> Result<Fetched, ConnError> {
    let mut half_hours: BTreeMap<String, (Option<f64>, Option<f64>)> = BTreeMap::new();
    for body in bodies {
        let v = json(NAME, body)?;
        if let Some(m) = v["error"]["message"].as_str() {
            return Err(data_err(NAME, m.to_string()));
        }
        let data = v["data"]
            .as_array()
            .ok_or_else(|| data_err(NAME, "no data in response"))?;
        for p in data {
            let start = p["from"]
                .as_str()
                .ok_or_else(|| data_err(NAME, "period without a 'from' time"))?;
            let i = &p["intensity"];
            half_hours.insert(
                start.to_string(),
                (i["actual"].as_f64(), i["forecast"].as_f64()),
            );
        }
    }
    let mut days: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    let (mut used, mut fallbacks) = (0, 0);
    for (start, (actual, forecast)) in &half_hours {
        let day = start.get(..10).unwrap_or_default();
        if day < from || day > to {
            continue;
        }
        let values = days.entry(day).or_default();
        if let Some(x) = actual.or(*forecast) {
            values.push(x);
            used += 1;
            fallbacks += usize::from(actual.is_none());
        }
    }
    if days.is_empty() {
        return Err(data_err(
            NAME,
            format!("no half hours between {from} and {to}"),
        ));
    }
    let rows = days
        .into_iter()
        .map(|(day, xs)| {
            let mean = (!xs.is_empty()).then(|| xs.iter().sum::<f64>() / xs.len() as f64);
            (day.to_string(), mean)
        })
        .collect();
    let mut description =
        "GB grid carbon intensity, daily mean of half-hourly actual values".to_string();
    if fallbacks > 0 {
        description.push_str(&format!(
            " ({fallbacks} of {used} half hours use the forecast: no actual yet)"
        ));
    }
    let mut f = fetched("gb_carbon", "carbon_intensity", description, rows);
    f.units = Some("gCO2/kWh".into());
    f.frequency = Some("daily".into());
    Ok(f)
}
