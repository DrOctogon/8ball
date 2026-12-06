//! # eightball-model
//!
//! The `.8ball.yaml` model format: types, YAML/JSON I/O, JSON Schema generation,
//! semantic validation, and content hashing. See `specs/tech-architecture/model-format.md`.

pub mod dist;
pub mod io;
pub mod scenario;
pub mod snapshot;
pub mod types;
pub mod validate;

pub use dist::{Bandwidth, BandwidthRule, CustomEntry, Distribution, MixtureComponent};
pub use types::*;
pub use validate::{Diagnostic, NodeKind, Severity, validate};

use sha2::{Digest, Sha256};

/// JSON Schema (draft 2020-12) for the model format, generated from the Rust types.
pub fn json_schema() -> serde_json::Value {
    let schema = schemars::schema_for!(Model);
    serde_json::to_value(schema).expect("schema serializes")
}

/// SHA-256 (hex) of the model's canonical JSON form (object keys sorted, compact).
///
/// Insensitive to YAML formatting, comments and key order; sensitive to every value.
pub fn content_hash(model: &Model) -> String {
    let value = serde_json::to_value(model).expect("model serializes");
    let canonical = serde_json::to_string(&canonicalize(value)).expect("value serializes");
    hex::encode(Sha256::digest(canonical.as_bytes()))
}

fn canonicalize(v: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match v {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(
                entries
                    .into_iter()
                    .map(|(k, v)| (k, canonicalize(v)))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.into_iter().map(canonicalize).collect()),
        other => other,
    }
}
