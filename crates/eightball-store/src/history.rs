//! Git-like local history for one model file.
//!
//! Layout, next to the model (`models/npv.8ball.yaml` → `models/.8ball/npv.8ball.yaml/`):
//! ```text
//! objects/<sha256>.yaml   exact model text (comments included), content-addressed
//! log.jsonl               one JSON entry per snapshot or recorded run (append-only)
//! branches.json           branch name → entry id
//! HEAD                    current branch name
//! ```

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use eightball_sim::SimResult;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("history I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("corrupt history file {path}: {message}")]
    Corrupt { path: String, message: String },
    #[error("unknown entry or branch '{0}'")]
    Unknown(String),
    #[error("branch '{0}' already exists")]
    BranchExists(String),
    #[error("history stores model text in plaintext, so encrypted (.age) models have no history")]
    Encrypted,
}

fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> StoreError + '_ {
    move |source| StoreError::Io {
        path: path.display().to_string(),
        source,
    }
}

/// Key statistics of one output in a recorded run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputSummary {
    pub mean: f64,
    pub std: f64,
    pub p5: f64,
    pub p50: f64,
    pub p95: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certainty: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunRecord {
    pub run_id: String,
    pub seed: u64,
    pub trials: u64,
    pub sampling: String,
    pub engine_version: String,
    pub outputs: BTreeMap<String, OutputSummary>,
}

impl RunRecord {
    pub fn from_result(r: &SimResult) -> RunRecord {
        let pct = |o: &eightball_sim::OutputResult, p: f64| {
            o.percentiles
                .iter()
                .find(|(q, _)| (q - p).abs() < 1e-9)
                .map_or(f64::NAN, |x| x.1)
        };
        RunRecord {
            run_id: r.receipt.run_id.clone(),
            seed: r.receipt.seed,
            trials: r.receipt.trials_run,
            sampling: serde_json::to_value(r.receipt.sampling)
                .ok()
                .and_then(|v| v.as_str().map(String::from))
                .unwrap_or_default(),
            engine_version: r.receipt.engine_version.to_string(),
            outputs: r
                .outputs
                .iter()
                .filter_map(|o| {
                    let s = o.summary.as_ref()?;
                    Some((
                        o.name.clone(),
                        OutputSummary {
                            mean: s.mean,
                            std: s.std,
                            p5: pct(o, 0.05),
                            p50: s.median,
                            p95: pct(o, 0.95),
                            certainty: o.certainty.as_ref().map(|c| c.certainty),
                        },
                    ))
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Short unique id (12 hex chars).
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub branch: String,
    pub time_ms: u128,
    pub message: String,
    /// SHA-256 of the exact model text.
    pub text_sha256: String,
    /// Content hash of the parsed model (formatting-insensitive), when it parsed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<RunRecord>,
}

pub struct History {
    dir: PathBuf,
}

const MAIN: &str = "main";

impl History {
    /// History directory for a model file (created on first write).
    pub fn for_model(model_path: &Path) -> History {
        let file = model_path
            .file_name()
            .map_or_else(|| "model".into(), |f| f.to_string_lossy().to_string());
        let parent = model_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        History {
            dir: parent.join(".8ball").join(file),
        }
    }

    pub fn at(dir: impl Into<PathBuf>) -> History {
        History { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn ensure(&self) -> Result<(), StoreError> {
        if self
            .dir
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("age"))
        {
            return Err(StoreError::Encrypted);
        }
        std::fs::create_dir_all(self.dir.join("objects")).map_err(io_err(&self.dir))
    }

    pub fn current_branch(&self) -> String {
        std::fs::read_to_string(self.dir.join("HEAD"))
            .map_or_else(|_| MAIN.to_string(), |s| s.trim().to_string())
    }

    pub fn branches(&self) -> Result<BTreeMap<String, String>, StoreError> {
        let p = self.dir.join("branches.json");
        match std::fs::read_to_string(&p) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| StoreError::Corrupt {
                path: p.display().to_string(),
                message: e.to_string(),
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(io_err(&p)(e)),
        }
    }

    fn write_branches(&self, b: &BTreeMap<String, String>) -> Result<(), StoreError> {
        let p = self.dir.join("branches.json");
        std::fs::write(&p, serde_json::to_string_pretty(b).expect("json") + "\n")
            .map_err(io_err(&p))
    }

    /// Every entry in the log, oldest first.
    pub fn entries(&self) -> Result<Vec<Entry>, StoreError> {
        let p = self.dir.join("log.jsonl");
        let text = match std::fs::read_to_string(&p) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(io_err(&p)(e)),
        };
        text.lines()
            .filter(|l| !l.trim().is_empty())
            .enumerate()
            .map(|(i, l)| {
                serde_json::from_str(l).map_err(|e| StoreError::Corrupt {
                    path: p.display().to_string(),
                    message: format!("line {}: {e}", i + 1),
                })
            })
            .collect()
    }

    pub fn entry(&self, id_or_branch: &str) -> Result<Entry, StoreError> {
        let id = self
            .branches()?
            .get(id_or_branch)
            .cloned()
            .unwrap_or_else(|| id_or_branch.to_string());
        let matches: Vec<Entry> = self
            .entries()?
            .into_iter()
            .filter(|e| e.id.starts_with(&id))
            .collect();
        match matches.len() {
            1 => Ok(matches.into_iter().next().expect("one")),
            _ => Err(StoreError::Unknown(id_or_branch.to_string())),
        }
    }

    /// Model text stored for an entry.
    pub fn text(&self, entry: &Entry) -> Result<String, StoreError> {
        let p = self
            .dir
            .join("objects")
            .join(format!("{}.yaml", entry.text_sha256));
        std::fs::read_to_string(&p).map_err(io_err(&p))
    }

    /// Entries reachable from a branch head (newest first).
    pub fn log(&self, branch: Option<&str>) -> Result<Vec<Entry>, StoreError> {
        let branch = branch.map_or_else(|| self.current_branch(), String::from);
        let all = self.entries()?;
        let by_id: BTreeMap<&str, &Entry> = all.iter().map(|e| (e.id.as_str(), e)).collect();
        let mut out = Vec::new();
        let mut cur = self.branches()?.get(&branch).cloned();
        while let Some(id) = cur {
            let Some(e) = by_id.get(id.as_str()) else {
                break;
            };
            out.push((*e).clone());
            cur = e.parent.clone();
        }
        Ok(out)
    }

    fn append(
        &self,
        text: &str,
        message: &str,
        run: Option<RunRecord>,
    ) -> Result<Entry, StoreError> {
        self.ensure()?;
        let text_sha256 = hex::encode(Sha256::digest(text.as_bytes()));
        let obj = self.dir.join("objects").join(format!("{text_sha256}.yaml"));
        if !obj.exists() {
            std::fs::write(&obj, text).map_err(io_err(&obj))?;
        }
        let branch = self.current_branch();
        let mut branches = self.branches()?;
        let parent = branches.get(&branch).cloned();
        let time_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let id =
            hex::encode(&Sha256::digest(format!("{parent:?}{text_sha256}{time_ms}{message}"))[..6]);
        let entry = Entry {
            id: id.clone(),
            parent,
            branch: branch.clone(),
            time_ms,
            message: message.to_string(),
            text_sha256,
            model_hash: eightball_model::io::from_yaml_str(text)
                .ok()
                .map(|m| eightball_model::content_hash(&m)),
            run,
        };
        let log = self.dir.join("log.jsonl");
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
            .map_err(io_err(&log))?;
        writeln!(f, "{}", serde_json::to_string(&entry).expect("json")).map_err(io_err(&log))?;
        branches.insert(branch, id);
        self.write_branches(&branches)?;
        Ok(entry)
    }

    /// Snapshot the model text. Returns the current head unchanged when the text is identical.
    pub fn snapshot(&self, text: &str, message: &str) -> Result<Entry, StoreError> {
        if let Some(head) = self.log(None)?.into_iter().next()
            && head.text_sha256 == hex::encode(Sha256::digest(text.as_bytes()))
            && head.run.is_none()
        {
            return Ok(head);
        }
        self.append(text, message, None)
    }

    /// Record a simulation run of this exact text (with its result summary).
    pub fn record_run(
        &self,
        text: &str,
        result: &SimResult,
        message: &str,
    ) -> Result<Entry, StoreError> {
        self.append(text, message, Some(RunRecord::from_result(result)))
    }

    /// Create a branch at `from` (default: the current head) and switch to it.
    pub fn create_branch(&self, name: &str, from: Option<&str>) -> Result<(), StoreError> {
        self.ensure()?;
        let mut b = self.branches()?;
        if b.contains_key(name) {
            return Err(StoreError::BranchExists(name.into()));
        }
        let at = match from {
            Some(f) => self.entry(f)?.id,
            None => b
                .get(&self.current_branch())
                .cloned()
                .ok_or_else(|| StoreError::Unknown(self.current_branch()))?,
        };
        b.insert(name.to_string(), at);
        self.write_branches(&b)?;
        self.switch(name)
    }

    pub fn switch(&self, name: &str) -> Result<(), StoreError> {
        if !self.branches()?.contains_key(name) {
            return Err(StoreError::Unknown(name.into()));
        }
        let p = self.dir.join("HEAD");
        std::fs::write(&p, format!("{name}\n")).map_err(io_err(&p))
    }
}
