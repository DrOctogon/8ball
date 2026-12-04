//! NASA POWER point data (daily or monthly) for one parameter, e.g. `T2M` (2 m air
//! temperature) or `ALLSKY_SFC_SW_DWN` (solar irradiance). The fill value (-999) is missing;
//! monthly results drop the annual row (month `13`) and label months `YYYY-MM-01`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{ConnError, Fetched, data_err, encode, fetched, json};

const NAME: &str = "NASA POWER";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerTemporal {
    #[default]
    Daily,
    /// Monthly means for the whole years of `start`..`end`.
    Monthly,
}

impl PowerTemporal {
    fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Monthly => "monthly",
        }
    }
}

pub(super) fn fetch(
    lat: f64,
    lon: f64,
    parameter: &str,
    start: &str,
    end: &str,
    temporal: PowerTemporal,
) -> Result<Fetched, ConnError> {
    crate::date_range(NAME, start, end)?;
    // The daily API takes YYYYMMDD; the monthly API takes years.
    let (start, end) = match temporal {
        PowerTemporal::Daily => (start.replace('-', ""), end.replace('-', "")),
        PowerTemporal::Monthly => (start[..4].to_string(), end[..4].to_string()),
    };
    let url = format!(
        "https://power.larc.nasa.gov/api/temporal/{}/point?parameters={}&community=RE&longitude={lon}&latitude={lat}&start={start}&end={end}&format=JSON",
        temporal.as_str(),
        encode(parameter)
    );
    parse_nasa_power(parameter, temporal, &crate::get("nasa_power", &url, &url)?)
        .map(|f| Fetched { url, ..f })
}

/// Parse a POWER point JSON response holding one parameter.
pub fn parse_nasa_power(
    parameter: &str,
    temporal: PowerTemporal,
    body: &str,
) -> Result<Fetched, ConnError> {
    let v = json(NAME, body)?;
    let Some((key, series)) = v["properties"]["parameter"]
        .as_object()
        .and_then(|o| o.iter().next())
    else {
        let messages: Vec<&str> = v["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        return Err(data_err(
            NAME,
            if messages.is_empty() {
                "no data in response".to_string()
            } else {
                messages.join("; ")
            },
        ));
    };
    let fill = v["header"]["fill_value"].as_f64().unwrap_or(-999.0);
    let mut rows = Vec::new();
    for (stamp, value) in series.as_object().into_iter().flatten() {
        let label = match (temporal, stamp.len()) {
            (PowerTemporal::Daily, 8) => {
                format!("{}-{}-{}", &stamp[..4], &stamp[4..6], &stamp[6..])
            }
            // Month 13 is the annual mean.
            (PowerTemporal::Monthly, 6) if &stamp[4..] == "13" => continue,
            (PowerTemporal::Monthly, 6) => format!("{}-{}-01", &stamp[..4], &stamp[4..]),
            _ => return Err(data_err(NAME, format!("unexpected date '{stamp}'"))),
        };
        rows.push((label, value.as_f64().filter(|x| *x != fill)));
    }
    let meta = &v["parameters"][key.as_str()];
    let coords = &v["geometry"]["coordinates"];
    let description = format!(
        "{} at {},{} (NASA POWER {})",
        meta["longname"].as_str().unwrap_or(key),
        coords[1].as_f64().map_or(String::new(), |x| x.to_string()),
        coords[0].as_f64().map_or(String::new(), |x| x.to_string()),
        temporal.as_str()
    );
    let mut f = fetched("nasa_power", parameter, description, rows);
    f.units = meta["units"].as_str().map(str::to_string);
    f.frequency = Some(temporal.as_str().into());
    Ok(f)
}
