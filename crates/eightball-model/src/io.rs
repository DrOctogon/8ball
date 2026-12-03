//! Reading and writing models as YAML or JSON.

use std::path::Path;

use serde::Serialize;

use crate::types::Model;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Yaml,
    Json,
}

impl Format {
    /// Infer from a file extension (`.json` → JSON, everything else → YAML). An encrypted
    /// file's inner extension counts (`model.8ball.json.age` → JSON).
    pub fn from_path(path: &Path) -> Format {
        let ext = |p: &Path| p.extension().and_then(|e| e.to_str()).map(str::to_owned);
        let ext = match ext(path) {
            Some(e) if e.eq_ignore_ascii_case("age") => ext(&path.with_extension("")),
            other => other,
        };
        match ext.as_deref() {
            Some(e) if e.eq_ignore_ascii_case("json") => Format::Json,
            _ => Format::Yaml,
        }
    }
}

/// A parse failure with an optional 1-based source location.
#[derive(Debug, Clone, PartialEq, Serialize, thiserror::Error)]
#[error("{message}")]
pub struct ParseError {
    pub message: String,
    pub line: Option<u64>,
    pub column: Option<u64>,
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("cannot read {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{path}: {source}")]
    Parse {
        path: String,
        #[source]
        source: ParseError,
    },
}

pub fn from_yaml_str(s: &str) -> Result<Model, ParseError> {
    serde_saphyr::from_str::<Model>(s).map_err(|e| {
        let loc = e.location();
        ParseError {
            message: e.to_string(),
            line: loc.as_ref().map(|l| l.line()),
            column: loc.as_ref().map(|l| l.column()),
        }
    })
}

pub fn from_json_str(s: &str) -> Result<Model, ParseError> {
    serde_json::from_str::<Model>(s).map_err(|e| ParseError {
        message: e.to_string(),
        line: Some(e.line() as u64),
        column: Some(e.column() as u64),
    })
}

pub fn from_str(s: &str, format: Format) -> Result<Model, ParseError> {
    match format {
        Format::Yaml => from_yaml_str(s),
        Format::Json => from_json_str(s),
    }
}

/// Serialize to YAML. Integral floats are written as integers (`500`, not `500.0`).
pub fn to_yaml_string(model: &Model) -> String {
    // Serializing our own plain data types cannot fail.
    serde_saphyr::to_string(&presentable(model)).expect("model serializes to YAML")
}

/// Serialize to pretty JSON. Integral floats are written as integers.
pub fn to_json_string(model: &Model) -> String {
    serde_json::to_string_pretty(&presentable(model)).expect("model serializes to JSON")
}

/// Largest integer exactly representable in an f64 (2^53).
const MAX_SAFE_INT: f64 = 9_007_199_254_740_992.0;

fn presentable(model: &Model) -> serde_json::Value {
    presentable_value(serde_json::to_value(model).expect("model serializes"))
}

/// Rewrite integral floats as integers (`500` rather than `500.0`) for display.
pub fn presentable_value(v: serde_json::Value) -> serde_json::Value {
    fn walk(v: serde_json::Value) -> serde_json::Value {
        use serde_json::Value;
        match v {
            Value::Number(n) if n.is_f64() => {
                let f = n.as_f64().unwrap_or_default();
                if f.fract() == 0.0
                    && f.abs() <= MAX_SAFE_INT
                    && !(f == 0.0 && f.is_sign_negative())
                {
                    Value::from(f as i64)
                } else {
                    Value::Number(n)
                }
            }
            Value::Array(a) => Value::Array(a.into_iter().map(walk).collect()),
            Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, walk(v))).collect()),
            other => other,
        }
    }
    walk(v)
}

pub fn to_string(model: &Model, format: Format) -> String {
    match format {
        Format::Yaml => to_yaml_string(model),
        Format::Json => to_json_string(model),
    }
}

pub fn load(path: &Path) -> Result<Model, LoadError> {
    let text = std::fs::read_to_string(path).map_err(|source| LoadError::Io {
        path: path.display().to_string(),
        source,
    })?;
    from_str(&text, Format::from_path(path)).map_err(|source| LoadError::Parse {
        path: path.display().to_string(),
        source,
    })
}
