//! The beauty and cosmetics templates: `8ball validate` finds nothing, `8ball run` gives the same
//! results every time without warnings, and the headline numbers stay where the templates say.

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

/// Validates cleanly, runs twice with the same results and no warnings; returns the run.
fn clean_run(id: &str) -> Value {
    let m = model(id);
    let v = json_of(&["--json", "validate"], &m);
    assert_eq!(v[0]["diagnostics"], json!([]), "{id}");
    let run = json_of(&["--json", "run"], &m);
    let again = json_of(&["--json", "run"], &m);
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
fn beauty_product_launch_breaks_even_in_about_two_thirds_of_trials() {
    let run = clean_run("beauty-product-launch");
    let npv = mean(&run, "npv");
    assert!((0.5e6..2.0e6).contains(&npv), "NPV {npv}");
    let p = output(&run, "npv")["certainty"]["certainty"]
        .as_f64()
        .unwrap();
    assert!((0.55..0.75).contains(&p), "P(NPV ≥ 0) {p}");
    let units = mean(&run, "total_units");
    assert!((450e3..750e3).contains(&units), "units {units}");
}

#[test]
fn beauty_shade_range_inventory_runs_its_initial_plan() {
    let run = clean_run("beauty-shade-range-inventory");
    let profit = mean(&run, "profit");
    assert!((450e3..600e3).contains(&profit), "profit {profit}");
    let fill = mean(&run, "fill_rate");
    assert!((0.85..0.97).contains(&fill), "fill rate {fill}");
}

#[test]
fn beauty_holiday_gift_sets_runs_its_initial_build() {
    let run = clean_run("beauty-holiday-gift-sets");
    let profit = mean(&run, "profit");
    assert!((750e3..900e3).contains(&profit), "profit {profit}");
}

#[test]
fn beauty_trade_promotion_roi_reports_tail_risk_of_incremental_profit() {
    let run = clean_run("beauty-trade-promotion-roi");
    let profit = output(&run, "incremental_profit");
    let m = profit["summary"]["mean"].as_f64().unwrap();
    assert!((5e3..20e3).contains(&m), "incremental profit {m}");
    let (var, cvar) = (
        profit["risk"]["var"].as_f64().unwrap(),
        profit["risk"]["cvar"].as_f64().unwrap(),
    );
    assert!(cvar < var && var < 0.0, "VaR {var} CVaR {cvar}");
}

#[test]
fn beauty_influencer_marketing_mix_runs_an_even_split() {
    let run = clean_run("beauty-influencer-marketing-mix");
    let m = mean(&run, "incremental_contribution");
    assert!((0.6e6..1.0e6).contains(&m), "contribution {m}");
}

#[test]
fn beauty_ingredient_cost_risk_runs_offline_from_its_snapshots() {
    let run = clean_run("beauty-ingredient-cost-risk");
    // BLS PPI and ECB rates: both sources are credited.
    assert_eq!(run["attribution"].as_array().map(Vec::len), Some(2));
    let profit = output(&run, "gross_profit");
    let m = profit["summary"]["mean"].as_f64().unwrap();
    assert!((17.0e6..17.5e6).contains(&m), "gross profit {m}");
    let var = profit["risk"]["var"].as_f64().unwrap();
    assert!((16.4e6..16.9e6).contains(&var), "VaR {var}");
    // Recorded on macOS arm64; libm results in the forecast fits differ elsewhere in the last
    // bits (see fetched_templates.rs).
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        assert_eq!(
            run["receipt"]["outputs_sha256"],
            json!({
                "gross_margin": "7c5301155f32cc55a9007e2c2c1bcc9a87d5a70c0915abe75351352fb5ea6898",
                "gross_profit": "14397e786ae8ef81f4ab68525ed2742025939f0265525f2d61682110ebebfbbb",
            })
        );
    }
}

/// The assumption's simulated mean and standard deviation.
fn assumption(run: &Value, name: &str) -> (f64, f64) {
    let a = run["assumptions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == name)
        .unwrap_or_else(|| panic!("{name}: {}", run["assumptions"]));
    (
        a["summary"]["mean"].as_f64().unwrap(),
        a["summary"]["std"].as_f64().unwrap(),
    )
}

#[test]
fn beauty_trade_promotion_roi_estimated_samples_the_estimated_elasticity() {
    let run = clean_run("beauty-trade-promotion-roi-estimated");
    // Estimate −2.84 (SE 0.156) on data generated with −2.8 (scripts/gen_beauty_sales.py).
    let (m, sd) = assumption(&run, "price_elasticity");
    assert!(
        (m + 2.84).abs() < 0.02 && (sd - 0.156).abs() < 0.01,
        "{m} {sd}"
    );
    let profit = mean(&run, "incremental_profit");
    assert!((3e3..12e3).contains(&profit), "incremental profit {profit}");
}

#[test]
fn beauty_product_launch_estimated_samples_the_estimated_lift() {
    let run = clean_run("beauty-product-launch-estimated");
    // Lift +46.0% and dip −9.1% on data generated with +45% and about −10%.
    let (lift, _) = assumption(&run, "promo_lift");
    let (dip, _) = assumption(&run, "promo_dip");
    assert!(
        (lift - 0.46).abs() < 0.01 && (dip + 0.091).abs() < 0.01,
        "{lift} {dip}"
    );
    let npv = mean(&run, "npv");
    assert!((1.0e6..2.5e6).contains(&npv), "NPV {npv}");
}
