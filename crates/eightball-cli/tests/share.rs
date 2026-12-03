//! `8ball share` / `8ball follow`: read-only LAN model sharing (e13s01), run on loopback.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use eightball_share::FetchError;

const MODEL: &str = "schema: 8ball/v0\nname: Shared\ninputs:\n  price: 10\nformulas:\n  revenue: price * 2\noutputs:\n  revenue: {}\n";

struct Proc(Child);

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("8ball-share-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Start `8ball share` on loopback; returns the process, URL and pairing code.
fn share(model: &Path) -> (Proc, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["share", "--bind", "127.0.0.1", "--port", "0"])
        .arg(model)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = |prefix: &str| {
        let mut l = String::new();
        out.read_line(&mut l).unwrap();
        l.trim().strip_prefix(prefix).unwrap().to_string()
    };
    let url = line("url: ");
    let code = line("code: ");
    (Proc(child), url, code)
}

fn wrong(code: &str) -> String {
    format!("{:06}", (code.parse::<u32>().unwrap() + 1) % 1_000_000)
}

#[test]
fn follow_receives_the_model_and_saved_edits() {
    let dir = temp_dir("sync");
    let model = dir.join("m.8ball.yaml");
    std::fs::write(&model, MODEL).unwrap();
    let (_share, url, code) = share(&model);
    assert!(url.starts_with("http://127.0.0.1:"), "{url}");
    assert_eq!(code.len(), 6);

    // Wrong code: rejected, no model.
    let e = eightball_share::fetch(&url, &wrong(&code), None).unwrap_err();
    assert!(
        matches!(e, FetchError::Rejected(ref m) if m.contains("pairing code")),
        "{e}"
    );
    let bad = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["follow", &url, "--code", &wrong(&code), "--out"])
        .arg(dir.join("never.yaml"))
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("pairing code"));
    assert!(!dir.join("never.yaml").exists());

    // Initial fetch by a second process.
    let copy = dir.join("copy.8ball.yaml");
    let mut child = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["follow", &url, "--code", &code, "--out"])
        .arg(&copy)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let out = BufReader::new(child.stdout.take().unwrap());
    let _follow = Proc(child);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for l in out.lines() {
            let _ = tx.send(l.unwrap());
        }
    });
    let first = rx.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(
        first.starts_with("updated") && first.contains("version 1"),
        "{first}"
    );
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), MODEL);
    assert!(std::fs::metadata(&copy).unwrap().permissions().readonly());

    // A saved edit reaches the follower within seconds.
    let edited = MODEL.replace("price: 10", "price: 12");
    std::fs::write(&model, &edited).unwrap();
    let second = rx.recv_timeout(Duration::from_secs(8)).unwrap();
    assert!(second.contains("version 2"), "{second}");
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), edited);

    let snap = eightball_share::fetch(&url, &code, None).unwrap().unwrap();
    assert_eq!((snap.text.as_str(), snap.version), (edited.as_str(), 2));
    assert_eq!(snap.sha256.len(), 64);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn share_locks_after_repeated_wrong_codes() {
    let dir = temp_dir("lock");
    let model = dir.join("m.8ball.yaml");
    std::fs::write(&model, MODEL).unwrap();
    let (_share, url, code) = share(&model);
    assert!(eightball_share::fetch(&url, &code, None).unwrap().is_some());
    for _ in 0..eightball_share::MAX_FAILURES {
        assert!(eightball_share::fetch(&url, &wrong(&code), None).is_err());
    }
    let e = eightball_share::fetch(&url, &code, None).unwrap_err();
    assert!(
        matches!(e, FetchError::Rejected(ref m) if m.contains("locked")),
        "{e}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn share_refuses_encrypted_models_and_public_addresses() {
    let dir = temp_dir("refuse");
    let age = dir.join("m.8ball.yaml.age");
    std::fs::write(&age, "age-encryption.org/v1\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["share", "--bind", "127.0.0.1", "--port", "0"])
        .arg(&age)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("refusing to share encrypted model"));

    let plain = dir.join("m.8ball.yaml");
    std::fs::write(&plain, MODEL).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["share", "--bind", "8.8.8.8", "--port", "0"])
        .arg(&plain)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("only private"));
    let _ = std::fs::remove_dir_all(&dir);
}
