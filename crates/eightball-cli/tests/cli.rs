use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_8ball"))
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn tmp(name: &str, body: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("8ball-cli-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, body).unwrap();
    p
}

#[test]
fn validate_templates_succeeds() {
    let out = bin()
        .arg("validate")
        .arg(root().join("templates/futura-apartments.8ball.yaml"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn validate_json_reports_diagnostics_and_exit_1() {
    let p = tmp(
        "bad.8ball.yaml",
        "schema: 8ball/v0\nname: x\nassumptions:\n  a: { dist: { type: normal, mean: 1, sd: -2 } }\noutputs: { a: {} }\n",
    );
    let out = bin().args(["--json", "validate"]).arg(&p).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v[0]["ok"], false);
    assert_eq!(v[0]["diagnostics"][0]["code"], "E005");
    assert_eq!(v[0]["diagnostics"][0]["path"], "assumptions.a.dist.sd");
}

#[test]
fn parse_errors_exit_2_with_location() {
    let p = tmp(
        "typo.8ball.yaml",
        "schema: 8ball/v0\nname: x\nsetings: {}\n",
    );
    let out = bin().args(["--json", "validate"]).arg(&p).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v[0]["parse_error"]["line"], 3);
}

#[test]
fn committed_schema_matches_generated() {
    let out = bin().arg("schema").output().unwrap();
    let generated: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let committed: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("schema/8ball-v0.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        generated, committed,
        "schema/8ball-v0.schema.json is stale: run `cargo run -p eightball-cli -- schema > schema/8ball-v0.schema.json`"
    );
}

#[test]
fn fmt_check_then_write_is_idempotent() {
    let p = tmp(
        "fmt.8ball.yaml",
        "name: x\nschema: 8ball/v0\ninputs: { a: 500.0 }\n",
    );
    let check = bin().args(["fmt", "--check"]).arg(&p).output().unwrap();
    assert_eq!(check.status.code(), Some(1));
    assert!(bin().arg("fmt").arg(&p).status().unwrap().success());
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.starts_with("schema: 8ball/v0\nname: x\n"), "{text}");
    assert!(text.contains("a: 500\n"), "{text}");
    let again = bin().args(["fmt", "--check"]).arg(&p).output().unwrap();
    assert!(again.status.success());
}

#[test]
fn hash_is_stable_across_formatting() {
    let a = tmp(
        "h1.8ball.yaml",
        "schema: 8ball/v0\nname: x\ninputs: { a: 1 }\n",
    );
    let b = tmp(
        "h2.8ball.json",
        r#"{"name":"x","inputs":{"a":1.0},"schema":"8ball/v0"}"#,
    );
    let out = bin()
        .args(["--json", "hash"])
        .arg(&a)
        .arg(&b)
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v[0]["content_hash"], v[1]["content_hash"]);
}

#[test]
fn run_json_then_replay_is_identical() {
    let model = root().join("templates/futura-apartments.8ball.yaml");
    let dir = std::env::temp_dir().join(format!("8ball-run-test-{}", std::process::id()));
    let out = bin()
        .args([
            "--json",
            "run",
            "--trials",
            "5000",
            "--seed",
            "42",
            "--sampling",
            "lhs",
            "--out",
        ])
        .arg(&dir)
        .arg(&model)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["receipt"]["trials_run"], 5000);
    assert_eq!(v["receipt"]["sampling"], "latin_hypercube");
    let c = v["outputs"][0]["certainty"]["certainty"].as_f64().unwrap();
    assert!((c - 0.909).abs() < 0.02, "{c}");
    assert_eq!(
        std::fs::read_to_string(dir.join("trials.csv"))
            .unwrap()
            .lines()
            .count(),
        5001
    );

    let replay = bin()
        .args(["--json", "replay"])
        .arg(dir.join("receipt.json"))
        .arg("--model")
        .arg(&model)
        .output()
        .unwrap();
    assert!(replay.status.success());
    let r: serde_json::Value = serde_json::from_slice(&replay.stdout).unwrap();
    assert_eq!(r["identical"], true);
    assert_eq!(r["model_matches"], true);
}

#[test]
fn run_reports_model_errors_as_json() {
    let p = tmp(
        "runbad.8ball.yaml",
        "schema: 8ball/v0\nname: x\nformulas: { a: ghost * 2 }\noutputs: { a: {} }\n",
    );
    let out = bin().args(["--json", "run"]).arg(&p).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["diagnostics"][0]["code"], "E021");
}

#[test]
fn fit_ranks_and_emits_model_syntax() {
    let mut csv = String::from("id,hours\n");
    for i in 0..200 {
        // deterministic, roughly normal data via a sum of uniforms
        let x: f64 = (0..12)
            .map(|k| (((i * 7919 + k * 104_729) % 1000) as f64) / 1000.0)
            .sum::<f64>()
            - 6.0;
        csv.push_str(&format!("{i},{}\n", 16.0 + 4.0 * x));
    }
    let p = tmp("fit.csv", &csv);
    let out = bin().args(["--json", "fit"]).arg(&p).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["column"], "hours");
    assert_eq!(v["n"], 200);
    assert!(v["fits"][0]["dist"]["type"].is_string());
    let bad = bin()
        .args(["fit", "--column", "nope"])
        .arg(&p)
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn validate_reports_formula_errors_with_schema_errors() {
    let p = tmp(
        "both.8ball.yaml",
        "schema: 8ball/v0\nname: x\nassumptions:\n  a: { dist: { type: normal, mean: 1, sd: -2 } }\nformulas:\n  b: a + ghost\noutputs: { b: {} }\n",
    );
    let out = bin().args(["--json", "validate"]).arg(&p).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let codes: Vec<&str> = v[0]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["code"].as_str().unwrap())
        .collect();
    assert!(
        codes.contains(&"E005") && codes.contains(&"E021"),
        "{codes:?}"
    );
}

#[test]
fn forecast_command_and_data_backed_model() {
    let data = root().join("templates/data/airline-passengers.csv");
    let out = bin()
        .args([
            "--json",
            "forecast",
            "--horizon",
            "6",
            "--validation",
            "holdout:12",
        ])
        .arg(&data)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["frequency"], "monthly");
    assert_eq!(v["forecast"]["period"], 12);
    assert_eq!(
        v["forecast"]["best"]["method"],
        "holt_winters_multiplicative"
    );
    assert_eq!(v["labels"][0], "1961-01-01");

    let model = root().join("templates/airline-capacity.8ball.yaml");
    let out = bin()
        .args(["--json", "run", "--trials", "2000", "--seed", "1"])
        .arg(&model)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(
        v["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains("Holt-Winters"))
    );
    let lf = v["outputs"][1]["summary"]["mean"].as_f64().unwrap();
    assert!(lf > 0.8 && lf <= 1.0, "load factor {lf}");
}

#[test]
fn regression_backed_template_runs() {
    let model = root().join("templates/tropical-shampoo.8ball.yaml");
    let out = bin()
        .args(["--json", "run", "--trials", "1000", "--seed", "1"])
        .arg(&model)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut model =
        eightball_model::io::load(&root().join("templates/toledo-gas.8ball.yaml")).unwrap();
    // Test regression-backed simulation explicitly: unbiased holdout may prefer ARIMA.
    model.forecasts.get_mut("gas_usage").unwrap().methods =
        eightball_model::MethodSelection::List(vec![
            eightball_model::ForecastMethod::MultipleLinearRegression,
        ]);
    for source in model.data.values_mut() {
        source.source = root()
            .join("templates")
            .join(&source.source)
            .display()
            .to_string();
    }
    let model = tmp(
        "toledo-regression.8ball.yaml",
        &eightball_model::io::to_yaml_string(&model),
    );
    let out = bin()
        .args(["--json", "run", "--trials", "2000", "--seed", "1"])
        .arg(&model)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let notes = v["notes"].as_array().unwrap();
    assert!(
        notes
            .iter()
            .any(|n| n.as_str().unwrap().contains("regression")),
        "{notes:?}"
    );
}

#[test]
fn batch_forecast_of_every_column() {
    let data = root().join("templates/data/toledo-gas.csv");
    let out_csv = std::env::temp_dir().join(format!("8ball-batch-{}.csv", std::process::id()));
    let out = bin()
        .args(["--json", "forecast", "--all", "--horizon", "3", "--out"])
        .arg(&out_csv)
        .arg(&data)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let names: Vec<&str> = v["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["series"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["usage_ft3", "permits", "avg_temperature_f", "unit_cost"]
    );
    let csv = std::fs::read_to_string(&out_csv).unwrap();
    assert!(
        csv.starts_with("month,usage_ft3,usage_ft3_lower,usage_ft3_upper,permits,"),
        "{csv}"
    );
    assert_eq!(csv.lines().count(), 4);
    // An explicit list works too, and a bad column fails that series only.
    let out = bin()
        .args(["forecast", "--value", "permits,nope", "--horizon", "2"])
        .arg(&data)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("nope"));
}

#[test]
fn optimize_command_finds_and_applies_a_solution() {
    let model = root().join("templates/inventory-order.8ball.yaml");
    let applied = std::env::temp_dir().join(format!("8ball-opt-{}.yaml", std::process::id()));
    let out = bin()
        .args(["--json", "optimize", "--apply"])
        .arg(&applied)
        .arg(&model)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["method"], "grid");
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    assert_eq!(best["feasible"], true);
    assert!(best["requirements"][0].as_f64().unwrap() <= 0.1);
    // The applied model runs with the chosen order quantity as its default.
    let text = std::fs::read_to_string(&applied).unwrap();
    assert!(
        text.contains(&format!(
            "initial: {}",
            best["decisions"]["order_qty"].as_f64().unwrap() as i64
        )),
        "{text}"
    );
    let out = bin().args(["validate"]).arg(&applied).output().unwrap();
    assert!(out.status.success());

    let model = root().join("templates/loan-process-improvement.8ball.yaml");
    let out = bin()
        .args(["--json", "optimize"])
        .arg(&model)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(v["pareto"].as_array().unwrap().len() >= 5);
}

#[test]
fn frontier_command_prints_points_and_writes_html() {
    let model = root().join("templates/cvar-allocation.8ball.yaml");
    let html = std::env::temp_dir().join(format!("8ball-frontier-{}.html", std::process::id()));
    let args = [
        "--points",
        "4",
        "--max-candidates",
        "40",
        "--trials",
        "2000",
    ];
    let out = bin()
        .args(["--json", "frontier"])
        .args(args)
        .arg(&model)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let points = v["points"].as_array().unwrap();
    assert!(points.len() >= 3, "{v}");
    assert!(points.iter().all(|p| p["feasible"] == true));
    let out = bin()
        .args(["frontier", "--html"])
        .arg(&html)
        .args(args)
        .arg(&model)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("max mean(portfolio_return)"), "{text}");
    assert!(
        std::fs::read_to_string(&html)
            .unwrap()
            .contains("<polyline")
    );
}

#[test]
fn forecast_long_format_panel_by_id() {
    let mut body = String::from("sku,week,units\n");
    for t in 0..30 {
        let day = 1 + t;
        let month = 1;
        body.push_str(&format!("a,2024-{month:02}-{day:02},{}\n", 10 + t));
        body.push_str(&format!(
            "b,2024-{month:02}-{day:02},{}\n",
            500 + (t % 7) * 3
        ));
    }
    let data = tmp("panel.csv", &body);
    let out = data.with_file_name("panel-forecast.csv");
    let res = bin()
        .args(["--json", "forecast"])
        .arg(&data)
        .args([
            "--id",
            "sku",
            "--horizon",
            "4",
            "--validation",
            "holdout:5",
            "--out",
        ])
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        res.status.success(),
        "{}",
        String::from_utf8_lossy(&res.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&res.stdout).unwrap();
    assert_eq!(v["summary"]["series"], 2);
    assert_eq!(v["summary"]["failed"], 0);
    assert_eq!(v["series"][0]["id"], "a");
    assert_eq!(v["series"][1]["labels"].as_array().unwrap().len(), 4);
    let csv = std::fs::read_to_string(&out).unwrap();
    assert_eq!(csv.lines().next(), Some("sku,week,forecast,lower,upper"));
    assert_eq!(csv.lines().count(), 1 + 2 * 4);
    // A per-series regressor has no meaning across a panel.
    let bad = bin()
        .arg("forecast")
        .arg(&data)
        .args(["--id", "sku", "--regressor", "units"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn forecast_expanding_windows_single_series_and_cli_validation() {
    let mut body = String::from("period,units\n");
    for t in 1..=16 {
        body.push_str(&format!("{t},{t}\n"));
    }
    let file = tmp("rolling-single.csv", &body);
    let output = bin()
        .args(["--json", "forecast"])
        .arg(&file)
        .args([
            "--value",
            "units",
            "--methods",
            "single_moving_average",
            "--horizon",
            "3",
            "--backtest-length",
            "4",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let f = &v["forecast"];
    assert_eq!(f["forecast"].as_array().unwrap().len(), 3);
    assert_eq!(f["backtest"]["stride"], 1);
    assert_eq!(f["backtest"]["folds"].as_array().unwrap().len(), 4);
    assert_eq!(f["backtest"]["folds"][0]["origin"], 12);
    assert_eq!(f["backtest"]["folds"][3]["horizon"], 1);
    assert_eq!(
        f["backtest"]["methods"][0]["per_horizon"][0]["metrics"]["n"],
        4
    );
    assert_eq!(
        f["best"]["validation"],
        f["backtest"]["methods"][0]["aggregate"]
    );

    for args in [
        vec!["--stride", "2"],
        vec!["--backtest-length", "4", "--validation", "holdout:4"],
    ] {
        let bad = bin()
            .arg("forecast")
            .arg(&file)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(bad.status.code(), Some(2));
    }
    for args in [
        vec!["--stride", "0"],
        vec!["--horizon", "0"],
        vec!["--regressor", "units"],
        vec!["--event", "sale=2"],
    ] {
        let bad = bin()
            .arg("forecast")
            .arg(&file)
            .args(["--value", "units", "--backtest-length", "4"])
            .args(args)
            .output()
            .unwrap();
        assert!(!bad.status.success());
        assert!(String::from_utf8_lossy(&bad.stderr).contains("validation:"));
    }
}

#[test]
fn forecast_expanding_windows_panel_stride_and_pooled_wape() {
    let mut body = String::from("sku,period,units\n");
    for t in 1..=16 {
        body.push_str(&format!("a,{t},{t}\nb,{t},{}\n", 10 * t));
    }
    body.push_str("short,1,1\n");
    let file = tmp("rolling-panel.csv", &body);
    let output = bin()
        .args(["--json", "forecast"])
        .arg(&file)
        .args([
            "--id",
            "sku",
            "--value",
            "units",
            "--methods",
            "single_moving_average",
            "--horizon",
            "3",
            "--backtest-length",
            "5",
            "--stride",
            "2",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1)); // The short series is isolated.
    let v: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(v["summary"]["failed"], 1);
    let mut error = 0.0;
    let mut actual = 0.0;
    for entry in v["series"].as_array().unwrap() {
        if entry["forecast"].is_null() {
            assert_eq!(entry["id"], "short");
            continue;
        }
        let f = &entry["forecast"];
        let folds = f["backtest"]["folds"].as_array().unwrap();
        assert_eq!(
            folds
                .iter()
                .map(|f| f["origin"].as_u64().unwrap())
                .collect::<Vec<_>>(),
            [11, 13, 15]
        );
        assert_eq!(folds[2]["horizon"], 1);
        let multiplier = if entry["id"] == "b" { 10.0 } else { 1.0 };
        for fold in folds {
            let origin = fold["origin"].as_u64().unwrap();
            for (k, prediction) in fold["methods"][0]["forecast"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
            {
                let target = (origin + k as u64 + 1) as f64 * multiplier;
                error += (target - prediction.as_f64().unwrap()).abs();
                actual += target;
            }
        }
    }
    assert!((v["summary"]["wape"].as_f64().unwrap() - 100.0 * error / actual).abs() < 1e-9);
}

const RISK_MODEL: &str = "schema: 8ball/v0\nname: Risky\nsettings: { trials: 2000, seed: 3 }\nassumptions:\n  z: { dist: { type: normal, mean: 100, sd: 20 } }\nformulas: { cost: z }\noutputs:\n  z: { risk: { confidence: 0.9 } }\n  cost: { risk: { tail: upper } }\n";

#[test]
fn run_reports_risk_in_text_and_json() {
    let model = tmp("risk.8ball.yaml", RISK_MODEL);
    let text = bin().arg("run").arg(&model).output().unwrap();
    assert!(
        text.status.success(),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(
        text.contains("VaR 90% (lower tail)") && text.contains("CVaR"),
        "{text}"
    );
    assert!(text.contains("VaR 95% (upper tail)"), "{text}");

    let json = bin().args(["--json", "run"]).arg(&model).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    let outputs = v["outputs"].as_array().unwrap();
    let z = outputs.iter().find(|o| o["name"] == "z").unwrap();
    let (var, cvar) = (
        z["risk"]["var"].as_f64().unwrap(),
        z["risk"]["cvar"].as_f64().unwrap(),
    );
    assert!(cvar < var && var < 100.0, "{}", z["risk"]);
    let cost = outputs.iter().find(|o| o["name"] == "cost").unwrap();
    assert!(cost["risk"]["cvar"].as_f64().unwrap() > cost["risk"]["var"].as_f64().unwrap());

    // Models that do not ask for risk keep the result shape they had.
    let plain = bin()
        .args(["--json", "run", "--trials", "500"])
        .arg(root().join("templates/futura-apartments.8ball.yaml"))
        .output()
        .unwrap();
    assert!(
        !String::from_utf8(plain.stdout)
            .unwrap()
            .contains("\"risk\"")
    );

    let bad = tmp("risk-bad.8ball.yaml", &RISK_MODEL.replace("0.9", "1.5"));
    let out = bin()
        .args(["--json", "validate"])
        .arg(&bad)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8(out.stdout).unwrap().contains("E004"));
}

const DRAWDOWN_MODEL: &str = "schema: 8ball/v0\nname: Cash\nsettings: { trials: 2000, seed: 3 }\ntimeline: { periods: 12 }\nassumptions:\n  flow: { dist: { type: normal, mean: 1, sd: 5 }, per_period: true }\nformulas:\n  cash: PREV(cash, 100) + flow\n  total: SUM(flow)\noutputs:\n  cash: { risk: {} }\n  total: { risk: {} }\n";

#[test]
fn run_reports_max_drawdown_for_per_period_outputs() {
    let model = tmp("drawdown.8ball.yaml", DRAWDOWN_MODEL);
    let text = bin().arg("run").arg(&model).output().unwrap();
    assert!(
        text.status.success(),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    let text = String::from_utf8(text.stdout).unwrap();
    assert_eq!(text.matches("max drawdown").count(), 1, "{text}");
    assert!(text.contains("P95") && text.contains("P99"));

    let json = bin().args(["--json", "run"]).arg(&model).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    let out = |n: &str| {
        v["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["name"] == n)
            .unwrap()
            .clone()
    };
    let dd = &out("cash")["risk"]["max_drawdown"];
    let g = |k: &str| dd[k].as_f64().unwrap();
    assert!(
        g("mean") > 0.0 && g("p50") <= g("p95") && g("p95") <= g("p99"),
        "{dd}"
    );
    assert!(out("total")["risk"].get("max_drawdown").is_none());
}

const CVAR_MODEL: &str = "schema: 8ball/v0\nname: Mix\nsettings: { trials: 3000, seed: 5, sampling: latin_hypercube }\nassumptions:\n  a: { dist: { type: normal, mean: 10, sd: 10 } }\n  b: { dist: { type: normal, mean: 10, sd: 20 } }\nformulas:\n  ret: w * a + (1 - w) * b\noutputs:\n  ret: { risk: {} }\ndecisions:\n  w: { type: continuous, min: 0, max: 1 }\noptimize:\n  objectives: [{ maximize: { output: ret, stat: cvar } }]\n  trials_per_candidate: 3000\n  max_candidates: 60\n";

#[test]
fn optimize_islands_flag() {
    let model = tmp("cvar-islands.8ball.yaml", CVAR_MODEL);
    let json = bin()
        .args(["--json", "optimize", "--islands", "3"])
        .arg(&model)
        .output()
        .unwrap();
    assert!(
        json.status.success(),
        "{}",
        String::from_utf8_lossy(&json.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert!(v["evaluations"].as_u64().unwrap() <= 60);
    let w = v["candidates"][v["best"].as_u64().unwrap() as usize]["decisions"]["w"]
        .as_f64()
        .unwrap();
    assert!((w - 0.8).abs() < 0.06, "w {w}");
    let bad = bin()
        .args(["optimize", "--islands", "0"])
        .arg(&model)
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("islands must be >= 1"));
}

#[test]
fn optimize_and_decision_table_accept_cvar() {
    let model = tmp("cvar.8ball.yaml", CVAR_MODEL);
    let text = bin().arg("optimize").arg(&model).output().unwrap();
    assert!(
        text.status.success(),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    assert!(
        String::from_utf8(text.stdout)
            .unwrap()
            .contains("max cvar(ret)")
    );

    let json = bin()
        .args(["--json", "optimize"])
        .arg(&model)
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    let best = &v["candidates"][v["best"].as_u64().unwrap() as usize];
    // Equal means, sd 10 and 20: the least risky mix is 80% in the calmer asset.
    let w = best["decisions"]["w"].as_f64().unwrap();
    assert!((w - 0.8).abs() < 0.06, "w {w}");

    let table = bin()
        .args([
            "--json",
            "decision-table",
            "--vars",
            "w",
            "--output",
            "ret",
            "--stat",
            "cvar",
            "--points",
            "6",
        ])
        .arg(&model)
        .output()
        .unwrap();
    assert!(
        table.status.success(),
        "{}",
        String::from_utf8_lossy(&table.stderr)
    );
    let t: serde_json::Value = serde_json::from_slice(&table.stdout).unwrap();
    assert_eq!(t["best"]["w"], 0.8, "{}", t["best"]);

    // Without `risk` on the output there is no confidence level to use: say so.
    let bad = tmp(
        "cvar-bad.8ball.yaml",
        &CVAR_MODEL.replace("ret: { risk: {} }", "ret: {}"),
    );
    let out = bin()
        .args(["--json", "validate"])
        .arg(&bad)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8(out.stdout)
            .unwrap()
            .contains("cvar needs `risk`")
    );
    let bad = tmp(
        "cvar-bad-table.8ball.yaml",
        &CVAR_MODEL
            .replace("ret: { risk: {} }", "ret: {}")
            .replace("stat: cvar", "stat: mean"),
    );
    let out = bin()
        .args([
            "decision-table",
            "--vars",
            "w",
            "--output",
            "ret",
            "--stat",
            "cvar",
        ])
        .arg(&bad)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("cvar needs `risk`"));
}

#[test]
fn correlated_processes_run_and_mixed_pairs_explain_themselves() {
    let base = "schema: 8ball/v0\nname: Pair\nsettings: { trials: 4000, seed: 2 }\ntimeline: { periods: 6 }\nassumptions:\n  a: { process: { type: gbm, start: 100, drift: 0.01, volatility: 0.05 } }\n  b: { process: { type: gbm, start: 100, drift: 0.01, volatility: 0.05 } }\n  once: { dist: { type: normal, mean: 0, sd: 1 } }\nformulas:\n  total: a + b + once\noutputs:\n  total: {}\n";
    let ok = tmp(
        "pair.8ball.yaml",
        &format!("{base}correlations: {{ pairs: [[a, b, 0.7]] }}\n"),
    );
    let out = bin().args(["--json", "run"]).arg(&ok).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bad = tmp(
        "pair-bad.8ball.yaml",
        &format!("{base}correlations: {{ pairs: [[a, once, 0.7]] }}\n"),
    );
    let out = bin().args(["run"]).arg(&bad).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("'a' is per-period and 'once' is drawn once per trial"),
        "{err}"
    );
}

#[test]
fn forecast_garch_prints_volatility_and_writes_it_to_csv() {
    let data = root().join("templates/data/garch-returns.csv");
    let csv = std::env::temp_dir().join(format!("8ball-garch-{}.csv", std::process::id()));
    let out = bin()
        .args(["forecast", "--methods", "garch", "--horizon", "5", "--out"])
        .arg(&csv)
        .arg(&data)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains("GARCH(1,1)") && text.contains("volatility"),
        "{text}"
    );
    assert!(text.contains("long-run volatility"), "{text}");
    let written = std::fs::read_to_string(&csv).unwrap();
    let mut lines = written.lines();
    assert!(
        lines
            .next()
            .unwrap()
            .ends_with(",forecast,lower,upper,volatility")
    );
    let first: Vec<f64> = lines
        .next()
        .unwrap()
        .split(',')
        .skip(1)
        .map(|v| v.parse().unwrap())
        .collect();
    assert!(
        first[3] > 0.5 && first[3] < 3.0,
        "volatility in percent: {first:?}"
    );
}

#[test]
fn test_runs_hypothesis_tests_on_data_columns() {
    let p = tmp(
        "trial.csv",
        "arm,score,before,after\nA,5.1,10,11.2\nA,4.9,12,12.5\nA,5.6,9,10.1\nA,,11,12.0\nA,5.8,13,13.9\n\
         B,6.2,10,10.8\nB,6.8,14,15.1\nB,7.1,8,9.6\nB,6.5,12,12.2\nB,7.4,11,12.9\n",
    );
    let json = |args: &[&str]| -> serde_json::Value {
        let out = bin()
            .args(["--json", "test"])
            .arg(&p)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let t = json(&["--kind", "t", "--value", "score", "--group", "arm"]);
    assert_eq!(t["test"], "Welch two-sample t-test");
    assert_eq!(t["missing"], 1);
    assert_eq!(
        (t["samples"][0]["n"].as_u64(), t["samples"][1]["n"].as_u64()),
        (Some(4), Some(5))
    );
    assert!(t["p_value"].as_f64().unwrap() < 0.05);
    assert_eq!(t["effect_size_name"], "cohens_d");
    assert_eq!(t["checks"].as_array().unwrap().len(), 3, "{t}");
    let w = json(&[
        "--kind", "wilcoxon", "--value", "before", "--value2", "after",
    ]);
    assert_eq!(w["samples"][0]["n"], 10);
    assert_eq!(w["method"], "permutation", "tied differences, n ≤ 13");

    let human = bin()
        .args([
            "test", "--kind", "paired_t", "--value", "before", "--value2", "after",
        ])
        .arg(&p)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&human.stdout);
    assert!(
        text.starts_with("paired t-test\n  t = ") && text.contains("df = 9"),
        "{text}"
    );

    let small = bin()
        .args(["test", "--kind", "one_sample_t", "--value", "arm"])
        .arg(&p)
        .output()
        .unwrap();
    assert_eq!(small.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&small.stderr).contains("needs at least 2"),
        "{}",
        String::from_utf8_lossy(&small.stderr)
    );
}

#[test]
fn models_status_lists_registry_and_rejects_unknown_models() {
    let cache = std::env::temp_dir().join(format!("8ball-models-test-{}", std::process::id()));
    let out = bin()
        .env("EIGHTBALL_MODEL_DIR", &cache)
        .args(["--json", "models", "status"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let names: Vec<&str> = v["models"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            assert_eq!(m["license"], "Apache-2.0");
            assert_eq!(m["installed"], false);
            assert_eq!(m["sha256"].as_str().unwrap().len(), 64);
            assert!(m["bytes"].as_u64().unwrap() > 1_000_000);
            m["name"].as_str().unwrap()
        })
        .collect();
    assert_eq!(
        names,
        ["chronos-bolt-tiny", "chronos-bolt-small", "chronos-2-small"]
    );
    let out = bin()
        .env("EIGHTBALL_MODEL_DIR", &cache)
        .args(["models", "install", "timesfm"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("chronos-bolt-small"));
    let out = bin()
        .args(["forecast", "x.csv", "--chronos-model", "nope"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn forecast_chronos2_needs_future_regressor_rows_for_the_horizon() {
    let mut csv = String::from("month,demand,price\n");
    for t in 0..30 {
        let price = 10 + 2 * (t / 6 % 3);
        let demand = if t < 26 {
            (200 - 6 * price).to_string()
        } else {
            String::new()
        };
        csv.push_str(&format!("{t},{demand},{price}\n"));
    }
    let p = tmp("chronos2-covariates.csv", &csv);
    let out = bin()
        .env(
            "EIGHTBALL_MODEL_DIR",
            std::env::temp_dir().join("8ball-no-models"),
        )
        .args([
            "forecast",
            "--time",
            "month",
            "--value",
            "demand",
            "--methods",
            "chronos_bolt",
            "--chronos-model",
            "chronos-2-small",
            "--regressor",
            "price",
            "--horizon",
            "6",
        ])
        .arg(&p)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("regressor 'price': Chronos-2 Small needs its known future values for all 6 forecast periods") && err.contains("(found 4)"),
        "{err}"
    );
}

/// Demand driven by a price series with AR(1) errors, as a CSV.
fn price_driven_demand_csv() -> String {
    let (mut csv, mut u) = (String::from("month,demand,price\n"), 0.0);
    for t in 0..60 {
        let price = 10.0 + 3.0 * (t as f64 * 0.7).sin() + (t % 5) as f64 * 0.4;
        u = 0.8 * u + 2.0 * (t as f64 * 12.9898).sin();
        csv.push_str(&format!(
            "{}-{:02}-01,{},{price}\n",
            2020 + t / 12,
            t % 12 + 1,
            200.0 - 6.0 * price + u
        ));
    }
    csv
}

#[test]
fn forecast_regression_arima_prints_coefficients_and_the_error_model() {
    let p = tmp("regression-arima.csv", &price_driven_demand_csv());
    let run = |json: bool| {
        let mut cmd = bin();
        if json {
            cmd.arg("--json");
        }
        let out = cmd
            .args(["forecast", "--value", "demand", "--regressor", "price"])
            .args(["--methods", "regression_arima", "--arima", "1,0,0"])
            .args(["--arima-constant", "--horizon", "6"])
            .arg(&p)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let text = run(false);
    assert!(
        text.contains("best: Regression with ARIMA(1,0,0) errors"),
        "{text}"
    );
    assert!(
        text.contains("errors:") && text.contains("log-likelihood"),
        "{text}"
    );
    let row = text
        .lines()
        .find(|l| l.trim_start().starts_with("price "))
        .expect("price row");
    assert!(row.contains("-6."), "{row}");
    assert!(text.contains("price forecast with "), "{text}");
    let v: serde_json::Value = serde_json::from_str(&run(true)).unwrap();
    let r = &v["forecast"]["regression_arima"];
    assert_eq!(r["arima"]["order"]["p"], 1);
    let terms: Vec<&str> = r["coefficients"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["term"].as_str().unwrap())
        .collect();
    assert_eq!(terms, ["price"]);
    assert!(r["coefficients"][0]["std_error"].as_f64().unwrap() > 0.0);
    assert!(v["forecast"]["regression"].is_null());
}

#[test]
fn forecast_regression_arima_without_regressors_is_an_error() {
    let p = tmp("regression-arima-none.csv", &price_driven_demand_csv());
    let out = bin()
        .args([
            "forecast",
            "--value",
            "demand",
            "--methods",
            "regression_arima",
        ])
        .arg(&p)
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn forecast_events_from_a_holiday_file_equal_the_explicit_event() {
    let mut body = String::from("month,sales\n");
    for i in 0..48 {
        let promo = if i % 12 == 11 { 40.0 } else { 0.0 };
        body.push_str(&format!(
            "{}-{:02}-01,{}\n",
            2020 + i / 12,
            i % 12 + 1,
            100.0 + i as f64 + promo
        ));
    }
    let data = tmp("events-from-sales.csv", &body);
    let holidays = tmp(
        "xmas.csv",
        "date,holiday\n2020-12-25,1\n2021-12-25,1\n2022-12-25,1\n2023-12-25,1\n2023-12-26,1\n2024-12-25,1\n2030-12-25,1\n",
    );
    let run = |args: &[&str]| {
        let out = bin()
            .args(["--json", "forecast"])
            .arg(&data)
            .args(["--horizon", "12"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let from = run(&["--events-from", holidays.to_str().unwrap()]);
    let explicit = run(&[
        "--event",
        "xmas=2020-12,dates=2021-12;2022-12;2023-12;2024-12",
    ]);
    assert_eq!(from, explicit);
    let f: serde_json::Value = serde_json::from_str(&from).unwrap();
    assert_eq!(f["forecast"]["events"][0]["name"], "xmas");
    assert_eq!(f["forecast"]["events"][0]["historical_occurrences"], 4);
}

#[test]
fn test_posthoc_one_sided_and_regress_on_data_columns() {
    let mut csv = String::from("plant,yield,dose,fail\n");
    let rows = [
        ("a", 10.1, 1.0, "no"),
        ("a", 9.6, 2.0, "no"),
        ("a", 10.8, 3.0, "yes"),
        ("a", 9.9, 4.0, "no"),
        ("a", 10.4, 5.0, "no"),
        ("b", 12.9, 1.0, "yes"),
        ("b", 13.4, 2.0, "no"),
        ("b", 12.2, 3.0, "yes"),
        ("b", 13.1, 4.0, "yes"),
        ("b", 12.7, 5.0, "no"),
        ("c", 10.9, 1.0, "no"),
        ("c", 11.3, 2.0, "yes"),
        ("c", 10.2, 3.0, "no"),
        ("c", 11.0, 4.0, "yes"),
        ("c", 10.6, 5.0, "yes"),
    ];
    for (p, y, d, f) in rows {
        csv.push_str(&format!("{p},{y},{d},{f}\n"));
    }
    let p = tmp("plants.csv", &csv);
    let run = |args: &[&str]| {
        let out = bin().args(args).arg(&p).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    let t: serde_json::Value = serde_json::from_str(&run(&[
        "--json", "test", "--kind", "tukey", "--value", "yield", "--group", "plant",
    ]))
    .unwrap();
    assert_eq!(t["pairwise"].as_array().unwrap().len(), 3);
    assert_eq!(
        (
            t["pairwise"][0]["a"].as_str(),
            t["pairwise"][0]["b"].as_str()
        ),
        (Some("a"), Some("b"))
    );
    assert!(t["pairwise"][0]["significant"].as_bool().unwrap());
    let text = run(&[
        "test",
        "--kind",
        "dunn",
        "--p-adjust",
        "bonferroni",
        "--value",
        "yield",
        "--group",
        "plant",
    ]);
    assert!(
        text.contains("Dunn's test (Bonferroni)") && text.contains("a vs b: difference = "),
        "{text}"
    );
    let one: serde_json::Value = serde_json::from_str(&run(&[
        "--json",
        "test",
        "--kind",
        "spearman",
        "--value",
        "dose",
        "--value2",
        "yield",
        "--alternative",
        "greater",
    ]))
    .unwrap();
    assert_eq!(one["alternative"], "greater");

    let lin = run(&[
        "regress",
        "--y",
        "yield",
        "--x",
        "dose,plant",
        "--reference",
        "plant=c",
    ]);
    assert!(
        lin.starts_with("Linear regression of yield (n = 15)"),
        "{lin}"
    );
    assert!(
        lin.contains("plant[T.a]") && lin.contains("reference level of plant: c"),
        "{lin}"
    );
    let logit: serde_json::Value = serde_json::from_str(&run(&[
        "--json",
        "regress",
        "--y",
        "fail",
        "--x",
        "dose",
        "--logistic",
    ]))
    .unwrap();
    assert_eq!(
        (logit["model"].as_str(), logit["event"].as_str()),
        (Some("logistic"), Some("yes"))
    );
    assert!(logit["coefficients"][1]["odds_ratio"].as_f64().unwrap() > 0.0);
    let bad = bin()
        .args(["regress", "--y", "plant", "--x", "dose", "--logistic"])
        .arg(&p)
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("binary outcome"));
}

#[test]
fn tree_prints_the_policy_and_json() {
    let model = root().join("templates/product-launch-decision-tree.8ball.yaml");
    let out = bin().arg("tree").arg(&model).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("value 352.5000"), "{text}");
    assert!(text.contains("plan: test market first"), "{text}");
    assert!(
        text.contains("at 0.382031: plan: test market first → launch now"),
        "{text}"
    );
    let out = bin().args(["--json", "tree"]).arg(&model).output().unwrap();
    let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(r["criterion"], "expected_value");
    assert!((r["evpi"]["nodes"][0]["evpi"].as_f64().unwrap() - 254.25).abs() < 1e-9);
    let sim = root().join("templates/product-launch-decision-tree-simulated.8ball.yaml");
    let out = bin()
        .args(["--json", "tree", "--trials", "1000", "--seed", "3"])
        .arg(&sim)
        .output()
        .unwrap();
    let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(r["simulation"]["trials"], 1000);
    assert_eq!(r["simulation"]["seed"], 3);
    assert!(r["std_error"].as_f64().unwrap() > 0.0);
}

#[test]
fn estimate_elasticity_and_lift_from_sales_history() {
    let data = |f: &str| root().join("templates/data").join(f);
    let out = bin()
        .args(["estimate", "elasticity"])
        .arg(data("beauty-mascara-weekly-sales.csv"))
        .args([
            "--units",
            "units",
            "--price",
            "price",
            "--promotion",
            "promotion",
        ])
        .args(["--seasonality", "month", "--holidays"])
        .arg(data("us-retail-holidays.csv"))
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        text.starts_with("Price elasticity = -2.84") && text.contains("holiday"),
        "{text}"
    );
    let out = bin()
        .args(["--json", "estimate", "lift"])
        .arg(data("beauty-serum-weekly-sales.csv"))
        .args([
            "--units",
            "units",
            "--promotion",
            "promotion",
            "--seasonality",
            "month",
        ])
        .args(["--dip-periods", "2"])
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["promotions"].as_array().unwrap().len(), 11);
    assert_eq!(v["dip_periods"], 2);
    assert!(v["average_dip"]["ci_high"].as_f64().unwrap() < 0.0, "{v}");
    let bad = bin()
        .args(["estimate", "elasticity"])
        .arg(data("beauty-serum-weekly-sales.csv"))
        .args(["--units", "promotion", "--price", "price"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("units must be > 0"));
}

#[test]
fn compare_flags_differences_beyond_monte_carlo_error() {
    let dir = std::env::temp_dir().join(format!("8ball-compare-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let model = |mean: f64| {
        format!(
            "schema: 8ball/v0\nname: c\nassumptions:\n  x: {{ dist: {{ type: normal, mean: {mean}, sd: 10 }} }}\noutputs:\n  x: {{ certainty: {{ min: 100 }} }}\n"
        )
    };
    let f = dir.join("m.8ball.yaml");
    // Each run's mean has SE 10/√10 000 = 0.1; the difference's SE ≈ 0.14.
    let save_run = |mean: f64, seed: &str, name: &str| {
        std::fs::write(&f, model(mean)).unwrap();
        let out = bin()
            .args([
                "--json", "run", "--trials", "10000", "--seed", seed, "--record",
            ])
            .arg(&f)
            .output()
            .unwrap();
        assert!(out.status.success());
        std::fs::write(dir.join(name), out.stdout).unwrap();
    };
    save_run(100.0, "1", "base.json");
    save_run(100.0, "2", "same.json"); // same model, other seed: within error
    save_run(101.0, "3", "shifted.json"); // mean +1 ≈ 7 standard errors: beyond
    let out = bin()
        .current_dir(&dir)
        .args([
            "--json",
            "compare",
            "base.json",
            "same.json",
            "shifted.json",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let c: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let stat = |s: &str| {
        c["outputs"][0]["stats"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["stat"] == s)
            .unwrap()
            .clone()
    };
    assert_eq!(c["runs"][0]["label"], "base.json");
    assert_eq!(
        stat("mean")["beyond_error"],
        serde_json::json!([null, false, true])
    );
    assert_eq!(
        stat("certainty")["beyond_error"],
        serde_json::json!([null, false, true])
    );
    assert_eq!(
        stat("p95")["beyond_error"],
        serde_json::json!([null, null, null])
    );
    let d = stat("mean")["deltas"][2].as_f64().unwrap();
    assert!((d - 1.0).abs() < 0.5, "{d}");

    // The same runs from the model's history (newest first in the log).
    let log = bin()
        .args(["--json", "history", "log"])
        .arg(&f)
        .output()
        .unwrap();
    let log: serde_json::Value = serde_json::from_slice(&log.stdout).unwrap();
    let ids: Vec<&str> = log
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["run"].is_object())
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.len(), 3);
    let text = bin()
        .args(["compare", "--model"])
        .arg(&f)
        .args([ids[2], ids[0]])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(text.contains("baseline") && text.contains(" *"), "{text}");
    assert!(text.contains("not tested"), "{text}");
    let missing = bin().args(["compare", "nope", ids[0]]).output().unwrap();
    assert_eq!(missing.status.code(), Some(2));
}

#[test]
fn report_writes_html_pdf_and_workbook_from_one_run() {
    let dir = std::env::temp_dir().join(format!("8ball-report-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (html, pdf, xlsx) = (dir.join("r.html"), dir.join("r.pdf"), dir.join("r.xlsx"));
    let out = bin()
        .arg("report")
        .arg(root().join("templates/futura-apartments.8ball.yaml"))
        .args(["--seed", "1", "--trials", "2000", "-o"])
        .arg(&html)
        .arg("--pdf")
        .arg(&pdf)
        .arg("--xlsx")
        .arg(&xlsx)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(std::fs::read_to_string(&html).unwrap().contains("<svg"));
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF-"));
    assert!(std::fs::read(&xlsx).unwrap().starts_with(b"PK"));
    let none = bin()
        .arg("report")
        .arg(root().join("templates/futura-apartments.8ball.yaml"))
        .output()
        .unwrap();
    assert_eq!(none.status.code(), Some(2));
}

#[test]
fn scenario_runs_replays_and_compares_with_common_random_numbers() {
    let model = root().join("templates/saas-dcf-scenarios.8ball.yaml");
    let dir = std::env::temp_dir().join(format!("8ball-scenarios-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let json = |args: &[&str]| -> serde_json::Value {
        let out = bin().arg("--json").args(args).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let m = model.to_str().unwrap();
    // `run --scenario` equals the model edited by hand.
    let hand = tmp(
        "rate.8ball.yaml",
        &std::fs::read_to_string(&model).unwrap().replacen(
            "discount_rate: 0.10",
            "discount_rate: 0.12",
            1,
        ),
    );
    let run = json(&[
        "run",
        m,
        "--scenario",
        "higher_discount_rate",
        "--seed",
        "3",
        "--trials",
        "2000",
    ]);
    let by_hand = json(&[
        "run",
        hand.to_str().unwrap(),
        "--seed",
        "3",
        "--trials",
        "2000",
    ]);
    assert_eq!(
        run["receipt"]["outputs_sha256"],
        by_hand["receipt"]["outputs_sha256"]
    );
    assert_eq!(run["receipt"]["scenario"], "higher_discount_rate");
    // The receipt replays against the model file (the scenario is applied again).
    let out_dir = dir.join("run");
    json(&[
        "run",
        m,
        "--scenario",
        "bear",
        "--seed",
        "3",
        "--trials",
        "500",
        "--out",
        out_dir.to_str().unwrap(),
    ]);
    let replay = json(&[
        "replay",
        out_dir.join("receipt.json").to_str().unwrap(),
        "--model",
        m,
    ]);
    assert_eq!(
        (
            replay["identical"].as_bool(),
            replay["model_matches"].as_bool()
        ),
        (Some(true), Some(true))
    );
    // An unknown scenario is E026.
    let out = bin()
        .args(["--json", "run", m, "--scenario", "nope"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["diagnostics"][0]["code"], "E026");

    // `scenarios`: every run shares the seed; the comparison has the base first.
    let (pdf, xlsx) = (dir.join("s.pdf"), dir.join("s.xlsx"));
    let sc = json(&[
        "scenarios",
        m,
        "--seed",
        "3",
        "--trials",
        "2000",
        "--pdf",
        pdf.to_str().unwrap(),
        "--xlsx",
        xlsx.to_str().unwrap(),
    ]);
    assert_eq!(sc["seed"], 3);
    let labels: Vec<&str> = sc["comparison"]["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["base", "bear", "bull", "higher_discount_rate"]);
    assert_eq!(
        sc["scenarios"][3]["overrides"][0],
        "input discount_rate: 0.1 → 0.12"
    );
    let ev = sc["comparison"]["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["output"] == "enterprise_value")
        .unwrap();
    let mean = &ev["stats"][0];
    assert_eq!(mean["stat"], "mean");
    assert_eq!(
        mean["beyond_error"],
        serde_json::json!([null, true, true, true])
    );
    // The scenario's mean equals its separate run.
    let alone = json(&[
        "run",
        m,
        "--scenario",
        "higher_discount_rate",
        "--seed",
        "3",
        "--trials",
        "2000",
    ]);
    let alone_mean = alone["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "enterprise_value")
        .unwrap()["summary"]["mean"]
        .clone();
    assert_eq!(mean["values"][3], alone_mean);
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF-"));
    assert!(std::fs::read(&xlsx).unwrap().starts_with(b"PK"));

    // Text output names the overrides and flags differences.
    let out = bin()
        .args(["scenarios", m, "--seed", "3", "--trials", "2000"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("assumption new_business_growth (normal): mean 0.3 → 0.2"),
        "{text}"
    );
    assert!(text.contains(" *"), "{text}");
    // A model without scenarios is refused.
    let out = bin()
        .args(["scenarios"])
        .arg(root().join("templates/saas-dcf.8ball.yaml"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no `scenarios` section"));
}

#[test]
fn diff_prints_model_changes_in_sentences() {
    let fx = root().join("crates/eightball-store/tests/fixtures");
    let (old, new) = (
        fx.join("diff-old.8ball.yaml"),
        fx.join("diff-new.8ball.yaml"),
    );
    let out = bin().arg("diff").arg(&old).arg(&new).output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains(": 5 added, 3 removed, 13 changed"), "{text}");
    for line in [
        "~ Assumption units (normal): sd 100 → 150",
        "− Removed input fee (was 20)",
        "+ New scenario boom (1 override)",
        "~ Setting trials: 1000 → 5000",
    ] {
        assert!(text.lines().any(|l| l == line), "{line} in {text}");
    }
    let out = bin()
        .args(["--json", "diff"])
        .arg(&old)
        .arg(&new)
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        v["counts"],
        serde_json::json!({ "added": 5, "removed": 3, "changed": 13 })
    );
    let c = v["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["path"] == "data.sales")
        .unwrap();
    assert_eq!(
        (&c["section"], &c["name"], &c["kind"]),
        (
            &serde_json::json!("data"),
            &serde_json::json!("sales"),
            &serde_json::json!("changed")
        )
    );
    assert!(c["detail"].as_str().unwrap().contains("prepare.2: (added)"));
    // The same file: no changes; a missing file: exit 2.
    let out = bin().arg("diff").arg(&old).arg(&old).output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "no model changes"
    );
    let out = bin()
        .arg("diff")
        .arg(&old)
        .arg(fx.join("nope.yaml"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}
