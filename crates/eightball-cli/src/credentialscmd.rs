//! Store bring-your-own API keys in the native OS keychain.

use std::process::ExitCode;

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Credential {
    Openai,
    Anthropic,
    /// Bearer key for a custom OpenAI-compatible endpoint.
    Llm,
    Fred,
    Alphavantage,
    Polygon,
    Tiingo,
    /// U.S. Energy Information Administration API key.
    Eia,
    /// Open-Meteo subscription key (commercial use).
    OpenMeteo,
    /// Passphrase for encrypted (`.age`) model and data files.
    Passphrase,
}

impl Credential {
    fn env_name(self) -> &'static str {
        match self {
            Credential::Openai => "OPENAI_API_KEY",
            Credential::Anthropic => "ANTHROPIC_API_KEY",
            Credential::Llm => "EIGHTBALL_LLM_KEY",
            Credential::Fred => "FRED_API_KEY",
            Credential::Alphavantage => "ALPHAVANTAGE_API_KEY",
            Credential::Polygon => "POLYGON_API_KEY",
            Credential::Tiingo => "TIINGO_API_KEY",
            Credential::Eia => "EIA_API_KEY",
            Credential::OpenMeteo => "OPEN_METEO_API_KEY",
            Credential::Passphrase => eightball_crypt::PASSPHRASE_VAR,
        }
    }
}

#[derive(clap::Subcommand)]
pub enum Action {
    /// Prompt securely and store a credential in the OS keychain.
    Set { credential: Credential },
    /// Remove a credential from the OS keychain.
    Delete { credential: Credential },
    /// Show which credentials are available; values are never printed.
    Status,
}

pub fn cmd(action: Action, as_json: bool) -> ExitCode {
    let fail = |message: String| {
        if as_json {
            println!("{}", serde_json::json!({ "ok": false, "error": message }));
        } else {
            eprintln!("error: {message}");
        }
        ExitCode::from(1)
    };
    match action {
        Action::Set { credential } => {
            let name = credential.env_name();
            let value = match rpassword::prompt_password(format!("{name}: ")) {
                Ok(value) => value,
                Err(e) => return fail(format!("cannot read credential: {e}")),
            };
            match eightball_secrets::set(name, &value) {
                Ok(()) => {
                    if as_json {
                        println!("{}", serde_json::json!({ "ok": true, "credential": name }));
                    } else {
                        println!("stored {name} in the OS keychain");
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e.to_string()),
            }
        }
        Action::Delete { credential } => {
            let name = credential.env_name();
            match eightball_secrets::delete(name) {
                Ok(()) => {
                    if as_json {
                        println!("{}", serde_json::json!({ "ok": true, "credential": name }));
                    } else {
                        println!("deleted {name} from the OS keychain");
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e.to_string()),
            }
        }
        Action::Status => {
            let rows: Vec<_> = [
                Credential::Openai,
                Credential::Anthropic,
                Credential::Llm,
                Credential::Fred,
                Credential::Alphavantage,
                Credential::Polygon,
                Credential::Tiingo,
                Credential::Eia,
                Credential::OpenMeteo,
                Credential::Passphrase,
            ]
            .into_iter()
            .map(|credential| {
                let name = credential.env_name();
                let available = eightball_secrets::exists(name);
                (name, available)
            })
            .collect();
            if let Some((_, Err(e))) = rows.iter().find(|(_, status)| status.is_err()) {
                return fail(e.to_string());
            }
            if as_json {
                let values: serde_json::Map<String, serde_json::Value> = rows
                    .into_iter()
                    .map(|(name, status)| (name.into(), serde_json::json!(status.unwrap_or(false))))
                    .collect();
                println!("{}", serde_json::Value::Object(values));
            } else {
                for (name, status) in rows {
                    println!(
                        "{name:<24} {}",
                        if status.unwrap_or(false) {
                            "available"
                        } else {
                            "not set"
                        }
                    );
                }
            }
            ExitCode::SUCCESS
        }
    }
}
