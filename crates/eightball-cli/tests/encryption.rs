//! `8ball encrypt` / `decrypt` and transparent opening of `.age` models and data files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PASS: &str = "correct horse battery staple";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `8ball` with its own empty temp dir, so a test can prove nothing was written there.
fn bin(tmp: &Path, passphrase: &str) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_8ball"));
    c.env("EIGHTBALL_PASSPHRASE", passphrase)
        .env("TMPDIR", tmp)
        .env("TEMP", tmp)
        .env("TMP", tmp);
    c
}

fn ok(out: &Output) -> String {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = walk(dir)
        .iter()
        // Forward slashes on every OS, so the expected listings are portable.
        .map(|p| {
            p.strip_prefix(dir)
                .unwrap()
                .display()
                .to_string()
                .replace('\\', "/")
        })
        .collect();
    names.sort();
    names
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .flat_map(|e| {
            let p = e.path();
            if p.is_dir() { walk(&p) } else { vec![p] }
        })
        .collect()
}

fn outputs_hash(run_json: &str) -> serde_json::Value {
    let v: serde_json::Value = serde_json::from_str(run_json).unwrap();
    v["receipt"]["outputs_sha256"].clone()
}

#[test]
fn encrypted_model_and_data_run_like_plaintext_without_plaintext_on_disk() {
    let dir = std::env::temp_dir().join(format!("8ball-encryption-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (work, tmp) = (dir.join("work"), dir.join("tmp"));
    std::fs::create_dir_all(work.join("data")).unwrap();
    std::fs::create_dir_all(&tmp).unwrap();
    let model = std::fs::read_to_string(root().join("templates/toledo-gas.8ball.yaml")).unwrap();
    std::fs::write(work.join("gas.8ball.yaml"), &model).unwrap();
    std::fs::copy(
        root().join("templates/data/toledo-gas.csv"),
        work.join("data/toledo-gas.csv"),
    )
    .unwrap();
    let run = |file: &str, passphrase: &str| {
        bin(&tmp, passphrase)
            .args(["--json", "run", "--trials", "300", "--seed", "7"])
            .arg(work.join(file))
            .output()
            .unwrap()
    };
    let plain = outputs_hash(&ok(&run("gas.8ball.yaml", PASS)));

    // Encrypt the data file and a model that references it, then remove the plaintext.
    ok(&bin(&tmp, PASS)
        .arg("encrypt")
        .arg(work.join("data/toledo-gas.csv"))
        .output()
        .unwrap());
    std::fs::write(
        work.join("gas.8ball.yaml"),
        model.replace("data/toledo-gas.csv", "data/toledo-gas.csv.age"),
    )
    .unwrap();
    ok(&bin(&tmp, PASS)
        .args(["encrypt", "--out"])
        .arg(work.join("enc.8ball.yaml.age"))
        .arg(work.join("gas.8ball.yaml"))
        .output()
        .unwrap());
    std::fs::remove_file(work.join("gas.8ball.yaml")).unwrap();
    std::fs::remove_file(work.join("data/toledo-gas.csv")).unwrap();
    let cipher = std::fs::read(work.join("enc.8ball.yaml.age")).unwrap();
    assert!(cipher.starts_with(b"age-encryption.org/v1"));
    assert!(!String::from_utf8_lossy(&cipher).contains("Toledo"));

    let encrypted = outputs_hash(&ok(&run("enc.8ball.yaml.age", PASS)));
    assert_eq!(encrypted, plain);

    // Wrong passphrase: clear error, no results.
    let wrong = run("enc.8ball.yaml.age", "not it");
    assert_eq!(wrong.status.code(), Some(2));
    assert!(wrong.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&wrong.stderr);
    assert!(stderr.contains("wrong passphrase"), "{stderr}");

    // `fmt` writes an encrypted model back encrypted.
    ok(&bin(&tmp, PASS)
        .arg("fmt")
        .arg(work.join("enc.8ball.yaml.age"))
        .output()
        .unwrap());
    assert!(
        std::fs::read(work.join("enc.8ball.yaml.age"))
            .unwrap()
            .starts_with(b"age-encryption.org/v1")
    );

    // Decrypt refuses to overwrite, and leaves nothing behind on a wrong passphrase.
    let out = work.join("data/toledo-gas.csv");
    let failed = bin(&tmp, "not it")
        .arg("decrypt")
        .arg(work.join("data/toledo-gas.csv.age"))
        .output()
        .unwrap();
    assert!(!failed.status.success());
    assert!(!out.exists());

    assert_eq!(
        listing(&work),
        ["data/toledo-gas.csv.age", "enc.8ball.yaml.age"],
        "no plaintext next to the encrypted files"
    );
    assert!(listing(&tmp).is_empty(), "no temporary files");

    ok(&bin(&tmp, PASS)
        .arg("decrypt")
        .arg(work.join("data/toledo-gas.csv.age"))
        .output()
        .unwrap());
    assert_eq!(
        std::fs::read(&out).unwrap(),
        std::fs::read(root().join("templates/data/toledo-gas.csv")).unwrap()
    );
    let again = bin(&tmp, PASS)
        .arg("decrypt")
        .arg(work.join("data/toledo-gas.csv.age"))
        .output()
        .unwrap();
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("--force"));
    ok(&bin(&tmp, PASS)
        .args(["decrypt", "--force"])
        .arg(work.join("data/toledo-gas.csv.age"))
        .output()
        .unwrap());
}
