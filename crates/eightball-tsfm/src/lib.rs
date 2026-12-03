//! Local time-series foundation models.
//!
//! Apache-2.0 Chronos-Bolt ONNX exports (Tiny by default, Small on request). Weights are
//! downloaded only on explicit use and cached outside the application bundle. No observations
//! leave the machine.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ort::session::{Session, builder::GraphOptimizationLevel};
use ort::value::Tensor;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const BLOCK: usize = 64;
const QUANTILES: [f64; 9] = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9];

/// A registered foundation model. Tiny is the default and the only one used unless requested.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChronosModel {
    #[default]
    #[serde(alias = "chronos-bolt")]
    ChronosBoltTiny,
    ChronosBoltSmall,
}

/// Pinned ONNX export of one variant.
struct Entry {
    name: &'static str,
    label: &'static str,
    model: &'static str,
    revision: &'static str,
    export: &'static str,
    export_revision: &'static str,
    url: &'static str,
    sha256: &'static str,
    bytes: u64,
    file: &'static str,
    context: usize,
    /// Export expects `context`/`mask` normalized by mean and population SD, and returns
    /// normalized `quantiles`; otherwise it takes raw NaN-padded `context` and returns
    /// `quantile_preds` on the original scale.
    normalized: bool,
    parity: &'static str,
}

const TINY: Entry = Entry {
    name: "chronos-bolt-tiny",
    label: "Chronos-Bolt Tiny",
    model: "amazon/chronos-bolt-tiny",
    revision: "a0e552de83495b5c28c14c71c374f3e33280b340",
    export: "TSFM-ai/chronos-bolt-tiny-onnx-browser",
    export_revision: "0feaee0c7c2919f78e63a843136d1f21aa984eff",
    url: "https://huggingface.co/TSFM-ai/chronos-bolt-tiny-onnx-browser/resolve/0feaee0c7c2919f78e63a843136d1f21aa984eff/model.onnx",
    sha256: "5e257134adfec08f7e26fb8771fd91e6a14c184c57b5353d0bfed3400aa23a23",
    bytes: 34_801_999,
    file: "chronos-bolt-tiny-a0e552de.onnx",
    context: 512,
    normalized: false,
    parity: "max abs error 3.1e-5 vs upstream PyTorch (export reference cases)",
};

const SMALL: Entry = Entry {
    name: "chronos-bolt-small",
    label: "Chronos-Bolt Small",
    model: "amazon/chronos-bolt-small",
    revision: "772f3d25d38aec6d914c8949dab4462e2d46f5d8",
    export: "bakshinghampalace/chronos-bolt-small-onnx",
    export_revision: "b0239c09f35fe4cac94fada5ea207b692c30d3af",
    url: "https://huggingface.co/bakshinghampalace/chronos-bolt-small-onnx/resolve/b0239c09f35fe4cac94fada5ea207b692c30d3af/onnx/model.onnx",
    sha256: "5be3070ad23770790622383310879736b360750d4e9f626fc7ce1d3a6c68984f",
    bytes: 191_179_838,
    file: "chronos-bolt-small-772f3d25.onnx",
    context: 2048,
    normalized: true,
    parity: "max abs error 4.9e-6 x series SD vs chronos-forecasting 2.3.2 (oracles/gen_chronos_bolt_small.py)",
};

impl ChronosModel {
    pub const ALL: [ChronosModel; 2] = [
        ChronosModel::ChronosBoltTiny,
        ChronosModel::ChronosBoltSmall,
    ];

    fn entry(self) -> &'static Entry {
        match self {
            ChronosModel::ChronosBoltTiny => &TINY,
            ChronosModel::ChronosBoltSmall => &SMALL,
        }
    }

    /// Registry name, e.g. `chronos-bolt-small`; `chronos-bolt` also selects Tiny.
    pub fn from_name(name: &str) -> Option<ChronosModel> {
        serde_json::from_value(serde_json::Value::from(name)).ok()
    }

    pub fn name(self) -> &'static str {
        self.entry().name
    }

    /// Display label, e.g. "Chronos-Bolt Small".
    pub fn label(self) -> &'static str {
        self.entry().label
    }

    /// Upstream Hugging Face model id.
    pub fn model_id(self) -> &'static str {
        self.entry().model
    }

    pub fn revision(self) -> &'static str {
        self.entry().revision
    }

    /// Approximate download size in MB.
    pub fn megabytes(self) -> u64 {
        self.entry().bytes.div_ceil(1_000_000)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("model cache: {0}")]
    Cache(String),
    #[error("could not download {0}: {1}")]
    Download(&'static str, String),
    #[error("downloaded {0} failed its SHA-256 check")]
    Checksum(&'static str),
    #[error("ONNX inference: {0}")]
    Inference(String),
    #[error("need at least 4 finite observations")]
    TooShort,
}

#[derive(Debug, Clone, Serialize)]
pub struct Forecast {
    pub model: &'static str,
    pub revision: &'static str,
    pub median: Vec<f64>,
    pub p10: Vec<f64>,
    pub p90: Vec<f64>,
    /// Quantiles 0.1 through 0.9, one row per future period.
    pub quantiles: Vec<[f64; 9]>,
    /// Independent quantile draws for simulation; deterministic for a seed.
    #[serde(skip)]
    pub paths: Vec<Vec<f64>>,
}

pub fn cache_dir() -> Result<PathBuf, Error> {
    if let Some(path) = std::env::var_os("EIGHTBALL_MODEL_DIR") {
        return Ok(PathBuf::from(path));
    }
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Caches"));
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(all(unix, not(target_os = "macos")))]
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache")));
    base.map(|p| p.join("8ball/models")).ok_or_else(|| {
        Error::Cache("cannot determine the user cache directory; set EIGHTBALL_MODEL_DIR".into())
    })
}

pub fn model_path(variant: ChronosModel) -> Result<PathBuf, Error> {
    Ok(cache_dir()?.join(variant.entry().file))
}

pub fn installed(variant: ChronosModel) -> bool {
    model_path(variant).is_ok_and(|p| verified(&p, variant.entry().sha256))
}

fn verified(path: &Path, sha256: &str) -> bool {
    fs::read(path).is_ok_and(|bytes| hex::encode(Sha256::digest(bytes)) == sha256)
}

/// Download and verify the pinned ONNX export. Existing verified weights are reused.
pub fn install(variant: ChronosModel) -> Result<PathBuf, Error> {
    let entry = variant.entry();
    let path = model_path(variant)?;
    if verified(&path, entry.sha256) {
        return Ok(path);
    }
    let parent = path
        .parent()
        .ok_or_else(|| Error::Cache("invalid cache path".into()))?;
    fs::create_dir_all(parent).map_err(|e| Error::Cache(e.to_string()))?;
    // At least 5 minutes, and enough for the file at 250 kB/s.
    let timeout = Duration::from_secs((entry.bytes / 250_000).max(300));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .into();
    let mut response = agent
        .get(entry.url)
        .call()
        .map_err(|e| Error::Download(entry.model, e.to_string()))?;
    let bytes = response
        .body_mut()
        .with_config()
        // ureq rejects a body that reaches the limit exactly.
        .limit(entry.bytes + 1)
        .read_to_vec()
        .map_err(|e| Error::Download(entry.model, e.to_string()))?;
    if hex::encode(Sha256::digest(&bytes)) != entry.sha256 {
        return Err(Error::Checksum(entry.model));
    }
    let temporary = path.with_extension("onnx.part");
    fs::write(&temporary, bytes).map_err(|e| Error::Cache(e.to_string()))?;
    fs::rename(&temporary, &path).map_err(|e| Error::Cache(e.to_string()))?;
    Ok(path)
}

pub fn remove(variant: ChronosModel) -> Result<(), Error> {
    let path = model_path(variant)?;
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::Cache(e.to_string())),
    }
}

fn context(values: &[f64], length: usize) -> Result<Vec<f32>, Error> {
    if values.iter().filter(|v| v.is_finite()).count() < 4 {
        return Err(Error::TooShort);
    }
    let values = &values[values.len().saturating_sub(length)..];
    let mut out = vec![f32::NAN; length - values.len()];
    out.extend(values.iter().map(|v| *v as f32));
    Ok(out)
}

/// Upstream Chronos-Bolt instance normalization: mean and population SD of the observed
/// context (0 and 1 when none are observed, SD 1e-5 when constant).
fn loc_scale(context: &[f32]) -> (f64, f64) {
    let observed: Vec<f64> = context
        .iter()
        .filter(|v| !v.is_nan())
        .map(|v| f64::from(*v))
        .collect();
    if observed.is_empty() {
        return (0.0, 1.0);
    }
    let n = observed.len() as f64;
    let loc = observed.iter().sum::<f64>() / n;
    let scale = (observed.iter().map(|v| (v - loc).powi(2)).sum::<f64>() / n).sqrt();
    (loc, if scale == 0.0 { 1e-5 } else { scale })
}

fn interpolate(row: &[f64; 9], u: f64) -> f64 {
    if u <= QUANTILES[0] {
        return row[0];
    }
    if u >= QUANTILES[8] {
        return row[8];
    }
    let i = ((u * 10.0).floor() as usize).saturating_sub(1).min(7);
    let w = (u - QUANTILES[i]) / (QUANTILES[i + 1] - QUANTILES[i]);
    row[i] + w * (row[i + 1] - row[i])
}

/// Run Chronos-Bolt locally. Horizons over 64 are greedily unrolled with the median, matching
/// the upstream pipeline. The model is downloaded on first explicit use.
pub fn forecast(
    variant: ChronosModel,
    values: &[f64],
    horizon: usize,
    paths: usize,
    seed: u64,
) -> Result<Forecast, Error> {
    let entry = variant.entry();
    let path = install(variant)?;
    let mut session = Session::builder()
        .map_err(|e| Error::Inference(e.to_string()))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| Error::Inference(e.to_string()))?
        .with_intra_threads(1)
        .map_err(|e| Error::Inference(e.to_string()))?
        .commit_from_file(path)
        .map_err(|e| Error::Inference(e.to_string()))?;
    let mut history = values.to_vec();
    let mut quantiles = Vec::with_capacity(horizon);
    while quantiles.len() < horizon {
        let raw = context(&history, entry.context)?;
        let take = (horizon - quantiles.len()).min(BLOCK);
        let mut push = |data: &[f32], loc: f64, scale: f64| {
            for k in 0..take {
                let mut row = [0.0; 9];
                for q in 0..9 {
                    row[q] = f64::from(data[q * BLOCK + k]);
                    if entry.normalized {
                        row[q] = row[q] * scale + loc;
                    }
                }
                quantiles.push(row);
                history.push(row[4]);
            }
        };
        if entry.normalized {
            let (loc, scale) = loc_scale(&raw);
            let mask: Vec<f32> = raw
                .iter()
                .map(|v| f32::from(u8::from(!v.is_nan())))
                .collect();
            let normalized: Vec<f32> = raw
                .iter()
                .map(|v| {
                    if v.is_nan() {
                        0.0
                    } else {
                        ((f64::from(*v) - loc) / scale) as f32
                    }
                })
                .collect();
            let context = Tensor::from_array(([1usize, entry.context], normalized))
                .map_err(|e| Error::Inference(e.to_string()))?;
            let mask = Tensor::from_array(([1usize, entry.context], mask))
                .map_err(|e| Error::Inference(e.to_string()))?;
            let outputs = session
                .run(ort::inputs!["context" => context, "mask" => mask])
                .map_err(|e| Error::Inference(e.to_string()))?;
            let (_, data) = outputs["quantiles"]
                .try_extract_tensor::<f32>()
                .map_err(|e| Error::Inference(e.to_string()))?;
            push(data, loc, scale);
        } else {
            let input = Tensor::from_array(([1usize, entry.context], raw))
                .map_err(|e| Error::Inference(e.to_string()))?;
            let outputs = session
                .run(ort::inputs!["context" => input])
                .map_err(|e| Error::Inference(e.to_string()))?;
            let (_, data) = outputs["quantile_preds"]
                .try_extract_tensor::<f32>()
                .map_err(|e| Error::Inference(e.to_string()))?;
            push(data, 0.0, 1.0);
        }
    }
    let stream = eightball_stats::rng::Stream::new(
        seed,
        eightball_stats::rng::stream_id("forecast/chronos-bolt"),
    );
    // shortcut: paths ignore cross-horizon dependence because this export exposes marginal quantiles only.
    let simulated = (0..paths)
        .map(|p| {
            quantiles
                .iter()
                .enumerate()
                .map(|(k, row)| interpolate(row, stream.uniform((p * horizon + k) as u64, 0)))
                .collect()
        })
        .collect();
    Ok(Forecast {
        model: entry.model,
        revision: entry.revision,
        median: quantiles.iter().map(|q| q[4]).collect(),
        p10: quantiles.iter().map(|q| q[0]).collect(),
        p90: quantiles.iter().map(|q| q[8]).collect(),
        quantiles,
        paths: simulated,
    })
}

/// Registry entry with pinned revisions, license, size, hash and install state.
pub fn provenance(variant: ChronosModel) -> serde_json::Value {
    let entry = variant.entry();
    serde_json::json!({
        "name": entry.name,
        "model": entry.model,
        "revision": entry.revision,
        "onnx_export": entry.export,
        "onnx_export_revision": entry.export_revision,
        "sha256": entry.sha256,
        "bytes": entry.bytes,
        "license": "Apache-2.0",
        "inputs": "univariate",
        "source": entry.url,
        "parity": entry.parity,
        "installed": installed(variant),
        "path": model_path(variant).ok(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_is_left_padded_and_capped() {
        let x = context(&[1.0, 2.0, 3.0, 4.0], 512).unwrap();
        assert_eq!(x.len(), 512);
        assert!(x[0].is_nan());
        assert_eq!(&x[512 - 4..], &[1.0, 2.0, 3.0, 4.0]);
        let long: Vec<f64> = (0..600).map(f64::from).collect();
        assert_eq!(context(&long, 512).unwrap()[0], 88.0);
    }

    #[test]
    fn loc_scale_matches_upstream_instance_norm() {
        assert_eq!(loc_scale(&[f32::NAN, 1.0, 3.0]), (2.0, 1.0));
        assert_eq!(loc_scale(&[5.0, 5.0]), (5.0, 1e-5));
        assert_eq!(loc_scale(&[f32::NAN]), (0.0, 1.0));
    }

    #[test]
    fn variant_names_round_trip() {
        for v in ChronosModel::ALL {
            assert_eq!(ChronosModel::from_name(v.name()), Some(v));
        }
        assert_eq!(
            ChronosModel::from_name("chronos-bolt"),
            Some(ChronosModel::ChronosBoltTiny)
        );
        assert_eq!(ChronosModel::from_name("timesfm"), None);
    }

    #[test]
    fn quantile_interpolation_is_bounded() {
        let q = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
        assert_eq!(interpolate(&q, 0.0), 1.0);
        assert!((interpolate(&q, 0.55) - 5.5).abs() < 1e-12);
        assert_eq!(interpolate(&q, 1.0), 9.0);
    }
}
