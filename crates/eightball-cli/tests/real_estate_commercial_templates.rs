//! The commercial real estate templates (`re-com-*`): `8ball validate --strict` finds nothing,
//! `8ball run --seed 7` gives the same results every time without warnings, and the headline
//! numbers, scenario order and optimizer picks stay where the template headers say.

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

fn certainty(run: &Value, name: &str) -> f64 {
    output(run, name)["certainty"]["certainty"]
        .as_f64()
        .unwrap()
}

/// The note every commercial template carries.
fn assert_not_advice(id: &str) {
    let text = std::fs::read_to_string(model(id)).unwrap();
    let flat = text.replace("\r\n", "\n").replace("\n# ", " ");
    assert!(
        flat.contains(
            "This model supports one decision under the stated assumptions. It is not investment \
             advice; guidance will be added in a future version of 8ball."
        ),
        "{id}"
    );
}

#[test]
fn every_commercial_template_says_it_is_not_investment_advice() {
    for id in [
        "re-com-office-lease-renew-vs-relocate",
        "re-com-multi-tenant-acquisition",
        "re-com-industrial-development",
        "re-com-refinance-rate-risk",
        "re-com-deal-portfolio",
    ] {
        assert_not_advice(id);
    }
}

#[test]
fn re_com_office_lease_renewing_is_cheaper() {
    let run = clean_run("re-com-office-lease-renew-vs-relocate");
    let saving = mean(&run, "relocation_saving");
    assert!((-700e3..-500e3).contains(&saving), "saving {saving}");
    let p = certainty(&run, "relocation_saving");
    assert!((0.04..0.09).contains(&p), "P(relocate cheaper) {p}");
    let upfront = mean(&run, "relocate_upfront");
    assert!((2.1e6..2.35e6).contains(&upfront), "upfront {upfront}");
}

#[test]
fn re_com_multi_tenant_acquisition_scenarios_rank_base_rate_shock_recession() {
    let run = clean_run("re-com-multi-tenant-acquisition");
    let irr = mean(&run, "levered_irr");
    assert!((0.06..0.075).contains(&irr), "IRR {irr}");
    let dscr = mean(&run, "min_dscr");
    assert!((1.13..1.23).contains(&dscr), "min DSCR {dscr}");
    let p = certainty(&run, "min_dscr");
    assert!((0.86..0.93).contains(&p), "P(min DSCR >= 1) {p}");
    let v = json_of(
        &["--json", "scenarios", "--seed", "7"],
        &model("re-com-multi-tenant-acquisition"),
    );
    let labels: Vec<&str> = v["comparison"]["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["base", "recession", "rate_shock"]);
    let irr_row = v["comparison"]["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["output"] == "levered_irr")
        .unwrap();
    let means: Vec<f64> = irr_row["stats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["stat"] == "mean")
        .unwrap()["values"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect();
    // Common random numbers: the base run of `scenarios` is the plain run.
    assert_eq!(means[0], irr);
    assert!(means[1] < means[2] && means[2] < means[0], "{means:?}");
    assert!(means[1] < 0.0 && means[2] > 0.0, "{means:?}");
}

/// The loan sizing in the header: the DSCR test binds at $7.93M; depreciation is 1/39 of the
/// building's share of the purchase cost.
#[test]
fn re_com_multi_tenant_acquisition_loan_matches_the_hand_calculation() {
    let monthly = 0.0687 / 12.0;
    let constant = 12.0 * monthly / (1.0 - (1.0_f64 + monthly).powi(-360));
    let noi = 869_000.0 * 0.95 - 60_000.0 * 0.75;
    let loan = (0.65 * 12.5e6_f64)
        .min(noi / (1.25 * constant))
        .min(noi / 0.09);
    assert!((loan - 7_925_233.0_f64).abs() < 1.0, "{loan}");
    let depreciation = 12.5e6 * 1.015 * 0.8 / 39.0;
    assert!((depreciation - 260_256.4_f64).abs() < 0.1, "{depreciation}");
    let text = std::fs::read_to_string(model("re-com-multi-tenant-acquisition")).unwrap();
    for input in [
        "recovery_years: 39",
        "treasury_10y: 0.0497",
        "ltv_max: 0.65",
        "dscr_min: 1.25",
        "debt_yield_min: 0.09",
    ] {
        assert!(text.contains(input), "{input}");
    }
}

#[test]
fn re_com_industrial_development_holding_beats_selling_by_little() {
    let m = model("re-com-industrial-development");
    let run = clean_run("re-com-industrial-development");
    let poc = mean(&run, "profit_on_cost");
    assert!((0.02..0.045).contains(&poc), "profit on cost {poc}");
    let spread = mean(&run, "development_spread");
    assert!((0.001..0.005).contains(&spread), "spread {spread}");
    let cost = mean(&run, "total_cost");
    assert!((18.2e6..18.8e6).contains(&cost), "total cost {cost}");
    let v = json_of(&["--json", "optimize", "--seed", "7"], &m);
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    assert_eq!(best["decisions"]["hold"], 1.0, "{best}");
}

#[test]
fn re_com_refinance_rate_risk_needs_equity_in_most_trials() {
    let run = clean_run("re-com-refinance-rate-risk");
    let p = certainty(&run, "refinance_gap");
    assert!(
        (0.30..0.43).contains(&p),
        "P(proceeds cover the balance) {p}"
    );
    let equity = mean(&run, "equity_needed");
    assert!((1.3e6..1.85e6).contains(&equity), "equity needed {equity}");
    let risk = &output(&run, "equity_needed")["risk"];
    assert_eq!(risk["tail"], "upper");
    let cvar = risk["cvar"].as_f64().unwrap();
    assert!((4.8e6..6.3e6).contains(&cvar), "CVaR {cvar}");
}

#[test]
fn re_com_deal_portfolio_picks_development_retail_and_storage() {
    let m = model("re-com-deal-portfolio");
    let run = clean_run("re-com-deal-portfolio");
    // The plain run (office, development, storage) breaks the CVaR limit.
    let cvar = output(&run, "value_created")["risk"]["cvar"]
        .as_f64()
        .unwrap();
    assert!(cvar < -4.8e6, "CVaR {cvar}");
    let v = json_of(&["--json", "optimize", "--seed", "7"], &m);
    assert_eq!(v["candidates"].as_array().unwrap().len(), 64);
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    let taken: Vec<&str> = best["decisions"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, x)| x.as_f64() == Some(1.0))
        .map(|(k, _)| k.as_str())
        .collect();
    assert_eq!(
        taken,
        ["take_development", "take_retail", "take_storage"],
        "{best}"
    );
    let top = best["objectives"][0].as_f64().unwrap();
    assert!((1.6e6..1.9e6).contains(&top), "{best}");
    assert!(
        best["requirements"][0].as_f64().unwrap() >= -4.8e6,
        "{best}"
    );
}
