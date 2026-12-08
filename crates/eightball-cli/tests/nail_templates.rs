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

#[test]
fn nail_salon_unit_economics_favours_commission_and_a_40_dollar_gel() {
    let run = clean_run("nail-salon-unit-economics");
    let profit = mean(&run, "profit_commission");
    assert!(
        (6.0e3..7.7e3).contains(&profit),
        "commission profit {profit}"
    );
    let booth = mean(&run, "profit_booth_rent");
    assert!((1.0e3..3.0e3).contains(&booth), "booth rent profit {booth}");
    let cats = &output(&run, "better_staffing")["text"]["categories"];
    assert_eq!(cats[0]["value"], "commission");
    let share = cats[0]["share"].as_f64().unwrap();
    assert!((0.8..0.95).contains(&share), "commission share {share}");
    let v = json_of(
        &["--json", "optimize", "--seed", "7"],
        &model("nail-salon-unit-economics"),
    );
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    assert_eq!(best["decisions"]["gel_price"], 40.0, "{best}");
}

#[test]
fn nail_press_on_dtc_subscription_barely_covers_its_cac() {
    let run = clean_run("nail-press-on-dtc-subscription");
    let ltv = mean(&run, "cohort_value");
    // The header's hand check with the modes gives about $48.
    assert!((42.0..52.0).contains(&ltv), "cohort value {ltv}");
    let ratio = mean(&run, "ltv_to_cac");
    assert!((1.0..1.2).contains(&ratio), "LTV/CAC {ratio}");
    let cumulative = output(&run, "cumulative_contribution");
    let m = cumulative["summary"]["mean"].as_f64().unwrap();
    assert!((-250e3..-130e3).contains(&m), "cumulative contribution {m}");
}

#[test]
fn nail_shade_seasonality_inventory_forecasts_spring_and_raises_the_trend_buy() {
    let run = clean_run("nail-shade-seasonality-inventory");
    let demand = mean(&run, "core_demand");
    assert!((40e3..45e3).contains(&demand), "core demand {demand}");
    let profit = mean(&run, "profit");
    assert!((160e3..185e3).contains(&profit), "profit {profit}");
    let v = json_of(
        &["--json", "optimize", "--seed", "7"],
        &model("nail-shade-seasonality-inventory"),
    );
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    let core = best["decisions"]["core_order"].as_f64().unwrap();
    let trend = best["decisions"]["trend_order"].as_f64().unwrap();
    assert!((33e3..=40e3).contains(&core), "{best}");
    assert!((12e3..=17e3).contains(&trend), "{best}");
    assert!(best["requirements"][0].as_f64().unwrap() <= 0.2, "{best}");
}

#[test]
fn nail_salon_expansion_scenarios_rank_staffing_risk_worst() {
    let run = clean_run("nail-salon-expansion-scenarios");
    let base = mean(&run, "npv");
    assert!((40e3..110e3).contains(&base), "base NPV {base}");
    let v = json_of(
        &["--json", "scenarios", "--seed", "7"],
        &model("nail-salon-expansion-scenarios"),
    );
    let labels: Vec<&str> = v["comparison"]["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["label"].as_str().unwrap())
        .collect();
    assert_eq!(
        labels,
        ["base", "slow_ramp", "technician_shortage", "franchise"]
    );
    let npv = v["comparison"]["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["output"] == "npv")
        .unwrap();
    let means: Vec<f64> = npv["stats"]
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
    assert_eq!(means[0], base);
    assert!(
        means[2] < means[1] && means[1] < means[0] && means[0] < means[3],
        "{means:?}"
    );
}

#[test]
fn nail_reformulation_compliance_pays_for_accelerated_testing() {
    let run = clean_run("nail-reformulation-compliance");
    let ready = mean(&run, "ready_month");
    // Means of the triangular development (5.67) and stability (4.33) months.
    assert!((ready - 10.0).abs() < 0.01, "ready month {ready}");
    let total = mean(&run, "total_contribution");
    assert!((3.4e6..3.7e6).contains(&total), "contribution {total}");
    let v = json_of(
        &["--json", "optimize", "--seed", "7"],
        &model("nail-reformulation-compliance"),
    );
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    assert_eq!(best["decisions"]["testing"], 2.0, "{best}");
    assert!(best["objectives"][0].as_f64().unwrap() > total, "{best}");
}
