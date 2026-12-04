//! Passphrase encryption of model and data files at rest, shared by every surface.
//!
//! Files ending in `.age` are age-format files with a single scrypt (passphrase) recipient.
//! They are decrypted in memory only; nothing here writes plaintext to disk.
//!
//! Passphrase source, in order: a passphrase given for this session (desktop dialog, Python
//! `passphrase=` or an earlier prompt), `EIGHTBALL_PASSPHRASE`, the OS keychain entry of the
//! same name, then an interactive prompt when the CLI enabled one and a terminal is present.

use std::io::{self, IsTerminal};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use age::secrecy::SecretString;
use eightball_model::Model;
use eightball_model::io::{Format, LoadError, from_str};

/// Environment variable and OS keychain entry holding the passphrase.
pub const PASSPHRASE_VAR: &str = "EIGHTBALL_PASSPHRASE";

static SESSION: Mutex<Option<String>> = Mutex::new(None);
static PROMPT: AtomicBool = AtomicBool::new(false);

fn session() -> MutexGuard<'static, Option<String>> {
    SESSION.lock().unwrap_or_else(PoisonError::into_inner)
}

/// True for encrypted files (`.age` extension).
pub fn is_encrypted(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("age"))
}

/// Allow an interactive terminal prompt when no passphrase is stored (the CLI only).
pub fn enable_prompt() {
    PROMPT.store(true, Ordering::Relaxed);
}

/// Use this passphrase for the rest of the process (the desktop passphrase dialog).
pub fn remember(passphrase: &str) {
    *session() = Some(passphrase.to_owned());
}

/// Run `f` with an explicit passphrase (Python `passphrase=`), then restore the previous one.
// shortcut: the passphrase is process-wide, so concurrent calls with different passphrases
// can see each other's; make it per-call if multi-passphrase concurrency is ever needed.
pub fn with_passphrase<T>(passphrase: Option<&str>, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Option<String>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            if let Some(previous) = self.0.take() {
                *session() = previous;
            }
        }
    }
    let _restore = Restore(passphrase.map(|p| session().replace(p.to_owned())));
    f()
}

/// The session, environment or keychain passphrase, without prompting.
pub fn stored_passphrase() -> io::Result<Option<String>> {
    if let Some(p) = session().clone() {
        return Ok(Some(p));
    }
    eightball_secrets::get(PASSPHRASE_VAR).map_err(io::Error::other)
}

fn resolve(path: &Path, confirm: bool) -> io::Result<String> {
    let can_prompt = PROMPT.load(Ordering::Relaxed) && io::stdin().is_terminal();
    match stored_passphrase() {
        Ok(Some(p)) => return Ok(p),
        // An unavailable keychain (e.g. a headless Linux box) still leaves the prompt.
        Err(e) if !can_prompt => return Err(e),
        _ => {}
    }
    if can_prompt {
        let p = rpassword::prompt_password(format!("passphrase for {}: ", path.display()))?;
        if p.is_empty() {
            return Err(io::Error::other("the passphrase cannot be empty"));
        }
        if confirm && rpassword::prompt_password("repeat the passphrase: ")? != p {
            return Err(io::Error::other("the passphrases do not match"));
        }
        remember(&p);
        return Ok(p);
    }
    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "a passphrase is needed: set {PASSPHRASE_VAR} or store one with `8ball credentials set passphrase`"
        ),
    ))
}

/// Passphrase to decrypt `path` (prompts once when allowed).
pub fn passphrase(path: &Path) -> io::Result<String> {
    resolve(path, false)
}

/// Passphrase to encrypt a new file (a prompt asks twice).
pub fn new_passphrase(path: &Path) -> io::Result<String> {
    resolve(path, true)
}

pub fn encrypt(plain: &[u8], passphrase: &str) -> io::Result<Vec<u8>> {
    let recipient = age::scrypt::Recipient::new(SecretString::from(passphrase.to_owned()));
    age::encrypt(&recipient, plain).map_err(io::Error::other)
}

/// Largest scrypt work factor (log2 N) accepted when decrypting.
const MAX_WORK_FACTOR: u8 = 21;

/// Decrypt fully in memory; on any failure nothing is returned.
pub fn decrypt(cipher: &[u8], passphrase: &str) -> io::Result<Vec<u8>> {
    let mut identity = age::scrypt::Identity::new(SecretString::from(passphrase.to_owned()));
    // age's default bound (this machine's 1 s work factor + 4) refuses files encrypted on a faster
    // machine when this one is slow or busy (seen on CI); a fixed 2^21 (~2 GiB) bounds the cost.
    identity.set_max_work_factor(MAX_WORK_FACTOR);
    age::decrypt(&identity, cipher).map_err(|e| match e {
        age::DecryptError::DecryptionFailed | age::DecryptError::KeyDecryptionFailed => {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "wrong passphrase (or the file is corrupted)",
            )
        }
        age::DecryptError::NoMatchingKeys => {
            io::Error::other("the file is not encrypted with a passphrase")
        }
        other => io::Error::new(
            io::ErrorKind::InvalidData,
            format!("not a valid encrypted file: {other}"),
        ),
    })
}

/// Read a file, decrypting it in memory when it is encrypted.
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    let bytes = std::fs::read(path)?;
    if !is_encrypted(path) {
        return Ok(bytes);
    }
    decrypt(&bytes, &passphrase(path)?)
}

pub fn read_to_string(path: &Path) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Write a file, encrypting it first when the path is encrypted.
pub fn write(path: &Path, contents: impl AsRef<[u8]>) -> io::Result<()> {
    if is_encrypted(path) {
        std::fs::write(path, encrypt(contents.as_ref(), &new_passphrase(path)?)?)
    } else {
        std::fs::write(path, contents)
    }
}

/// `eightball_model::io::load` that also opens encrypted models.
pub fn load_model(path: &Path) -> Result<Model, LoadError> {
    let text = read_to_string(path).map_err(|source| LoadError::Io {
        path: path.display().to_string(),
        source,
    })?;
    from_str(&text, Format::from_path(path)).map_err(|source| LoadError::Parse {
        path: path.display().to_string(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_wrong_passphrase() {
        let cipher = encrypt(b"name: secret", "right").unwrap();
        assert!(!cipher.windows(6).any(|w| w == b"secret"));
        assert_eq!(decrypt(&cipher, "right").unwrap(), b"name: secret");
        let e = decrypt(&cipher, "wrong").unwrap_err();
        assert!(e.to_string().contains("wrong passphrase"), "{e}");
        assert!(decrypt(b"not age", "right").is_err());
    }

    #[test]
    fn explicit_passphrase_is_scoped() {
        let before = session().clone();
        let seen = with_passphrase(Some("scoped"), || stored_passphrase().unwrap());
        assert_eq!(seen.as_deref(), Some("scoped"));
        assert_eq!(*session(), before);
    }
}
