//! The winery templates: `8ball validate --strict` finds nothing, `8ball run --seed 7` gives the
//! same results every time without warnings, and the headline numbers stay where the template
//! headers say.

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
fn winery_frost_yield_risk_pays_for_wind_machines() {
    let run = clean_run("winery-frost-yield-risk");
    let npv = output(&run, "npv");
    let m = npv["summary"]["mean"].as_f64().unwrap();
    assert!((250e3..330e3).contains(&m), "NPV {m}");
    let p = npv["certainty"]["certainty"].as_f64().unwrap();
    assert!((0.88..0.96).contains(&p), "P(NPV >= 0) {p}");
    let loss = mean(&run, "crop_loss_share");
    assert!((0.065..0.085).contains(&loss), "crop loss share {loss}");
}

/// The template's frost-night distribution is the snapshot's count of March-April nights with
/// T2M_MIN <= 0 °C in each season 1996-2025.
#[test]
fn winery_frost_yield_risk_frost_nights_match_the_snapshot() {
    let csv = std::fs::read_to_string(
        model("winery-frost-yield-risk").with_file_name("data/napa-daily-min-temperature.csv"),
    )
    .unwrap();
    let mut per_season = std::collections::BTreeMap::new();
    for line in csv.lines().skip(1) {
        let (date, t) = line.split_once(',').unwrap();
        let (year, month) = (&date[..4], &date[5..7]);
        let frost = matches!(month, "03" | "04") && t.parse::<f64>().unwrap() <= 0.0;
        *per_season.entry(year.to_string()).or_insert(0) += u32::from(frost);
    }
    assert_eq!(per_season.len(), 30);
    let mut weights = std::collections::BTreeMap::new();
    for n in per_season.values() {
        *weights.entry(*n).or_insert(0) += 1;
    }
    assert_eq!(
        weights.into_iter().collect::<Vec<_>>(),
        [(0, 16), (1, 7), (3, 6), (5, 1)]
    );
    let text = std::fs::read_to_string(model("winery-frost-yield-risk")).unwrap();
    for entry in [
        "{ value: 0, weight: 16 }",
        "{ value: 1, weight: 7 }",
        "{ value: 3, weight: 6 }",
        "{ value: 5, weight: 1 }",
    ] {
        assert!(text.contains(entry), "{entry}");
    }
}

#[test]
fn winery_barrel_aging_cash_releases_at_24_months() {
    let run = clean_run("winery-barrel-aging-cash");
    let npv = mean(&run, "npv");
    assert!((2.7e6..2.95e6).contains(&npv), "NPV {npv}");
    let peak = mean(&run, "peak_cash_tied_up");
    assert!((2.1e6..2.3e6).contains(&peak), "peak cash {peak}");
    let inventory = mean(&run, "peak_inventory_at_cost");
    assert!(
        (2.3e6..2.55e6).contains(&inventory),
        "peak inventory {inventory}"
    );
    let v = json_of(
        &["--json", "optimize", "--seed", "7"],
        &model("winery-barrel-aging-cash"),
    );
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    assert_eq!(best["decisions"]["release_age"], 24.0, "{best}");
}

#[test]
fn winery_club_vs_three_tier_sells_45_percent_direct() {
    let run = clean_run("winery-club-vs-three-tier");
    let first = mean(&run, "contribution");
    assert!(
        (1.0e6..1.12e6).contains(&first),
        "contribution at 10% direct {first}"
    );
    let v = json_of(
        &["--json", "optimize", "--seed", "7"],
        &model("winery-club-vs-three-tier"),
    );
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    assert_eq!(best["decisions"]["direct_share"], 0.45, "{best}");
    let top = best["objectives"][0].as_f64().unwrap();
    assert!((1.35e6..1.46e6).contains(&top), "{best}");
}

/// Federal excise of 20,000 cases with the TTB still-wine rate and the CBMA credits cited in
/// the header: 47,550 gallons × $1.07 − (30,000 × $1.00 + 17,550 × $0.90).
#[test]
fn winery_club_vs_three_tier_excise_matches_the_hand_calculation() {
    let gallons = 20_000.0 * 9.0 / 3.785_411_784;
    assert!((gallons - 47_550.0_f64).abs() < 1.0, "{gallons}");
    let excise = 47_550.0 * 1.07 - (30_000.0 * 1.00 + 17_550.0 * 0.90);
    assert!((excise - 5_083.5_f64).abs() < 1e-6, "{excise}");
    let text = std::fs::read_to_string(model("winery-club-vs-three-tier")).unwrap();
    for input in [
        "excise_rate_per_gallon: 1.07",
        "cbma_credit_first_30k: 1.00",
        "cbma_credit_next_100k: 0.90",
        "gallons_per_case: 2.3775",
    ] {
        assert!(text.contains(input), "{input}");
    }
}

#[test]
fn winery_vineyard_buy_vs_contract_keeps_contracting_in_every_scenario() {
    let run = clean_run("winery-vineyard-buy-vs-contract");
    let base = mean(&run, "npv_buy_minus_contract");
    assert!((-4.5e6..-3.4e6).contains(&base), "base NPV {base}");
    let v = json_of(
        &["--json", "scenarios", "--seed", "7"],
        &model("winery-vineyard-buy-vs-contract"),
    );
    let labels: Vec<&str> = v["comparison"]["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["label"].as_str().unwrap())
        .collect();
    assert_eq!(
        labels,
        ["base", "grape_glut", "grape_shortage", "flat_land"]
    );
    let npv = v["comparison"]["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["output"] == "npv_buy_minus_contract")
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
    assert!(means.iter().all(|m| *m < 0.0), "{means:?}");
    assert!(
        means[1] < means[0] && means[0] < means[2] && means[3] < means[0],
        "{means:?}"
    );
}

#[test]
fn winery_packaging_cost_lock_locks_half_the_glass() {
    let run = clean_run("winery-packaging-cost-lock");
    let variance = mean(&run, "budget_variance");
    assert!(
        (-12e3..-8e3).contains(&variance),
        "budget variance {variance}"
    );
    let rise = mean(&run, "glass_change");
    assert!((0.01..0.035).contains(&rise), "glass change {rise}");
    let v = json_of(
        &["--json", "optimize", "--seed", "7"],
        &model("winery-packaging-cost-lock"),
    );
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    assert_eq!(best["decisions"]["locked_share"], 0.5, "{best}");
    assert!(
        best["requirements"][0].as_f64().unwrap() >= -22_500.0,
        "{best}"
    );
}
