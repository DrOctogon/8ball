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
    let club = mean(&run, "club_value");
    let terminal = mean(&run, "terminal_value");
    assert!(
        (club - npv - terminal).abs() < 1e-6,
        "{club} {npv} {terminal}"
    );
    assert!((2.6e6..2.8e6).contains(&club), "club value {club}");
    let ltv = mean(&run, "member_ltv");
    assert!((310.0..350.0).contains(&ltv), "member LTV {ltv}");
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

/// The headers' terminal value at month 60 (tenured × V_t + first-year × V_n + joins ×
/// stay_new^12 × A × (V_t − V_n)) equals running the month-60 cohorts off with no new joins.
#[test]
fn winery_club_terminal_value_closed_form_matches_a_run_off() {
    let r = 1.1_f64.powf(1.0 / 12.0) - 1.0;
    let g = (360.0 * 0.85 * 0.97 - 25.0 - 8.0 - 95.0) / 12.0;
    let (joins, sn, st) = (75.0, 0.6_f64.powf(1.0 / 12.0), 0.82_f64.powf(1.0 / 12.0));
    let survival = |age: i32| {
        if age <= 12 {
            sn.powi(age)
        } else {
            sn.powi(12) * st.powi(age - 12)
        }
    };
    // Members in month t: today's 3,000 (tenured) and one cohort for each month 1..=60.
    let members = |t: i32| {
        3_000.0 * st.powi(t)
            + (1..=t.min(60))
                .map(|j| joins * survival(t - j))
                .sum::<f64>()
    };
    let run_off: f64 = (61..=3_000)
        .map(|t| members(t) * g / (1.0 + r).powi(t - 60))
        .sum();
    let first_year: f64 = (0..12).map(|a| joins * survival(a)).sum();
    let tenured = members(60) - first_year;
    let value = |s: f64| g * s / (1.0 + r - s);
    let annuity_12 = (1.0 - (1.0 + r).powi(-12)) / r;
    let closed = tenured * value(st)
        + first_year * value(sn)
        + joins * sn.powi(12) * annuity_12 * (value(st) - value(sn));
    assert!(
        (closed - run_off).abs() < 1e-6 * run_off,
        "{closed} {run_off}"
    );
    assert!((closed - 1_832_102.0).abs() < 1.0, "{closed}");
    assert!(
        (closed / 1.1_f64.powi(5) - 1_137_591.0).abs() < 1.0,
        "{closed}"
    );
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
    assert_eq!(front.len(), 5);
    let value_of = |c: &&Value| c["objectives"][0].as_f64().unwrap();
    let top = front
        .iter()
        .max_by(|a, b| value_of(a).total_cmp(&value_of(b)))
        .unwrap();
    assert_eq!(
        top["decisions"],
        json!({ "club_discount": 0.2, "shipments_per_year": 4.0, "skip_allowed": 1.0 })
    );
    let club = top["objectives"][0].as_f64().unwrap();
    assert!((2.85e6..3.05e6).contains(&club), "{top}");
    let members = top["objectives"][1].as_f64().unwrap();
    assert!((4_800.0..5_100.0).contains(&members), "{top}");
    assert!(
        front.iter().any(|c| c["decisions"]
            == json!({ "club_discount": 0.25, "shipments_per_year": 4.0, "skip_allowed": 1.0 })),
        "25%, four shipments and skips on the front"
    );
    // The 5-year-NPV favourite (10%, six shipments) shrinks the club and is off the front.
    assert!(
        !front.iter().any(|c| c["decisions"]
            == json!({ "club_discount": 0.1, "shipments_per_year": 6.0, "skip_allowed": 1.0 })),
        "10%, six shipments off the front"
    );
}

#[test]
fn winery_club_retention_spend_pays_for_all_three_programmes() {
    clean_run("winery-club-retention-spend");
    let (best, club) = best_decisions("winery-club-retention-spend");
    assert_eq!(
        best,
        json!({ "onboarding_spend": 20.0, "events_spend": 10.0, "outreach_spend": 7.5 })
    );
    assert!((2.9e6..3.1e6).contains(&club), "{club}");
    let v = json_of(
        &["--json", "voi", "--output", "club_value", "--seed", "7"],
        &model("winery-club-retention-spend"),
    );
    assert_eq!(v["evppi"][0]["assumption"], "events_max", "{v}");
    let evpi = v["evpi"].as_f64().unwrap();
    assert!((45e3..75e3).contains(&evpi), "EVPI {evpi}");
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
            "club_value",
            "--seed",
            "7",
        ],
        &model("winery-club-tiers"),
    );
    let with = v["cells"][0][0].as_f64().unwrap();
    let without = v["cells"][1][0].as_f64().unwrap();
    assert_eq!(v["values"][0], json!([1.0, 0.0]));
    assert!((3.45e6..3.65e6).contains(&with), "{with}");
    assert!(
        (230e3..300e3).contains(&(with - without)),
        "{with} {without}"
    );
}

#[test]
fn winery_club_acquisition_mix_skips_online_ads() {
    clean_run("winery-club-acquisition-mix");
    let (best, club) = best_decisions("winery-club-acquisition-mix");
    assert_eq!(
        best,
        json!({ "tasting_budget": 7500.0, "events_budget": 1500.0, "referral_budget": 1600.0, "ads_budget": 0.0 })
    );
    assert!((3.1e6..3.35e6).contains(&club), "{club}");
}

fn stat<'a>(scenarios: &'a Value, output: &str, stat: &str) -> &'a Vec<Value> {
    let out = scenarios["comparison"]["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["output"] == output)
        .unwrap();
    out["stats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["stat"] == stat)
        .unwrap()["values"]
        .as_array()
        .unwrap()
}

#[test]
fn winery_club_loyalty_points_status_tiers_beat_no_programme() {
    let id = "winery-club-loyalty-points";
    // A plain run is no programme: no points owed and no gain.
    let run = clean_run(id);
    assert_eq!(mean(&run, "gain_vs_no_programme"), 0.0);
    assert_eq!(mean(&run, "points_liability"), 0.0);
    let v = json_of(&["--json", "scenarios", "--seed", "7"], &model(id));
    let names: Vec<&str> = v["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "base",
            "flat_points",
            "anniversary_bonus",
            "status_tiers",
            "expiring_points"
        ]
    );
    let f =
        |values: &Vec<Value>| -> Vec<f64> { values.iter().map(|x| x.as_f64().unwrap()).collect() };
    let club = f(stat(&v, "club_value", "mean"));
    let gain = f(stat(&v, "gain_vs_no_programme", "mean"));
    let beats = f(stat(&v, "gain_vs_no_programme", "certainty"));
    let p5 = f(stat(&v, "club_value", "p5"));
    let liability = f(stat(&v, "points_liability", "mean"));
    assert!((2.6e6..2.8e6).contains(&club[0]), "{club:?}");
    assert!((40e3..100e3).contains(&gain[1]), "flat {gain:?}");
    assert!((20e3..80e3).contains(&gain[2]), "anniversary {gain:?}");
    assert!((140e3..220e3).contains(&gain[3]), "tiers {gain:?}");
    assert!((-90e3..-25e3).contains(&gain[4]), "expiring {gain:?}");
    assert!(
        beats[0] == 0.0 && beats[3] > 0.88 && beats[4] < 0.25,
        "{beats:?}"
    );
    // Silver and Gold has the best 5th percentile too.
    assert!((0..5).all(|i| i == 3 || p5[3] > p5[i]), "{p5:?}");
    assert!((4e3..8e3).contains(&liability[3]), "{liability:?}");
    for i in 1..5 {
        assert!(
            (gain[i] - (club[i] - club[0])).abs() < 1e-6 * club[0],
            "{i}"
        );
    }
    // The decision gives the same club values as the scenarios (same seed, trials, sampling).
    for (stat_args, values) in [
        (vec!["--stat", "mean"], &club),
        (vec!["--stat", "percentile", "--p", "0.05"], &p5),
    ] {
        let mut args = vec![
            "--json",
            "decision-table",
            "--vars",
            "choose_programme",
            "--output",
            "club_value",
            "--seed",
            "7",
        ];
        args.extend(stat_args);
        let t = json_of(&args, &model(id));
        assert_eq!(t["best"], json!({ "choose_programme": 3.0 }));
        for (i, value) in values.iter().enumerate() {
            let cell = t["cells"][i][0].as_f64().unwrap();
            assert!((cell - value).abs() < 1e-6, "{i}: {cell} {value}");
        }
    }
    let voi = json_of(
        &["--json", "voi", "--output", "club_value", "--seed", "7"],
        &model(id),
    );
    assert_eq!(voi["evppi"][0]["assumption"], "gold_cut", "{voi}");
    let evpi = voi["evpi"].as_f64().unwrap();
    assert!((2e3..12e3).contains(&evpi), "EVPI {evpi}");
}

/// The loyalty template's terminal value at month 60 (V from the margin net of points, the
/// first-year correction with the graduation month's margin, less the programme's fixed cost for
/// ever) equals running the month-60 cohorts off with no new joins, for the anniversary bonus
/// (the design with different first-year, graduation and tenured margins) and flat points.
#[test]
fn winery_club_loyalty_points_terminal_value_closed_form_matches_a_run_off() {
    let r = 1.1_f64.powf(1.0 / 12.0) - 1.0;
    let g = (360.0 * 0.85 * 0.97 - 25.0 - 8.0 - 95.0) / 12.0;
    let spend = (306.0 + 120.0) / 12.0;
    let cost = 0.8 * 95.0 / 360.0; // 20% breakage, wine at production cost
    let fixed = 12_000.0 / 12.0;
    let joins = 75.0;
    let annuity_12 = (1.0 - (1.0 + r).powi(-12)) / r;
    // (first-year churn, anniversary bonus, the header's closed form at month 60); tenured churn
    // 18% × 0.92 for both.
    for (first_year_churn, bonus, expected) in [
        (0.4 * 0.94 * 0.9, 30.0, 1_903_048.79),
        (0.4 * 0.94, 0.0, 1_905_462.64),
    ] {
        let (sn, st) = (
            (1.0_f64 - first_year_churn).powf(1.0 / 12.0),
            (1.0_f64 - 0.18 * 0.92).powf(1.0 / 12.0),
        );
        let survival = |age: i32| {
            if age <= 12 {
                sn.powi(age)
            } else {
                sn.powi(12) * st.powi(age - 12)
            }
        };
        // Month t: first-year members, graduates (age 12) and tenured members (today's 3,000 and
        // cohorts aged 12 or more) from one cohort for each month 1..=60.
        let pools = |t: i32| {
            let cohort = |j: i32| (t - j, joins * survival(t - j));
            let first: f64 = (1..=t.min(60))
                .map(cohort)
                .filter(|c| c.0 < 12)
                .map(|c| c.1)
                .sum();
            let grads: f64 = (1..=t.min(60))
                .map(cohort)
                .filter(|c| c.0 == 12)
                .map(|c| c.1)
                .sum();
            let tenured = 3_000.0 * st.powi(t)
                + (1..=t.min(60))
                    .map(cohort)
                    .filter(|c| c.0 >= 12)
                    .map(|c| c.1)
                    .sum::<f64>();
            (first, grads, tenured)
        };
        // After month 60: margin, points earned (redeemed 3 months later) and the fixed cost.
        let run_off: f64 = (61..=3_000)
            .map(|t| {
                let (first, grads, tenured) = pools(t);
                let points =
                    (first + tenured) * 0.05 * spend + bonus * (grads + (tenured - grads) / 12.0);
                ((first + tenured) * g - fixed) / (1.0 + r).powi(t - 60)
                    - points * cost / (1.0 + r).powi(t + 3 - 60)
            })
            .sum();
        let at_earning = cost / (1.0 + r).powi(3);
        let g_n = g - 0.05 * spend * at_earning;
        let g_t = g - (0.05 * spend + bonus / 12.0) * at_earning;
        let g_grad = g - (0.05 * spend + bonus) * at_earning;
        let v_n = g_n * sn / (1.0 + r - sn);
        let v_t = g_t * st / (1.0 + r - st);
        let (first, _, tenured) = pools(60);
        let closed = tenured * v_t
            + first * v_n
            + joins * sn.powi(12) * annuity_12 * (v_t - v_n + g_grad - g_n)
            - fixed / r;
        assert!(
            (closed - run_off).abs() < 1e-6 * run_off,
            "{closed} {run_off}"
        );
        assert!((closed - expected).abs() < 0.01, "{closed}");
    }
}
