//! Tauri shell. Commands are thin wrappers over engine crates; all logic lives there.

use eightball_model::{
    Diagnostic, Model, content_hash,
    io::{self, Format, ParseError},
    validate,
};
use serde::Serialize;

#[derive(Serialize)]
struct ValidationResult {
    ok: bool,
    content_hash: Option<String>,
    parse_error: Option<ParseError>,
    diagnostics: Vec<Diagnostic>,
    model: Option<Model>,
}

/// Parse and validate model text (`format`: "yaml" | "json").
#[tauri::command]
fn validate_model(text: &str, format: &str) -> ValidationResult {
    let fmt = if format.eq_ignore_ascii_case("json") {
        Format::Json
    } else {
        Format::Yaml
    };
    match io::from_str(text, fmt) {
        Err(e) => ValidationResult {
            ok: false,
            content_hash: None,
            parse_error: Some(e),
            diagnostics: vec![],
            model: None,
        },
        Ok(model) => {
            let diagnostics = validate(&model);
            let ok = diagnostics
                .iter()
                .all(|d| d.severity != eightball_model::Severity::Error);
            ValidationResult {
                ok,
                content_hash: Some(content_hash(&model)),
                parse_error: None,
                diagnostics,
                model: Some(model),
            }
        }
    }
}

/// JSON Schema of the model format.
#[tauri::command]
fn model_schema() -> serde_json::Value {
    eightball_model::json_schema()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![validate_model, model_schema])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
