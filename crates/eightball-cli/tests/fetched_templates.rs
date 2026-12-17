//! The fetched-data templates (e20s09) run offline from the snapshots they ship: `8ball validate`
//! finds nothing, `8ball run` gives the same results every time and names its data sources.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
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

#[test]
fn fetched_data_templates_validate_cleanly_and_run_reproducibly() {
    // Results fingerprints (`receipt.outputs_sha256`) recorded on macOS arm64. Libm results
    // (exp, ln) in the forecast fits differ between platforms in the last bits, so they are
    // checked only there; elsewhere the run must still repeat bit for bit.
    let recorded = [
        (
            "fx-exposed-cash-flow",
            json!({
                "fx_effect_usd": "b12ab3e545218f08e0267987163b0520cff57f933c41da9b1b51ed3cd9bcc4bb",
                "revenue_usd": "c9a5fd77090942d4f6ad2db26353806696c1a47a34f7ec7e64f171552fc62eba",
            }),
        ),
        (
            "weather-driven-demand",
            json!({
                "profit": "46ea67780ebef8a02afe92ac5a66b8a0d195f47a0e5f622fd253cd6761f89bcb",
                "shortfall": "a07225281bf7557acba5ce0ed8807ccd33dc3dc8d644c12a73e606b3c5a51ead",
            }),
        ),
        (
            "holiday-aware-sales",
            json!({
                "gross_margin": "4dbe30cda91b39dce974dd36f1218bc7ad56861a073b72cd6e366bb7af3631e0",
                "units_december": "7c224ddee2db0d29fe2763263aba8442f95b022b2e86d7147968698bb1a041b6",
            }),
        ),
        (
            "cpi-indexed-contract",
            json!({
                "contract_value": "a7c167344c0c46f60d2530249a6e3b44a6213ada9143eb745b550c22cd29740c",
                "indexation_uplift": "79d23d967ece617a4085eea99a1a833d752111ccbeb7e0915931f8433709a0b8",
            }),
        ),
    ];
    for (id, fingerprint) in recorded {
        let model = root().join(format!("templates/{id}.8ball.yaml"));
        let v = json_of(&["--json", "validate"], &model);
        assert_eq!(v[0]["diagnostics"], json!([]), "{id}");
        let run = json_of(&["--json", "run"], &model);
        let again = json_of(&["--json", "run"], &model);
        assert_eq!(
            run["receipt"]["outputs_sha256"], again["receipt"]["outputs_sha256"],
            "{id}"
        );
        assert_eq!(run["warnings"], json!([]), "{id}");
        assert_eq!(run["attribution"].as_array().map(Vec::len), Some(1), "{id}");
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            assert_eq!(run["receipt"]["outputs_sha256"], fingerprint, "{id}");
        }
    }
}
