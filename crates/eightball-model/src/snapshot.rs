//! Snapshots of fetched data: a data entry with `fetch:` reads its `source` file, described by a
//! sidecar `<source>.meta.json`. Only file reads here; fetching lives in eightball-connectors.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::types::{Adjustment, DataSource, Model};
use crate::validate::{Diagnostic, Severity};

/// Contents of `<source>.meta.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotMeta {
    /// The `fetch:` request (never a key).
    pub request: serde_json::Value,
    /// Request URL without credentials.
    pub url: String,
    /// UTC, RFC 3339 (`2026-12-03T10:00:00Z`).
    pub fetched_at: String,
    /// SHA-256 (hex) of the CSV bytes.
    pub sha256: String,
    pub units: Option<String>,
    #[serde(default)]
    pub adjustment: Adjustment,
    pub currency: Option<String>,
    pub frequency: Option<String>,
    pub attribution: String,
    pub licence: String,
    pub cadence_days: Option<u32>,
    /// What the connector says the series is (holiday calendars list the holiday names).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// SHA-256 of `<source>.vintages.csv` (as-published values per backtest cut-off).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vintages_sha256: Option<String>,
}

/// `<source>.vintages.csv` next to the snapshot: `cutoff,date,value`, the values as published on
/// each backtest cut-off date (forecasts with `validation.vintages`).
pub fn vintages_path(snapshot: &Path) -> PathBuf {
    let mut p = snapshot.as_os_str().to_owned();
    p.push(".vintages.csv");
    PathBuf::from(p)
}

/// Whether a forecast backtests this data entry on vintages.
pub fn uses_vintages(model: &Model, name: &str) -> bool {
    model
        .forecasts
        .values()
        .any(|f| f.series == name && f.validation.as_ref().is_some_and(|v| v.vintages))
}

/// `<source>.meta.json` next to the snapshot.
pub fn meta_path(snapshot: &Path) -> PathBuf {
    let mut p = snapshot.as_os_str().to_owned();
    p.push(".meta.json");
    PathBuf::from(p)
}

/// Where a data entry's file is: relative paths resolve against `base_dir` (else the cwd).
pub fn resolve(base_dir: Option<&Path>, source: &str) -> PathBuf {
    base_dir.map_or_else(|| PathBuf::from(source), |d| d.join(source))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub fn read_meta(snapshot: &Path) -> Option<SnapshotMeta> {
    let text = std::fs::read_to_string(meta_path(snapshot)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `YYYY-MM-DDTHH:MM:SSZ` for Unix seconds.
pub fn format_rfc3339(unix: i64) -> String {
    let (days, secs) = (unix.div_euclid(86_400), unix.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    )
}

/// Unix seconds of a UTC `YYYY-MM-DDTHH:MM:SS[.fff]Z` time (the form [`format_rfc3339`] writes).
pub fn parse_rfc3339(s: &str) -> Option<i64> {
    let s = s.strip_suffix('Z')?;
    let (date, time) = s.split_once('T')?;
    let mut d = date.splitn(3, '-').map(|x| x.parse::<i64>().ok());
    let (y, mo, da) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.splitn(3, ':');
    let (h, mi) = (
        t.next()?.parse::<i64>().ok()?,
        t.next()?.parse::<i64>().ok()?,
    );
    let sec = t.next()?.split('.').next()?.parse::<i64>().ok()?;
    if !(1..=12).contains(&mo) || !(1..=31).contains(&da) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    Some(days_from_civil(y, mo, da) * 86_400 + h * 3600 + mi * 60 + sec)
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn fetch_backed(model: &Model) -> impl Iterator<Item = (&String, &DataSource)> {
    model.data.iter().filter(|(_, d)| d.fetch.is_some())
}

/// File checks for fetch-backed data entries: a missing snapshot is an error (E015); a stale
/// snapshot (W008), a CSV that no longer matches its metadata or has none (W009) are warnings.
/// `model_file` names the model in the refresh hint.
pub fn check(
    model: &Model,
    base_dir: Option<&Path>,
    model_file: &str,
    now_unix: i64,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut diag = |severity, code, name: &str, message: String| {
        out.push(Diagnostic {
            severity,
            code,
            path: format!("data.{name}.source"),
            message,
        })
    };
    for (name, d) in fetch_backed(model) {
        let path = resolve(base_dir, &d.source);
        let Ok(bytes) = std::fs::read(&path) else {
            diag(
                Severity::Error,
                "E015",
                name,
                format!(
                    "snapshot '{}' does not exist yet: run `8ball data refresh {model_file} {name}`",
                    d.source
                ),
            );
            continue;
        };
        let Some(meta) = read_meta(&path) else {
            diag(
                Severity::Warning,
                "W009",
                name,
                format!(
                    "snapshot '{}' has no readable metadata ({}): run `8ball data refresh {model_file} {name}`",
                    d.source,
                    meta_path(Path::new(&d.source)).display()
                ),
            );
            continue;
        };
        if uses_vintages(model, name) {
            match std::fs::read(vintages_path(&path)) {
                Err(_) => diag(
                    Severity::Error,
                    "E015",
                    name,
                    format!(
                        "vintages '{}' do not exist yet: run `8ball data refresh {model_file} {name}`",
                        vintages_path(Path::new(&d.source)).display()
                    ),
                ),
                Ok(v) if meta.vintages_sha256.as_deref() != Some(sha256_hex(&v).as_str()) => diag(
                    Severity::Warning,
                    "W009",
                    name,
                    format!(
                        "vintages '{}' do not match the snapshot metadata: run `8ball data refresh {model_file} {name}`",
                        vintages_path(Path::new(&d.source)).display()
                    ),
                ),
                Ok(_) => {}
            }
        }
        if meta.sha256 != sha256_hex(&bytes) {
            diag(
                Severity::Warning,
                "W009",
                name,
                format!(
                    "snapshot '{}' changed since it was fetched (SHA-256 differs from its metadata; edited by hand?)",
                    d.source
                ),
            );
        }
        let limit = d
            .max_age_days
            .map(i64::from)
            .or(meta.cadence_days.map(|c| 2 * i64::from(c)));
        if let (Some(limit), Some(at)) = (limit, parse_rfc3339(&meta.fetched_at)) {
            let age = (now_unix - at) / 86_400;
            if age > limit {
                diag(
                    Severity::Warning,
                    "W008",
                    name,
                    format!(
                        "snapshot fetched {} is {age} days old (limit {limit}): run `8ball data refresh {model_file} {name}`",
                        meta.fetched_at
                    ),
                );
            }
        }
    }
    out
}

/// One line per fetch-backed data entry with readable metadata:
/// `name: attribution (licence), fetched <time>`.
pub fn attributions(model: &Model, base_dir: Option<&Path>) -> Vec<String> {
    fetch_backed(model)
        .filter_map(|(name, d)| {
            let m = read_meta(&resolve(base_dir, &d.source))?;
            Some(format!(
                "{name}: {} ({}), fetched {}",
                m.attribution, m.licence, m.fetched_at
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc3339_round_trip() {
        for t in [0, 951_782_400, 1_733_220_000, 4_102_444_799, -86_400] {
            assert_eq!(parse_rfc3339(&format_rfc3339(t)), Some(t));
        }
        assert_eq!(format_rfc3339(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(
            parse_rfc3339("2024-01-02T03:04:05.678Z"),
            Some(1_704_164_645)
        );
        assert_eq!(parse_rfc3339("2024-01-02 03:04:05"), None);
    }

    #[test]
    fn meta_path_appends() {
        assert_eq!(
            meta_path(Path::new("data/cpi.csv")),
            Path::new("data/cpi.csv.meta.json")
        );
    }
}
