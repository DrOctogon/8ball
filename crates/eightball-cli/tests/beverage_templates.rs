//! The functional beverage templates (e40): `8ball validate --strict` finds nothing, `8ball run --seed 7`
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
fn beverage_retail_launch_tests_the_region_first() {
    let run = clean_run("beverage-retail-launch");
    let strong = mean(&run, "profit_strong");
    assert!((0.95e3..1.2e3).contains(&strong), "strong {strong}");
    let weak = mean(&run, "profit_weak");
    assert!((-1.1e3..-0.9e3).contains(&weak), "weak {weak}");
    let delisted = mean(&run, "delisted_moderate");
    assert!(
        (0.1..0.2).contains(&delisted),
        "moderate delisted {delisted}"
    );
    let tree = json_of(
        &["--json", "tree", "--seed", "7"],
        &model("beverage-retail-launch"),
    );
    assert_eq!(tree["policy"][0]["option"], "region first");
    let ce = tree["value"].as_f64().unwrap();
    assert!((50.0..120.0).contains(&ce), "certainty equivalent {ce}");
}

#[test]
fn beverage_copacker_vs_own_line_is_a_close_call_on_volume() {
    let run = clean_run("beverage-copacker-vs-own-line");
    let saving = output(&run, "npv_saving");
    let m = saving["summary"]["mean"].as_f64().unwrap();
    // An independent numpy simulation of the same mechanics gives about $119k.
    assert!((50e3..200e3).contains(&m), "NPV saving {m}");
    let surplus = mean(&run, "surplus_cans");
    assert!((20e3..60e3).contains(&surplus), "surplus {surplus}");
}

#[test]
fn beverage_kombucha_shelf_life_keeps_the_90_day_code() {
    let run = clean_run("beverage-kombucha-shelf-life");
    let withdrawn = mean(&run, "withdrawn_lots");
    // The header's hand check: 52 lots × 0.48% × (1 + 8% × 4) ≈ 0.33.
    assert!(
        (0.28..0.38).contains(&withdrawn),
        "withdrawn lots {withdrawn}"
    );
    let contribution = mean(&run, "annual_contribution");
    assert!(
        (1.08e6..1.16e6).contains(&contribution),
        "contribution {contribution}"
    );
    let v = json_of(
        &["--json", "optimize", "--seed", "7"],
        &model("beverage-kombucha-shelf-life"),
    );
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    assert_eq!(best["decisions"]["code_days"], 90.0, "{best}");
    assert!(best["requirements"][0].as_f64().unwrap() <= 0.3, "{best}");
}

#[test]
fn beverage_ingredient_cost_risk_fixes_a_quarter_of_the_cans() {
    let run = clean_run("beverage-ingredient-cost-risk");
    let profit = output(&run, "gross_profit");
    let m = profit["summary"]["mean"].as_f64().unwrap();
    // Budget at today's prices: 12M × (0.95 − 0.565) = $4.62M.
    assert!((4.40e6..4.58e6).contains(&m), "gross profit {m}");
    let v = json_of(
        &["--json", "optimize", "--seed", "7"],
        &model("beverage-ingredient-cost-risk"),
    );
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    assert_eq!(best["decisions"]["can_fixed_share"], 0.25, "{best}");
    assert_eq!(best["decisions"]["sugar_forward_share"], 0.0, "{best}");
}

#[test]
fn beverage_dtc_subscription_barely_covers_its_cac() {
    let run = clean_run("beverage-dtc-subscription");
    let ltv = mean(&run, "cohort_value");
    // The header's hand check with central values gives about $49.
    assert!((42.0..52.0).contains(&ltv), "cohort value {ltv}");
    let ratio = mean(&run, "ltv_to_cac");
    assert!((1.1..1.4).contains(&ratio), "LTV/CAC {ratio}");
    let m = mean(&run, "cumulative_contribution");
    assert!((-120e3..20e3).contains(&m), "cumulative contribution {m}");
}
