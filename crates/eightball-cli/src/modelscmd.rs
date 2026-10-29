//! Manage optional, locally executed model weights.

use std::process::ExitCode;

#[derive(clap::Subcommand)]
pub enum Action {
    /// Show the pinned model revision, license, cache path and install state.
    Status,
    /// Download and verify Chronos-Bolt Tiny (~35 MB).
    Install,
    /// Remove downloaded model weights.
    Remove,
}

pub fn cmd(action: Action, as_json: bool) -> ExitCode {
    let result = match action {
        Action::Status => Ok(eightball_tsfm::provenance()),
        Action::Install => eightball_tsfm::install().map(|path| {
            let mut value = eightball_tsfm::provenance();
            value["path"] = serde_json::json!(path);
            value
        }),
        Action::Remove => eightball_tsfm::remove().map(|()| eightball_tsfm::provenance()),
    };
    match result {
        Ok(value) => {
            if as_json {
                println!("{}", serde_json::to_string_pretty(&value).expect("json"));
            } else {
                println!("model:     {}", value["model"].as_str().unwrap_or(""));
                println!("revision:  {}", value["revision"].as_str().unwrap_or(""));
                println!("license:   {}", value["license"].as_str().unwrap_or(""));
                println!("installed: {}", value["installed"]);
                if let Some(path) = value["path"].as_str() {
                    println!("path:      {path}");
                }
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
