//! `8ball data refresh`: fetch each data entry's `fetch:` request and rewrite its snapshot
//! (`source`) and `<source>.meta.json`. A failed fetch leaves the old snapshot in place.

use std::path::Path;

use eightball_model::snapshot::{self, SnapshotMeta};
use eightball_model::{DataSource, Model};
use serde::Serialize;

use crate::{Fetched, Request, fetch, source_info};

/// One rewritten snapshot.
#[derive(Debug, Clone, Serialize)]
pub struct Refreshed {
    /// Data entry name.
    pub name: String,
    /// Snapshot path as written in the model.
    pub source: String,
    pub values: usize,
    pub first: Option<String>,
    pub last: Option<String>,
    pub meta: SnapshotMeta,
}

/// Refresh the named fetch-backed data entries (all of them when `names` is empty). Every
/// request is parsed before the first fetch; the first failure stops the refresh.
pub fn refresh(model: &Model, base_dir: &Path, names: &[String]) -> Result<Vec<Refreshed>, String> {
    let picked: Vec<(&String, &DataSource)> = if names.is_empty() {
        model
            .data
            .iter()
            .filter(|(_, d)| d.fetch.is_some())
            .collect()
    } else {
        names
            .iter()
            .map(|n| match model.data.get_key_value(n) {
                Some((k, d)) if d.fetch.is_some() => Ok((k, d)),
                Some(_) => Err(format!("data entry '{n}' has no `fetch:` request")),
                None => Err(format!("unknown data entry '{n}'")),
            })
            .collect::<Result<_, _>>()?
    };
    let requests = picked
        .into_iter()
        .map(|(n, d)| {
            serde_json::from_value::<Request>(d.fetch.clone().unwrap_or_default())
                .map(|r| (n, d, r))
                .map_err(|e| format!("data.{n}.fetch: {e}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    requests
        .into_iter()
        .map(|(n, d, r)| refresh_entry(n, d, &r, base_dir).map_err(|e| format!("data.{n}: {e}")))
        .collect()
}

fn refresh_entry(
    name: &str,
    d: &DataSource,
    req: &Request,
    base_dir: &Path,
) -> Result<Refreshed, String> {
    let mut f = fetch(req).map_err(|e| e.to_string())?;
    if let Some(v) = &d.value
        && f.series_ids.is_none()
    {
        // Name the CSV column after the entry's `value` so the model reads it.
        f.name = v.clone();
    }
    let csv = f.to_csv();
    let meta = snapshot_meta(req, &f, d, csv.as_bytes(), snapshot::now_unix());
    let path = snapshot::resolve(Some(base_dir), &d.source);
    let json = serde_json::to_string_pretty(&meta).expect("meta serializes") + "\n";
    write_atomic(&path, csv.as_bytes())?;
    write_atomic(&snapshot::meta_path(&path), json.as_bytes())?;
    Ok(Refreshed {
        name: name.to_string(),
        source: d.source.clone(),
        values: f.values.len(),
        first: f.labels.first().cloned(),
        last: f.labels.last().cloned(),
        meta,
    })
}

/// Sidecar metadata for a fetched series; the data entry's units/adjustment/currency/frequency
/// override the connector's.
pub fn snapshot_meta(
    req: &Request,
    f: &Fetched,
    d: &DataSource,
    csv: &[u8],
    now_unix: i64,
) -> SnapshotMeta {
    let info = source_info(req.catalog_name());
    SnapshotMeta {
        request: serde_json::to_value(req).expect("request serializes"),
        url: strip_credentials(&f.url),
        fetched_at: snapshot::format_rfc3339(now_unix),
        sha256: snapshot::sha256_hex(csv),
        units: d.units.clone().or_else(|| f.units.clone()),
        adjustment: d.adjustment.or(f.adjustment).unwrap_or_default(),
        currency: d.currency.clone().or_else(|| f.currency.clone()),
        frequency: d.frequency.clone().or_else(|| f.frequency.clone()),
        attribution: info.map_or("", |i| i.attribution).to_string(),
        licence: info.map_or("", |i| i.licence).to_string(),
        cadence_days: info.and_then(|i| i.cadence_days),
        description: Some(f.description.clone()).filter(|d| !d.is_empty()),
    }
}

/// Drops credential-like query parameters (connectors already report URLs without keys; this
/// guards the metadata file against a connector that does not).
fn strip_credentials(url: &str) -> String {
    let Some((base, query)) = url.split_once('?') else {
        return url.to_string();
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|p| {
            let k = p.split('=').next().unwrap_or_default().to_ascii_lowercase();
            !matches!(
                k.as_str(),
                "api_key" | "apikey" | "token" | "access_token" | "key"
            )
        })
        .collect();
    if kept.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", kept.join("&"))
    }
}

/// Write via a temporary file and rename, so a crash never leaves half a snapshot.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, bytes)
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}
