//! The nail-industry templates: `8ball validate --strict` finds nothing, `8ball run --seed 7`
//! gives the same results every time without warnings, and the headline numbers stay where the
//! template headers say.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

fn model(id: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../templates/{id}.8ball.yaml"))
}

fn json_of(args: &[&str], model: &Path) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(args)
        .arg(model)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

/// Validates strictly, runs twice with seed 7 with the same results and no warnings; returns the run.
fn clean_run(id: &str) -> Value {
    let m = model(id);
    let v = json_of(&["--json", "validate", "--strict"], &m);
    assert_eq!(v[0]["diagnostics"], json!([]), "{id}");
    let run = json_of(&["--json", "run", "--seed", "7"], &m);
    let again = json_of(&["--json", "run", "--seed", "7"], &m);
    assert_eq!(
        run["receipt"]["outputs_sha256"], again["receipt"]["outputs_sha256"],
        "{id}"
    );
    assert_eq!(run["warnings"], json!([]), "{id}");
    run
}

fn output<'a>(run: &'a Value, name: &str) -> &'a Value {
    run["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == name)
        .unwrap()
}

fn mean(run: &Value, name: &str) -> f64 {
    output(run, name)["summary"]["mean"].as_f64().unwrap()
}

#[test]
fn nail_gel_polish_launch_goes_national_now() {
    let run = clean_run("nail-gel-polish-launch");
    let strong = mean(&run, "profit_strong");
    assert!((2.5e3..3.0e3).contains(&strong), "strong {strong}");
    let weak = mean(&run, "profit_weak");
    assert!((-1.2e3..-0.8e3).contains(&weak), "weak {weak}");
    let tree = json_of(
        &["--json", "tree", "--seed", "7"],
        &model("nail-gel-polish-launch"),
    );
    assert_eq!(tree["policy"][0]["option"], "national launch now");
    let ce = tree["value"].as_f64().unwrap();
    assert!((300.0..450.0).contains(&ce), "certainty equivalent {ce}");
}
