//! The `promo-price-demand` template (regression with ARIMA errors): `8ball
//! validate --strict` finds nothing, `8ball run --seed 7` repeats and stays where the header
//! says, the coefficient it copies is the fitted one, and the header's backtest comparison holds.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn json_of(args: &[&str], target: &Path) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(args)
        .arg(target)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn forecast(extra: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args([
            "--json",
            "forecast",
            "--value",
            "units",
            "--regressor",
            "price",
        ])
        .args(["--horizon", "6"])
        .args(extra)
        .arg(root().join("templates/data/promo-price-demand.csv"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice::<Value>(&out.stdout).unwrap()["forecast"].take()
}

/// Backtest score (RMSE) of each method in a forecast, by method name.
fn scores(f: &Value) -> std::collections::BTreeMap<String, f64> {
    f["ranking"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["method"].as_str().unwrap().to_string(),
                r["score"].as_f64().unwrap(),
            )
        })
        .collect()
}

const FIXED: [&str; 3] = ["--arima", "1,0,0", "--arima-constant"];

#[test]
fn promo_price_demand_is_registered_and_runs_cleanly_at_seed_7() {
    let model = root().join("templates/promo-price-demand.8ball.yaml");
    let v = json_of(&["--json", "validate", "--strict"], &model);
    assert_eq!(v[0]["diagnostics"], json!([]));
    let run = json_of(&["--json", "run", "--seed", "7"], &model);
    let again = json_of(&["--json", "run", "--seed", "7"], &model);
    assert_eq!(
        run["receipt"]["outputs_sha256"],
        again["receipt"]["outputs_sha256"]
    );
    assert_eq!(run["warnings"], json!([]));
    let units = run["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "planned_units")
        .unwrap();
    // Hand check in the header: about 27,780 at the forecast prices minus 187.09 × 5.53.
    let mean = units["summary"]["mean"].as_f64().unwrap();
    let sd = units["summary"]["std"].as_f64().unwrap();
    assert!((26_600.0..26_800.0).contains(&mean), "mean {mean}");
    assert!((650.0..830.0).contains(&sd), "sd {sd}");
}

#[test]
fn promo_price_demand_inputs_are_the_fitted_coefficient_and_forecast_prices() {
    let f = forecast(&[
        "--methods",
        "regression_arima",
        FIXED[0],
        FIXED[1],
        FIXED[2],
    ]);
    let fit = &f["regression_arima"];
    let c = &fit["coefficients"][0];
    assert!((c["value"].as_f64().unwrap() + 187.09).abs() < 0.01);
    assert!((c["std_error"].as_f64().unwrap() - 8.55).abs() < 0.01);
    let prices = fit["inputs"][0]["forecast"].as_array().unwrap();
    let avg = prices.iter().map(|p| p.as_f64().unwrap()).sum::<f64>() / 6.0;
    assert!((avg - 22.479).abs() < 0.001, "{avg}");
    let tpl =
        std::fs::read_to_string(root().join("templates/promo-price-demand.8ball.yaml")).unwrap();
    assert!(tpl.contains("mean: -187.09, sd: 8.55") && tpl.contains("forecast_avg_price: 22.479"));
}

#[test]
fn promo_price_demand_backtest_matches_the_header() {
    let auto = forecast(&[
        "--methods",
        "regression,arima,regression_arima",
        "--validation",
        "holdout:12",
    ]);
    let s = scores(&auto);
    // Automatic orders: regression_arima does not beat plain regression on the point forecast.
    assert!(s["regression"] < s["regression_arima"], "{s:?}");
    assert!(
        (s["regression"] - 294.1).abs() < 0.1
            && (s["arima"] - 321.2).abs() < 0.1
            && (s["regression_arima"] - 322.8).abs() < 0.1,
        "{s:?}"
    );

    let fixed = forecast(&[
        "--methods",
        "regression,arima,regression_arima",
        "--validation",
        "holdout:12",
        FIXED[0],
        FIXED[1],
        FIXED[2],
    ]);
    let s = scores(&fixed);
    assert!(
        (s["regression_arima"] - 293.3).abs() < 0.1 && (s["arima"] - 473.7).abs() < 0.1,
        "{s:?}"
    );
    assert!(
        (s["regression_arima"] - s["regression"]).abs() < 0.01 * s["regression"],
        "{s:?}"
    );

    // Automatic-order ARIMA's rolling score depends on the platform's libm (262.7 on macOS, 353.7 with
    // glibc, 360.3 on Windows: its fit lands on the unit circle in a different window; e66), so only
    // the header's claim is checked for it.
    for (extra, arima, reg_arima) in [(&[][..], None, 241.2), (&FIXED[..], Some(406.6), 220.7)] {
        let mut args = vec![
            "--methods",
            "arima,regression_arima",
            "--backtest-length",
            "24",
            "--stride",
            "3",
        ];
        args.extend_from_slice(extra);
        let s = scores(&forecast(&args));
        assert!((s["regression_arima"] - reg_arima).abs() < 0.1, "{s:?}");
        assert!(s["regression_arima"] < s["arima"], "{s:?}");
        if let Some(arima) = arima {
            assert!((s["arima"] - arima).abs() < 0.1, "{s:?}");
        }
    }
}
