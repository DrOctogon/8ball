//! Small OS-keychain boundary shared by the CLI, connectors and AI providers.
//!
//! Environment variables deliberately take precedence so headless/CI deployments remain simple.

use std::fmt;

const SERVICE: &str = "dev.eightball";

#[derive(Debug)]
pub struct SecretError(String);

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SecretError {}

fn entry(name: &str) -> Result<keyring::Entry, SecretError> {
    keyring::Entry::new(SERVICE, name)
        .map_err(|e| SecretError(format!("cannot open the OS keychain: {e}")))
}

/// Read a secret. An environment variable with the same name overrides the keychain.
pub fn get(name: &str) -> Result<Option<String>, SecretError> {
    if let Some(value) = std::env::var(name).ok().filter(|v| !v.trim().is_empty()) {
        return Ok(Some(value));
    }
    match entry(name)?.get_password() {
        Ok(value) if !value.trim().is_empty() => Ok(Some(value)),
        Ok(_) | Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(SecretError(format!(
            "cannot read {name} from the OS keychain: {e}"
        ))),
    }
}

/// Store a non-empty secret in the native OS keychain.
pub fn set(name: &str, value: &str) -> Result<(), SecretError> {
    if value.trim().is_empty() {
        return Err(SecretError("the secret cannot be empty".into()));
    }
    entry(name)?
        .set_password(value)
        .map_err(|e| SecretError(format!("cannot store {name} in the OS keychain: {e}")))
}

/// Delete a secret. Deleting an absent entry succeeds.
pub fn delete(name: &str) -> Result<(), SecretError> {
    match entry(name)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(SecretError(format!(
            "cannot delete {name} from the OS keychain: {e}"
        ))),
    }
}

/// True when either the environment or keychain supplies this credential.
pub fn exists(name: &str) -> Result<bool, SecretError> {
    get(name).map(|v| v.is_some())
}
