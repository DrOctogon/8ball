//! `8ball encrypt` / `8ball decrypt`: passphrase-protect model and data files at rest.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use eightball_crypt::is_encrypted;

#[derive(clap::Args)]
pub struct Args {
    file: PathBuf,
    /// Output file (default: add or remove the `.age` extension).
    #[arg(long)]
    out: Option<PathBuf>,
    /// Overwrite the output file if it exists.
    #[arg(long)]
    force: bool,
}

fn finish(result: Result<(PathBuf, PathBuf), String>, verb: &str, as_json: bool) -> ExitCode {
    match result {
        Ok((file, out)) => {
            if as_json {
                println!(
                    "{}",
                    serde_json::json!({ "ok": true, "file": file, "out": out })
                );
            } else {
                println!("{verb} {} -> {}", file.display(), out.display());
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            if as_json {
                println!("{}", serde_json::json!({ "ok": false, "error": message }));
            } else {
                eprintln!("error: {message}");
            }
            ExitCode::from(1)
        }
    }
}

fn check_out(out: &Path, force: bool) -> Result<(), String> {
    if out.exists() && !force {
        return Err(format!(
            "{} already exists; use --force to overwrite it",
            out.display()
        ));
    }
    Ok(())
}

pub fn encrypt(a: Args, as_json: bool) -> ExitCode {
    let run = || {
        if is_encrypted(&a.file) {
            return Err(format!("{} is already encrypted", a.file.display()));
        }
        let out = a.out.clone().unwrap_or_else(|| {
            let mut name = a.file.clone().into_os_string();
            name.push(".age");
            name.into()
        });
        if !is_encrypted(&out) {
            return Err(format!(
                "{} must end in .age so 8ball opens it as an encrypted file",
                out.display()
            ));
        }
        check_out(&out, a.force)?;
        let plain =
            std::fs::read(&a.file).map_err(|e| format!("cannot read {}: {e}", a.file.display()))?;
        eightball_crypt::write(&out, plain)
            .map_err(|e| format!("cannot write {}: {e}", out.display()))?;
        Ok((a.file.clone(), out))
    };
    finish(run(), "encrypted", as_json)
}

pub fn decrypt(a: Args, as_json: bool) -> ExitCode {
    let run = || {
        if !is_encrypted(&a.file) {
            return Err(format!(
                "{} is not an encrypted (.age) file",
                a.file.display()
            ));
        }
        let out = a.out.clone().unwrap_or_else(|| a.file.with_extension(""));
        if is_encrypted(&out) {
            return Err(format!(
                "{} ends in .age but would hold plaintext; choose another --out",
                out.display()
            ));
        }
        check_out(&out, a.force)?;
        // Decrypt fully before creating the output, so a failure leaves nothing behind.
        let plain = eightball_crypt::read(&a.file)
            .map_err(|e| format!("cannot decrypt {}: {e}", a.file.display()))?;
        std::fs::write(&out, plain).map_err(|e| format!("cannot write {}: {e}", out.display()))?;
        Ok((a.file.clone(), out))
    };
    finish(run(), "decrypted", as_json)
}
