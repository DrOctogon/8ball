//! `8ball data refresh`: rewrite fetch-backed data snapshots.

use std::path::PathBuf;
use std::process::ExitCode;

#[derive(clap::Subcommand)]
pub enum Action {
    /// Fetch the `fetch:` request of data entries and rewrite their snapshot files (and
    /// `<source>.meta.json`). Runs and validation never fetch; this is the only command that does.
    Refresh {
        file: PathBuf,
        /// Data entries to refresh (default: every entry with `fetch:`).
        names: Vec<String>,
    },
}

pub fn cmd(action: Action, as_json: bool) -> ExitCode {
    let Action::Refresh { file, names } = action;
    let model = match eightball_crypt::load_model(&file) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let base = crate::run::base_dir(&file).unwrap_or_else(|| PathBuf::from("."));
    let refreshed = match eightball_connectors::refresh(&model, &base, &names) {
        Ok(r) => r,
        Err(e) => {
            if as_json {
                println!("{}", serde_json::json!({ "ok": false, "error": e }));
            } else {
                eprintln!("error: {e}");
            }
            return ExitCode::from(1);
        }
    };
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(
                &serde_json::json!({ "ok": true, "refreshed": refreshed })
            )
            .expect("json")
        );
    } else if refreshed.is_empty() {
        println!("no data entries with `fetch:` in {}", file.display());
    } else {
        for r in &refreshed {
            println!(
                "{}: {} values, {} … {} → {}\n  {}",
                r.name,
                r.values,
                r.first.as_deref().unwrap_or(""),
                r.last.as_deref().unwrap_or(""),
                r.source,
                r.meta.attribution
            );
        }
    }
    ExitCode::SUCCESS
}
