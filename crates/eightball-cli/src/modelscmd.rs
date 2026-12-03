//! Manage optional, locally executed model weights.

use std::process::ExitCode;

use eightball_tsfm::ChronosModel;

#[derive(clap::Subcommand)]
pub enum Action {
    /// Show every model's pinned revisions, license, size, SHA-256, cache path and install state.
    Status,
    /// Download and verify a model: chronos-bolt-tiny (default, ~35 MB), chronos-bolt-small
    /// (~191 MB) or chronos-2-small (~114 MB).
    Install {
        #[arg(default_value = "chronos-bolt-tiny", value_parser = variant)]
        model: ChronosModel,
    },
    /// Remove downloaded model weights.
    Remove {
        #[arg(default_value = "chronos-bolt-tiny", value_parser = variant)]
        model: ChronosModel,
    },
}

pub(crate) fn variant(name: &str) -> Result<ChronosModel, String> {
    ChronosModel::from_name(name).ok_or_else(|| {
        format!("unknown model '{name}' (chronos-bolt-tiny, chronos-bolt-small, chronos-2-small)")
    })
}

fn print(value: &serde_json::Value) {
    for key in [
        "name",
        "model",
        "revision",
        "license",
        "bytes",
        "sha256",
        "installed",
        "path",
    ] {
        if !value[key].is_null() {
            let text = value[key]
                .as_str()
                .map_or_else(|| value[key].to_string(), str::to_owned);
            println!("{:<10} {text}", format!("{key}:"));
        }
    }
}

pub fn cmd(action: Action, as_json: bool) -> ExitCode {
    let result = match action {
        Action::Status => Ok(serde_json::json!({
            "models": ChronosModel::ALL.map(eightball_tsfm::provenance)
        })),
        Action::Install { model } => eightball_tsfm::install(model).map(|path| {
            let mut value = eightball_tsfm::provenance(model);
            value["path"] = serde_json::json!(path);
            value
        }),
        Action::Remove { model } => {
            eightball_tsfm::remove(model).map(|()| eightball_tsfm::provenance(model))
        }
    };
    match result {
        Ok(value) => {
            if as_json {
                println!("{}", serde_json::to_string_pretty(&value).expect("json"));
            } else if let Some(models) = value["models"].as_array() {
                for (i, model) in models.iter().enumerate() {
                    if i > 0 {
                        println!();
                    }
                    print(model);
                }
            } else {
                print(&value);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            if as_json {
                println!(
                    "{}",
                    serde_json::json!({ "ok": false, "error": e.to_string() })
                );
            } else {
                eprintln!("error: {e}");
            }
            ExitCode::from(1)
        }
    }
}
