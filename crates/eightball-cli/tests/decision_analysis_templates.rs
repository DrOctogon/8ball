//! The decision analysis (`da-*`) templates: `8ball validate --strict` finds nothing, `8ball run
//! --seed 7` gives the same results every time without warnings, and the headline numbers
//! (policies, EVPI, certainty equivalents, optimizer picks) stay where the template headers say.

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

/// The template with `from` replaced by `to`, written to a scratch file.
fn variant(id: &str, from: &str, to: &str) -> PathBuf {
    // Windows checkouts have CRLF line ends; `from` may span lines.
    let text = std::fs::read_to_string(model(id))
        .unwrap()
        .replace("\r\n", "\n");
    assert!(text.contains(from), "{id}: {from}");
    let dir = std::env::temp_dir().join(format!("8ball-da-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{id}-{}.8ball.yaml", to.replace([' ', ':'], "_")));
    std::fs::write(&path, text.replacen(from, to, 1)).unwrap();
    path
}

fn tree(path: &Path) -> Value {
    json_of(&["--json", "tree", "--seed", "7"], path)
}

fn evpi_of(tree: &Value, node: &str) -> f64 {
    tree["evpi"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["node"] == node)
        .unwrap()["evpi"]
        .as_f64()
        .unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn da_market_test_value_tests_first_and_the_test_is_worth_320() {
    clean_run("da-market-test-value");
    let t = tree(&model("da-market-test-value"));
    assert_eq!(t["policy"][0]["option"], "market test first");
    assert!(close(t["value"].as_f64().unwrap(), 370.0), "{}", t["value"]);
    // The `market` node's EVPI is measured against the test plan (header: 652, not 600).
    assert!(close(evpi_of(&t, "market"), 652.0));
    // A free test is worth 520: 320 more than launching now (200), the break-even test cost.
    let free = tree(&variant(
        "da-market-test-value",
        "test_cost: 150",
        "test_cost: 0",
    ));
    assert!(
        close(free["value"].as_f64().unwrap(), 520.0),
        "{}",
        free["value"]
    );
    // With a prohibitive test cost the tree is launch now (200), and EVPI 0.4 × 2,000 − 200 = 600.
    let no_test = tree(&variant(
        "da-market-test-value",
        "test_cost: 150",
        "test_cost: 10000",
    ));
    assert_eq!(no_test["policy"][0]["option"], "launch now");
    assert!(close(no_test["value"].as_f64().unwrap(), 200.0));
    assert!(close(evpi_of(&no_test, "market"), 600.0));
}

#[test]
fn da_grape_contract_risk_attitude_flips_at_the_header_break_evens() {
    let run = clean_run("da-grape-contract-risk-attitude");
    let spot = output(&run, "spot_profit")["summary"]["mean"]
        .as_f64()
        .unwrap();
    assert!((480.0..500.0).contains(&spot), "spot mean {spot}");
    let t = tree(&model("da-grape-contract-risk-attitude"));
    assert_eq!(t["policy"][0]["option"], "spot market");
    assert!((t["value"].as_f64().unwrap() - 478.4778).abs() < 1e-4);
    assert!(close(t["expected_value"].as_f64().unwrap(), 490.0));
    // (risk tolerance, best option, certainty equivalent from the header's table)
    for (r, best, ce) in [
        ("75", "fixed contract", 460.0),
        ("102.0", "fixed contract", 460.0),
        ("102.2", "half and half", f64::NAN),
        ("150", "half and half", 465.0902),
        ("301.0", "half and half", f64::NAN),
        ("301.2", "spot market", f64::NAN),
        ("1000", "spot market", 484.3907),
    ] {
        let t = tree(&variant(
            "da-grape-contract-risk-attitude",
            "risk_tolerance: 500",
            &format!("risk_tolerance: {r}"),
        ));
        assert_eq!(t["policy"][0]["option"], best, "R = {r}");
        if !ce.is_nan() {
            assert!((t["value"].as_f64().unwrap() - ce).abs() < 1e-4, "R = {r}");
        }
    }
}

#[test]
fn da_kombucha_pilot_options_is_worth_151_over_committing_now() {
    clean_run("da-kombucha-pilot-options");
    let t = tree(&model("da-kombucha-pilot-options"));
    let policy: Vec<(String, String)> = t["policy"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["node"].as_str().unwrap().into(),
                p["option"].as_str().unwrap().into(),
            )
        })
        .collect();
    for (node, option) in [
        ("start", "pilot one region"),
        ("month6_good", "go national"),
        ("month6_poor", "extend to a second region"),
        ("month12_poor_good", "go national"),
        ("month12_poor_poor", "stop"),
    ] {
        assert!(
            policy.contains(&(node.into(), option.into())),
            "{node}: {policy:?}"
        );
    }
    assert!(
        close(t["value"].as_f64().unwrap(), 421.25),
        "{}",
        t["value"]
    );
    let now = t["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == "market_now")
        .unwrap()["value"]
        .as_f64()
        .unwrap();
    assert!(close(now, 270.0), "{now}");
}

#[test]
fn da_winery_capital_portfolio_trades_mean_for_a_safe_tail() {
    let run = clean_run("da-winery-capital-portfolio");
    // The initial decisions are the ranking's pick: tasting room and bottling line.
    let npv = output(&run, "portfolio_npv");
    let m = npv["summary"]["mean"].as_f64().unwrap();
    assert!((900.0..940.0).contains(&m), "ranking mean {m}");
    let best_of = |v: &Value| {
        let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
        let d = &best["decisions"];
        [
            "fund_tasting_room",
            "fund_bottling_line",
            "fund_frost_fans",
            "fund_club_app",
        ]
        .map(|k| d[k].as_f64().unwrap())
    };
    let v = json_of(
        &["--json", "optimize", "--seed", "7"],
        &model("da-winery-capital-portfolio"),
    );
    assert_eq!(best_of(&v), [0.0, 1.0, 1.0, 1.0]);
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    let mean = best["objectives"][0].as_f64().unwrap();
    let cvar = best["requirements"][0].as_f64().unwrap();
    assert!((740.0..780.0).contains(&mean), "mean {mean}");
    assert!((340.0..400.0).contains(&cvar), "CVaR {cvar}");
    // With the budget alone: tasting room, frost fans and club app (mean 960).
    let budget_only = json_of(
        &["--json", "optimize", "--seed", "7"],
        &variant(
            "da-winery-capital-portfolio",
            "  requirements:\n    - { output: portfolio_npv, stat: cvar, op: ge, value: 100 }\n",
            "",
        ),
    );
    assert_eq!(best_of(&budget_only), [1.0, 0.0, 1.0, 1.0]);
}

#[test]
fn da_sensitivity_and_scenarios_reads_demand_first() {
    let run = clean_run("da-sensitivity-and-scenarios");
    let profit = output(&run, "profit");
    let m = profit["summary"]["mean"].as_f64().unwrap();
    assert!((26e3..32e3).contains(&m), "mean profit {m}");
    let m = model("da-sensitivity-and-scenarios");
    let tornado = json_of(&["--json", "tornado"], &m);
    let bars = &tornado["outputs"][0]["bars"];
    assert_eq!(bars[0]["assumption"], "demand_cases");
    assert_eq!(bars[1]["assumption"], "cost_per_case");
    let table = json_of(
        &[
            "--json",
            "decision-table",
            "--vars",
            "shelf_price,cases_made",
            "--output",
            "profit",
            "--seed",
            "7",
        ],
        &m,
    );
    assert_eq!(
        table["best"],
        json!({ "cases_made": 2000.0, "shelf_price": 24.0 })
    );
    let found = json_of(
        &[
            "--json", "discover", "--output", "profit", "--below", "0", "--seed", "7",
        ],
        &m,
    );
    let rate = found["base_rate"].as_f64().unwrap();
    assert!((0.14..0.22).contains(&rate), "loss rate {rate}");
}
