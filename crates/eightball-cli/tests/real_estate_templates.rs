//! The residential real estate templates (re-res-*): `8ball validate --strict` finds nothing,
//! `8ball run --seed 7` gives the same results every time without warnings, and the headline
//! numbers stay where the template headers say.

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

/// `(date, value)` rows of a snapshot in templates/data.
fn snapshot(file: &str) -> Vec<(String, f64)> {
    let text = std::fs::read_to_string(model("x").with_file_name(format!("data/{file}"))).unwrap();
    text.lines()
        .skip(1)
        .filter_map(|l| {
            let (d, v) = l.split_once(',')?;
            Some((d.to_string(), v.parse().ok()?))
        })
        .collect()
}

/// Third-quarter to third-quarter changes of the FHFA index, rounded to 4 decimals as in the templates.
fn hpi_yearly_changes(first: u32, last: u32) -> Vec<String> {
    let q3: std::collections::BTreeMap<u32, f64> = snapshot("fhfa-house-price-index.csv")
        .into_iter()
        .filter(|(d, _)| &d[5..7] == "07")
        .map(|(d, v)| (d[..4].parse().unwrap(), v))
        .collect();
    (first..=last)
        .map(|y| format!("{:.4}", q3[&y] / q3[&(y - 1)] - 1.0))
        .collect()
}

#[test]
fn re_res_single_family_rental_earns_about_7_percent_after_tax() {
    let run = clean_run("re-res-single-family-rental");
    let irr = mean(&run, "irr");
    assert!((0.065..0.08).contains(&irr), "IRR {irr}");
    let coc = mean(&run, "cash_on_cash_year_1");
    assert!((-0.085..-0.065).contains(&coc), "cash on cash {coc}");
    let loss = certainty(&run, "total_profit");
    assert!((0.01..0.06).contains(&loss), "chance of loss {loss}");
    let npv = certainty(&run, "npv");
    assert!((0.35..0.5).contains(&npv), "P(NPV >= 0) {npv}");
}

#[test]
fn re_res_single_family_rental_scenarios_order_base_rate_shock_recession() {
    let m = model("re-res-single-family-rental");
    let base = mean(&clean_run("re-res-single-family-rental"), "irr");
    let v = json_of(&["--json", "scenarios", "--seed", "7"], &m);
    let labels: Vec<&str> = v["comparison"]["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["base", "recession", "rate_shock"]);
    let irr = v["comparison"]["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["output"] == "irr")
        .unwrap();
    let means: Vec<f64> = irr["stats"]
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
    assert!(means[1] < means[2] && means[2] < means[0], "{means:?}");
    assert!(means[1] < 0.0, "{means:?}");
}

/// The appreciation entries are the snapshot's 1997-2026 yearly changes, the recession's those
/// of 2007-2016; the mortgage rate is centred on the snapshot's last MORTGAGE30US value.
#[test]
fn re_res_templates_match_the_fred_snapshots() {
    let sfr = std::fs::read_to_string(model("re-res-single-family-rental")).unwrap();
    let rvb = std::fs::read_to_string(model("re-res-rent-vs-buy")).unwrap();
    for change in hpi_yearly_changes(1997, 2026) {
        let entry = format!("{{ value: {change}, weight: 1 }}");
        assert!(sfr.contains(&entry), "{entry}");
        assert!(rvb.contains(&entry), "{entry}");
    }
    let recession = &sfr[sfr.find("  recession:").unwrap()..];
    for change in hpi_yearly_changes(2007, 2016) {
        assert!(recession.contains(&format!("{{ value: {change}, weight: 1 }}")));
    }
    let rates = snapshot("mortgage-rate-30y.csv");
    let (date, latest) = rates.last().unwrap();
    assert_eq!((date.as_str(), *latest), ("2026-12-03", 7.21));
    assert!(sfr.contains("mean: 0.0721, sd: 0.0047"));
    assert!(rvb.contains("mortgage_rate: 0.0721"));
    let vacancy = snapshot("rental-vacancy-rate.csv");
    let ten_years: Vec<f64> = vacancy
        .iter()
        .filter(|(d, _)| d.as_str() >= "2016-07-01")
        .map(|(_, v)| *v)
        .collect();
    let low = ten_years.iter().cloned().fold(f64::INFINITY, f64::min);
    let record = vacancy.iter().map(|(_, v)| *v).fold(0.0, f64::max);
    assert_eq!((low, vacancy.last().unwrap().1, record), (5.6, 7.6, 11.1));
    assert!(sfr.contains("min: 0.056, mode: 0.076, max: 0.111"));
}

#[test]
fn re_res_small_multifamily_value_add_holds() {
    let run = clean_run("re-res-small-multifamily-value-add");
    let npv = mean(&run, "npv_hold_minus_sell");
    assert!((52e3..62e3).contains(&npv), "NPV hold - sell {npv}");
    let p = certainty(&run, "npv_hold_minus_sell");
    assert!((0.74..0.80).contains(&p), "P(hold better) {p}");
    let hold = mean(&run, "irr_hold");
    let sell = mean(&run, "irr_sell");
    // Sales priced on forward NOI: sell ≈ 9.7%, hold ≈ 11.6%.
    assert!(
        (0.11..0.12).contains(&hold) && (0.093..0.102).contains(&sell),
        "{hold} {sell}"
    );
}

#[test]
fn re_res_fix_and_flip_maximum_offer_is_240k() {
    let m = model("re-res-fix-and-flip");
    let run = clean_run("re-res-fix-and-flip");
    let profit = mean(&run, "profit");
    assert!((70e3..80e3).contains(&profit), "profit at 200k {profit}");
    let table = |output: &str| -> Vec<f64> {
        let v = json_of(
            &[
                "--json",
                "decision-table",
                "--seed",
                "7",
                "--vars",
                "offer_price",
                "--output",
                output,
                "--points",
                "7",
            ],
            &m,
        );
        v["cells"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c[0].as_f64().unwrap())
            .collect()
    };
    let profits = table("profit");
    let losses = table("loss");
    assert_eq!(profits.len(), 7);
    // Offers 200k … 260k: the highest with a mean profit of at least $25,000 and a chance of
    // loss under 20% is the fifth, $240,000.
    let ok: Vec<bool> = profits
        .iter()
        .zip(&losses)
        .map(|(p, l)| *p >= 25e3 && *l <= 0.2)
        .collect();
    assert_eq!(ok, [true, true, true, true, true, false, false]);
}

#[test]
fn re_res_build_to_rent_misses_a_one_point_spread() {
    let run = clean_run("re-res-build-to-rent");
    let yoc = mean(&run, "yield_on_cost");
    assert!((0.058..0.062).contains(&yoc), "yield on cost {yoc}");
    let loss = certainty(&run, "development_profit");
    assert!((0.3..0.45).contains(&loss), "chance of loss {loss}");
    let spread = certainty(&run, "development_spread");
    assert!(spread < 0.02, "P(spread >= 1 point) {spread}");
}

#[test]
fn re_res_rent_vs_buy_breaks_even_in_year_6() {
    let run = clean_run("re-res-rent-vs-buy");
    let diff = mean(&run, "wealth_difference");
    assert!((30e3..70e3).contains(&diff), "buy - rent {diff}");
    let p = certainty(&run, "wealth_difference");
    assert!((0.6..0.78).contains(&p), "P(buy ahead) {p}");
    let years = &output(&run, "years_buying_behind")["summary"];
    assert_eq!(years["median"].as_f64().unwrap(), 6.0, "{years}");
}
