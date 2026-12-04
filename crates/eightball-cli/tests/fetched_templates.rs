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
                "fx_effect_usd": "e39eea246e70edf5d6e99e1e342eb4e0e1a881399cdadb17afcbf31d31584fb1",
                "revenue_usd": "76381ffd524e47f4b2f00e5f22ec751c038d4442aa545457fd7cd52bb2c7b0c3",
            }),
        ),
        (
            "weather-driven-demand",
            json!({
                "profit": "d8ca8880f176cb5e352edf10940ed7f9fd4abd3c963692a669a4879cbe7ca1cd",
                "shortfall": "8134e0e4bfd6d6f35e6f0ba468778ffcd3e47fc8aa3f1b20e7e719105a91523a",
            }),
        ),
        (
            "holiday-aware-sales",
            json!({
                "gross_margin": "d4e841817dadc42006e9bd4e089234ee70892720fe755d8b8dc07c597cbc8e93",
                "units_december": "7ada4f5b34ace0f75be0f38fb9ca4aacbd77500885fd3c42a8313f377b5b7b29",
            }),
        ),
        (
            "cpi-indexed-contract",
            json!({
                "contract_value": "895af1936587fd0214bb2a0d5e02c24d37e2722a7b1c0b0d2588cb2b98524a77",
                "indexation_uplift": "f8ebddfe4c16a7c4580eb5e7aabeb83a32c21915f77bf1134ba6d89f813dfd33",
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
