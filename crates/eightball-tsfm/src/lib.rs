//! Local time-series foundation models.
//!
//! v1 ships the Apache-2.0 Chronos-Bolt Tiny ONNX contract. Weights are downloaded only on
//! explicit use and cached outside the application bundle. No observations leave the machine.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ort::session::{Session, builder::GraphOptimizationLevel};
use ort::value::Tensor;
use serde::Serialize;
use sha2::{Digest, Sha256};

pub const MODEL_ID: &str = "amazon/chronos-bolt-tiny";
pub const REVISION: &str = "a0e552de83495b5c28c14c71c374f3e33280b340";
const EXPORT_REVISION: &str = "0feaee0c7c2919f78e63a843136d1f21aa984eff";
const SHA256: &str = "5e257134adfec08f7e26fb8771fd91e6a14c184c57b5353d0bfed3400aa23a23";
const URL: &str = "https://huggingface.co/TSFM-ai/chronos-bolt-tiny-onnx-browser/resolve/0feaee0c7c2919f78e63a843136d1f21aa984eff/model.onnx";
const FILE: &str = "chronos-bolt-tiny-a0e552de.onnx";
const CONTEXT: usize = 512;
const BLOCK: usize = 64;
const QUANTILES: [f64; 9] = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("model cache: {0}")]
    Cache(String),
    #[error("could not download {MODEL_ID}: {0}")]
    Download(String),
    #[error("downloaded model failed its SHA-256 check")]
    Checksum,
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

pub fn model_path() -> Result<PathBuf, Error> {
    Ok(cache_dir()?.join(FILE))
}

pub fn installed() -> bool {
    model_path().is_ok_and(|p| verified(&p))
}

fn verified(path: &Path) -> bool {
    fs::read(path).is_ok_and(|bytes| hex::encode(Sha256::digest(bytes)) == SHA256)
}

/// Download and verify the pinned ONNX export. Existing verified weights are reused.
pub fn install() -> Result<PathBuf, Error> {
    let path = model_path()?;
    if verified(&path) {
        return Ok(path);
    }
    let parent = path
        .parent()
        .ok_or_else(|| Error::Cache("invalid cache path".into()))?;
    fs::create_dir_all(parent).map_err(|e| Error::Cache(e.to_string()))?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(300)))
        .build()
        .into();
    let mut response = agent
        .get(URL)
        .call()
        .map_err(|e| Error::Download(e.to_string()))?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| Error::Download(e.to_string()))?;
    if hex::encode(Sha256::digest(&bytes)) != SHA256 {
        return Err(Error::Checksum);
    }
    let temporary = path.with_extension("onnx.part");
    fs::write(&temporary, bytes).map_err(|e| Error::Cache(e.to_string()))?;
    fs::rename(&temporary, &path).map_err(|e| Error::Cache(e.to_string()))?;
    Ok(path)
}

pub fn remove() -> Result<(), Error> {
    let path = model_path()?;
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::Cache(e.to_string())),
    }
}

fn context(values: &[f64]) -> Result<Vec<f32>, Error> {
    if values.iter().filter(|v| v.is_finite()).count() < 4 {
        return Err(Error::TooShort);
    }
    let values = &values[values.len().saturating_sub(CONTEXT)..];
    let mut out = vec![f32::NAN; CONTEXT - values.len()];
    out.extend(values.iter().map(|v| *v as f32));
    Ok(out)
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
    values: &[f64],
    horizon: usize,
    paths: usize,
    seed: u64,
) -> Result<Forecast, Error> {
    let path = install()?;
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
        let input = Tensor::from_array(([1usize, CONTEXT], context(&history)?))
            .map_err(|e| Error::Inference(e.to_string()))?;
        let outputs = session
            .run(ort::inputs!["context" => input])
            .map_err(|e| Error::Inference(e.to_string()))?;
        let (_, data) = outputs["quantile_preds"]
            .try_extract_tensor::<f32>()
            .map_err(|e| Error::Inference(e.to_string()))?;
        let take = (horizon - quantiles.len()).min(BLOCK);
        for k in 0..take {
            let mut row = [0.0; 9];
            for q in 0..9 {
                row[q] = f64::from(data[q * BLOCK + k]);
            }
            quantiles.push(row);
            history.push(row[4]);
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
        model: MODEL_ID,
        revision: REVISION,
        median: quantiles.iter().map(|q| q[4]).collect(),
        p10: quantiles.iter().map(|q| q[0]).collect(),
        p90: quantiles.iter().map(|q| q[8]).collect(),
        quantiles,
        paths: simulated,
    })
}

pub fn provenance() -> serde_json::Value {
    serde_json::json!({
        "model": MODEL_ID,
        "revision": REVISION,
        "onnx_export_revision": EXPORT_REVISION,
        "sha256": SHA256,
        "license": "Apache-2.0",
        "source": URL,
        "installed": installed(),
        "path": model_path().ok(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_is_left_padded_and_capped() {
        let x = context(&[1.0, 2.0, 3.0, 4.0]).unwrap();
        assert_eq!(x.len(), CONTEXT);
        assert!(x[0].is_nan());
        assert_eq!(&x[CONTEXT - 4..], &[1.0, 2.0, 3.0, 4.0]);
        let long: Vec<f64> = (0..600).map(f64::from).collect();
        assert_eq!(context(&long).unwrap()[0], 88.0);
    }

    #[test]
    fn quantile_interpolation_is_bounded() {
        let q = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
        assert_eq!(interpolate(&q, 0.0), 1.0);
        assert!((interpolate(&q, 0.55) - 5.5).abs() < 1e-12);
        assert_eq!(interpolate(&q, 1.0), 9.0);
    }
}
