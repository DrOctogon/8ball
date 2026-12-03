//! `8ball share` / `8ball follow`: read-only LAN sharing of one saved model file (e13).

use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use eightball_share::{FetchError, Share, Snapshot};

#[derive(clap::Args)]
pub struct ShareArgs {
    /// Model file to share (saved changes reach followers within seconds).
    model: PathBuf,
    /// TCP port (0 picks a free one).
    #[arg(long, default_value_t = eightball_share::DEFAULT_PORT)]
    port: u16,
    /// Private, link-local or loopback address to listen on. Default: this machine's LAN address.
    #[arg(long)]
    bind: Option<IpAddr>,
}

#[derive(clap::Args)]
pub struct FollowArgs {
    /// Share URL printed by `8ball share`, e.g. http://192.168.1.20:4889
    url: String,
    /// The 6-digit pairing code printed by `8ball share`.
    #[arg(long)]
    code: String,
    /// Local read-only copy kept up to date.
    #[arg(long, default_value = "shared.8ball.yaml")]
    out: PathBuf,
}

pub fn share(args: ShareArgs) -> ExitCode {
    let share = match Share::start(&args.model, args.bind, args.port) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("share: {e}");
            return ExitCode::from(2);
        }
    };
    println!("url: {}", share.url);
    println!("code: {}", share.code);
    eprintln!(
        "sharing {} read-only over plain HTTP on the local network; the pairing code is the only guard (Ctrl-C to stop)",
        args.model.display()
    );
    let mut warned = false;
    loop {
        std::thread::sleep(Duration::from_millis(500));
        if share.locked() && !warned {
            warned = true;
            eprintln!(
                "share: locked after {} wrong pairing codes; restart `8ball share` for a new code",
                eightball_share::MAX_FAILURES
            );
        }
    }
}

pub fn follow(args: FollowArgs) -> ExitCode {
    let mut current: Option<Snapshot> = None;
    loop {
        let since = current.as_ref().map(|s| s.version);
        match eightball_share::fetch(&args.url, &args.code, since) {
            Ok(None) => {}
            Ok(Some(snap)) => {
                if current.as_ref().is_none_or(|c| c.sha256 != snap.sha256) {
                    if let Err(e) = write_read_only(&args.out, &snap.text) {
                        eprintln!("follow: cannot write {}: {e}", args.out.display());
                        return ExitCode::from(2);
                    }
                    println!(
                        "updated {} (version {}, sha256 {})",
                        args.out.display(),
                        snap.version,
                        &snap.sha256[..12]
                    );
                }
                current = Some(snap);
            }
            Err(FetchError::Rejected(e)) => {
                eprintln!("follow: {e}");
                return ExitCode::from(2);
            }
            Err(FetchError::Failed(e)) => {
                // A restarted share numbers versions afresh: fetch in full next time.
                current = current.map(|c| Snapshot { version: 0, ..c });
                eprintln!("follow: {e}; retrying");
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    }
}

/// Replace `out` atomically (temp file + rename) and leave it read-only.
fn write_read_only(out: &Path, text: &str) -> std::io::Result<()> {
    let dir = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = out
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, text)?;
    let mut perm = std::fs::metadata(&tmp)?.permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&tmp, perm)?;
    // Windows refuses to replace a read-only file.
    if let Ok(m) = std::fs::metadata(out) {
        let mut p = m.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        p.set_readonly(false);
        let _ = std::fs::set_permissions(out, p);
    }
    std::fs::rename(&tmp, out)
}
