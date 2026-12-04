//! SDMX statistics (ECB, Eurostat, IMF, BIS) through one SDMX-CSV parser.
//!
//! Labels are the first day of each period as `YYYY-MM-DD`, as FRED labels its series:
//! `2024` → `2024-01-01`, `2024-Q2` → `2024-04-01`, `2024-M03`/`2024-03` → `2024-03-01`,
//! `2024-S2` → `2024-07-01`, `2024-W01` → the Monday of ISO week 1 (`2024-01-01`).

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::{ConnError, Fetched, data_err, encode, fetched};

const MAX_LISTED_SERIES: usize = 5;

/// SDMX data publisher. OECD is excluded: its API answers non-browser clients with a
/// Cloudflare challenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SdmxAgency {
    Ecb,
    Eurostat,
    Imf,
    Bis,
}

impl SdmxAgency {
    /// This agency's catalog row.
    pub fn catalog_name(self) -> &'static str {
        match self {
            Self::Ecb => "sdmx_ecb",
            Self::Eurostat => "sdmx_eurostat",
            Self::Imf => "sdmx_imf",
            Self::Bis => "sdmx_bis",
        }
    }
}

impl FromStr for SdmxAgency {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "ecb" => Ok(Self::Ecb),
            "eurostat" => Ok(Self::Eurostat),
            "imf" => Ok(Self::Imf),
            "bis" => Ok(Self::Bis),
            "oecd" => Err(
                "OECD is not supported: its SDMX API blocks non-browser clients \
                 (Cloudflare challenge). Many OECD series are also published by the IMF, \
                 Eurostat or BIS; agencies: ecb, eurostat, imf, bis"
                    .into(),
            ),
            other => Err(format!(
                "unknown SDMX agency '{other}' (expected ecb, eurostat, imf or bis)"
            )),
        }
    }
}

impl<'de> Deserialize<'de> for SdmxAgency {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

impl fmt::Display for SdmxAgency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ecb => "ECB",
            Self::Eurostat => "Eurostat",
            Self::Imf => "IMF",
            Self::Bis => "BIS",
        })
    }
}

pub(super) fn fetch(
    agency: SdmxAgency,
    flow: &str,
    key: &str,
    start: Option<&str>,
    end: Option<&str>,
) -> Result<Fetched, ConnError> {
    let (base, format) = match agency {
        SdmxAgency::Ecb => (
            "https://data-api.ecb.europa.eu/service/data",
            Some("format=csvdata"),
        ),
        SdmxAgency::Eurostat => (
            "https://ec.europa.eu/eurostat/api/dissemination/sdmx/2.1/data",
            Some("format=SDMX-CSV"),
        ),
        SdmxAgency::Imf => ("https://api.imf.org/external/sdmx/2.1/data", None),
        SdmxAgency::Bis => ("https://stats.bis.org/api/v1/data", Some("format=csv")),
    };
    let query: Vec<String> = format
        .map(str::to_string)
        .into_iter()
        .chain(start.map(|s| format!("startPeriod={}", encode(s))))
        .chain(end.map(|e| format!("endPeriod={}", encode(e))))
        .collect();
    let mut url = format!("{base}/{}/{}", encode(flow), encode(key));
    if !query.is_empty() {
        url = format!("{url}?{}", query.join("&"));
    }
    let headers: &[(&str, &str)] = match agency {
        // IMF serves XML unless asked for CSV.
        SdmxAgency::Imf => &[("Accept", "application/vnd.sdmx.data+csv;version=1.0.0")],
        // Eurostat answers `Accept-Encoding: gzip` with a gzip file but no Content-Encoding.
        SdmxAgency::Eurostat => &[("Accept-Encoding", "identity")],
        _ => &[],
    };
    let body = crate::send(agency.catalog_name(), &url, &url, headers, None)?;
    parse_sdmx_csv(agency, flow, key, &body).map(|f| Fetched { url, ..f })
}

/// Parse SDMX-CSV holding one series. Several series (a key matching more than one
/// combination of the columns before `TIME_PERIOD`) is an error listing a few of them.
pub fn parse_sdmx_csv(
    agency: SdmxAgency,
    flow: &str,
    key: &str,
    body: &str,
) -> Result<Fetched, ConnError> {
    let err = |m: String| data_err("SDMX", m);
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(body.as_bytes());
    let header = reader
        .headers()
        .map_err(|e| err(format!("unreadable CSV: {e}")))?
        .clone();
    let column = |name: &str| header.iter().position(|h| h.trim() == name);
    let (Some(time), Some(value)) = (column("TIME_PERIOD"), column("OBS_VALUE")) else {
        return Err(err(format!(
            "{agency} did not return SDMX-CSV (no TIME_PERIOD/OBS_VALUE columns)"
        )));
    };
    let title = column("TITLE");
    let mut series: Vec<Vec<String>> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    let mut description_title = None;
    for record in reader.records() {
        let record = record.map_err(|e| err(format!("unreadable CSV: {e}")))?;
        let dims: Vec<String> = (0..time)
            .map(|i| record.get(i).unwrap_or_default().to_string())
            .collect();
        if seen.insert(dims.clone()) {
            series.push(dims);
        }
        let period = record.get(time).unwrap_or_default().trim();
        let label = sdmx_period(period)
            .ok_or_else(|| err(format!("unsupported time period '{period}'")))?;
        rows.push((label, crate::num(record.get(value).unwrap_or_default())));
        if description_title.is_none() {
            description_title = title
                .and_then(|i| record.get(i))
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string);
        }
    }
    if series.len() > 1 {
        // Name each series by the code columns (no spaces) that differ between them; BIS also
        // puts free-text attributes before TIME_PERIOD.
        let varying: Vec<usize> = (0..time)
            .filter(|&i| series.iter().any(|s| s[i] != series[0][i]))
            .filter(|&i| series.iter().all(|s| !s[i].contains(char::is_whitespace)))
            .collect();
        let listed: Vec<String> = series
            .iter()
            .take(MAX_LISTED_SERIES)
            .map(|s| {
                varying
                    .iter()
                    .map(|&i| format!("{}={}", header[i].trim(), s[i]))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
        return Err(err(format!(
            "key '{key}' matches {} series ({}{}); narrow the key to one series",
            series.len(),
            listed.join("; "),
            if series.len() > MAX_LISTED_SERIES {
                "; …"
            } else {
                ""
            }
        )));
    }
    if rows.is_empty() {
        return Err(err(format!(
            "{agency} returned no observations for {flow}/{key}"
        )));
    }
    let mut description = format!("{agency} {flow} {key}");
    if let Some(t) = description_title {
        description.push_str(" — ");
        description.push_str(&t);
    }
    Ok(fetched("sdmx", key, description, rows))
}

/// First day of an SDMX time period as `YYYY-MM-DD`.
pub(crate) fn sdmx_period(p: &str) -> Option<String> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let year = p.get(..4).filter(|y| digits(y))?;
    let y: i64 = year.parse().ok()?;
    let rest = &p[4..];
    if rest.is_empty() {
        return Some(format!("{year}-01-01"));
    }
    let rest = rest.strip_prefix('-')?;
    let (kind, n) = match rest.as_bytes().first()? {
        b'M' | b'Q' | b'S' | b'W' => (rest.as_bytes()[0], &rest[1..]),
        _ => (b'-', rest),
    };
    if kind == b'-' {
        // 2024-03 or 2024-03-15
        let (m, d) = match n.split_once('-') {
            Some((m, d)) => (m, Some(d)),
            None => (n, None),
        };
        let month: u32 = Some(m)
            .filter(|m| m.len() == 2 && digits(m))?
            .parse()
            .ok()?;
        let day: u32 = match d {
            Some(d) => Some(d)
                .filter(|d| d.len() == 2 && digits(d))?
                .parse()
                .ok()?,
            None => 1,
        };
        return ((1..=12).contains(&month) && (1..=31).contains(&day))
            .then(|| format!("{year}-{month:02}-{day:02}"));
    }
    let n: i64 = Some(n).filter(|n| digits(n))?.parse().ok()?;
    let month = match kind {
        b'M' if (1..=12).contains(&n) => n,
        b'Q' if (1..=4).contains(&n) => 3 * n - 2,
        b'S' if (1..=2).contains(&n) => 6 * n - 5,
        b'W' if (1..=53).contains(&n) => {
            // ISO week 1 holds January 4th; weeks start on Monday.
            let jan4 = days_from_civil(y, 1, 4);
            let monday = jan4 - (jan4 + 3).rem_euclid(7) + 7 * (n - 1);
            return Some(crate::date_from_millis(monday * 86_400_000));
        }
        _ => return None,
    };
    Some(format!("{year}-{month:02}-01"))
}

/// Days since 1970-01-01 for a proleptic Gregorian date.
pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::sdmx_period;

    #[test]
    fn periods_normalise_to_period_start() {
        for (p, want) in [
            ("2024", "2024-01-01"),
            ("2024-03", "2024-03-01"),
            ("2024-01-15", "2024-01-15"),
            ("2024-M01", "2024-01-01"),
            ("2024-M12", "2024-12-01"),
            ("2024-Q1", "2024-01-01"),
            ("2024-Q4", "2024-10-01"),
            ("2024-S2", "2024-07-01"),
            ("2024-W01", "2024-01-01"),
            ("2021-W01", "2021-01-04"),
            ("2020-W53", "2020-12-28"),
            ("2026-W01", "2025-12-29"),
        ] {
            assert_eq!(sdmx_period(p).as_deref(), Some(want), "{p}");
        }
        for bad in [
            "", "24", "2024-M13", "2024-Q5", "2024-W54", "2024-13", "2024-1", "x024",
        ] {
            assert_eq!(sdmx_period(bad), None, "{bad}");
        }
    }
}
