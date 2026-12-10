//! The wine club templates (e43): `8ball validate --strict` finds nothing, `8ball run --seed 7`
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

fn mean(run: &Value, name: &str) -> f64 {
    run["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == name)
        .unwrap()["summary"]["mean"]
        .as_f64()
        .unwrap()
}

fn best_decisions(id: &str) -> (Value, f64) {
    let v = json_of(&["--json", "optimize", "--seed", "7"], &model(id));
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    (
        best["decisions"].clone(),
        best["objectives"][0].as_f64().unwrap(),
    )
}

fn text(id: &str) -> String {
    std::fs::read_to_string(model(id))
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn winery_club_growth_ltv_grows_the_club() {
    let run = clean_run("winery-club-growth-ltv");
    let npv = mean(&run, "npv");
    assert!((1.5e6..1.6e6).contains(&npv), "NPV {npv}");
    let members = mean(&run, "members");
    assert!((3_250.0..3_450.0).contains(&members), "members {members}");
    let ltv = mean(&run, "member_ltv");
    assert!((225.0..250.0).contains(&ltv), "member LTV {ltv}");
    let payback = mean(&run, "payback_months");
    assert!((7.5..8.5).contains(&payback), "payback {payback}");
}

/// The club margin a case and the long-run club size in the header's hand check, from the
/// template's inputs and the modes of its churn assumptions.
#[test]
fn winery_club_growth_ltv_hand_check_matches_the_header() {
    let margin = 360.0 * (1.0 - 0.15) * (1.0 - 0.03) - 25.0 - 8.0 - 95.0;
    assert!((margin - 168.82_f64).abs() < 1e-9, "{margin}");
    let joins = 2_500.0 * 0.03;
    let stay_new = 0.6_f64.powf(1.0 / 12.0);
    let stay_tenured = 0.82_f64.powf(1.0 / 12.0);
    let first_year = joins * 0.4 / (1.0 - stay_new);
    let tenured = joins * 0.6 / (1.0 - stay_tenured);
    assert!((first_year - 720.0).abs() < 1.0, "{first_year}");
    assert!((tenured - 2_744.0).abs() < 1.0, "{tenured}");
    let t = text("winery-club-growth-ltv");
    for input in [
        "visitors_per_month: 2500",
        "club_discount: 0.15",
        "shipping_subsidy: 25",
        "compliance_per_case: 8",
        "card_fee_rate: 0.03",
        "production_cost: 95",
        "card_decline_rate: 0.04",
        "heat_hold_share: 0.25",
        "min: 0.30, mode: 0.40, max: 0.55",
        "min: 0.12, mode: 0.18, max: 0.26",
    ] {
        assert!(t.contains(input), "{input}");
    }
}

#[test]
fn winery_club_design_pareto_front_runs_from_value_to_size() {
    clean_run("winery-club-design");
    let v = json_of(
        &["--json", "optimize", "--seed", "7"],
        &model("winery-club-design"),
    );
    let front: Vec<&Value> = v["pareto"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| &v["candidates"][i.as_u64().unwrap() as usize])
        .collect();
    assert_eq!(front.len(), 13);
    let npv_of = |c: &&Value| c["objectives"][0].as_f64().unwrap();
    let top = front
        .iter()
        .max_by(|a, b| npv_of(a).total_cmp(&npv_of(b)))
        .unwrap();
    assert_eq!(
        top["decisions"],
        json!({ "club_discount": 0.1, "shipments_per_year": 6.0, "skip_allowed": 1.0 })
    );
    let npv = top["objectives"][0].as_f64().unwrap();
    assert!((1.75e6..1.9e6).contains(&npv), "{top}");
    let members = top["objectives"][1].as_f64().unwrap();
    assert!((1_850.0..2_050.0).contains(&members), "{top}");
    assert!(
        front.iter().any(|c| c["decisions"]
            == json!({ "club_discount": 0.15, "shipments_per_year": 4.0, "skip_allowed": 1.0 })),
        "15%, four shipments and skips on the front"
    );
}

#[test]
fn winery_club_retention_spend_pays_only_for_light_outreach() {
    clean_run("winery-club-retention-spend");
    let (best, npv) = best_decisions("winery-club-retention-spend");
    assert_eq!(
        best,
        json!({ "onboarding_spend": 0.0, "events_spend": 0.0, "outreach_spend": 2.5 })
    );
    assert!((1.55e6..1.6e6).contains(&npv), "{npv}");
    let v = json_of(
        &["--json", "voi", "--output", "npv", "--seed", "7"],
        &model("winery-club-retention-spend"),
    );
    assert_eq!(v["evppi"][0]["assumption"], "outreach_max", "{v}");
    let evpi = v["evpi"].as_f64().unwrap();
    assert!((8e3..16e3).contains(&evpi), "EVPI {evpi}");
}

#[test]
fn winery_club_tiers_downgrades_pay() {
    let run = clean_run("winery-club-tiers");
    let small = mean(&run, "share_3");
    assert!((0.63..0.70).contains(&small), "3-bottle share {small}");
    let v = json_of(
        &[
            "--json",
            "decision-table",
            "--vars",
            "offer_downgrades",
            "--output",
            "npv",
            "--seed",
            "7",
        ],
        &model("winery-club-tiers"),
    );
    let with = v["cells"][0][0].as_f64().unwrap();
    let without = v["cells"][1][0].as_f64().unwrap();
    assert_eq!(v["values"][0], json!([1.0, 0.0]));
    assert!((2.3e6..2.45e6).contains(&with), "{with}");
    assert!(
        (100e3..140e3).contains(&(with - without)),
        "{with} {without}"
    );
}

#[test]
fn winery_club_acquisition_mix_skips_online_ads() {
    clean_run("winery-club-acquisition-mix");
    let (best, npv) = best_decisions("winery-club-acquisition-mix");
    assert_eq!(
        best,
        json!({ "tasting_budget": 7500.0, "events_budget": 1500.0, "referral_budget": 1600.0, "ads_budget": 0.0 })
    );
    assert!((1.83e6..1.94e6).contains(&npv), "{npv}");
}
