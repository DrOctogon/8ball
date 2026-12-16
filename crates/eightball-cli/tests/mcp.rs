//! M5 exit criterion: an agent builds, runs, and reports a model end-to-end via MCP only.
//! Drives `8ball mcp` over stdio exactly as an MCP client would.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

struct Client {
    child: std::process::Child,
    out: BufReader<std::process::ChildStdout>,
    next: u64,
}

impl Client {
    fn start() -> Client {
        Client::start_with(Command::new(env!("CARGO_BIN_EXE_8ball")))
    }

    fn start_with(mut command: Command) -> Client {
        let mut child = command
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        Client {
            child,
            out,
            next: 1,
        }
    }

    fn send(&mut self, msg: &Value) {
        let stdin = self.child.stdin.as_mut().unwrap();
        writeln!(stdin, "{msg}").unwrap();
        stdin.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let mut line = String::new();
        self.out.read_line(&mut line).unwrap();
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["id"], id);
        v
    }

    /// Call a tool; returns its structured result (panics on tool errors).
    fn tool(&mut self, name: &str, args: Value) -> Value {
        let r = self.request("tools/call", json!({ "name": name, "arguments": args }));
        let res = &r["result"];
        assert_eq!(
            res["isError"], false,
            "{name}: {}",
            res["content"][0]["text"]
        );
        // The text content mirrors the structured content.
        let text: Value =
            serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(text, res["structuredContent"]);
        res["structuredContent"].clone()
    }

    fn tool_error(&mut self, name: &str, args: Value) -> String {
        let r = self.request("tools/call", json!({ "name": name, "arguments": args }));
        assert_eq!(r["result"]["isError"], true);
        r["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

#[test]
fn panel_forecasts_through_mcp_keep_labels_errors_and_summary() {
    let dir = std::env::temp_dir().join(format!("8ball-mcp-panel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("stores.csv");
    let mut csv = String::from("store,month,sales\nbroken,2024-01-01,1\n");
    for t in (0..24).rev() {
        for (id, base) in [("north", 100), ("south", 1000)] {
            csv.push_str(&format!(
                "{id},{}-{:02}-01,{}\n",
                2023 + t / 12,
                1 + t % 12,
                base + t
            ));
        }
    }
    std::fs::write(&file, csv).unwrap();
    let mut c = Client::start();
    let tools = c.request("tools/list", json!({}));
    let tool = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "forecast_data")
        .unwrap();
    assert_eq!(tool["inputSchema"]["properties"]["id"]["type"], "string");
    let args = json!({ "file": file, "id": "store", "horizon": 3, "holdout": 4,
        "measure": "wape", "methods": ["single_exponential_smoothing"] });
    let p = c.tool("forecast_data", args.clone());
    assert_eq!(p["summary"]["series"], 3);
    assert_eq!(p["summary"]["failed"], 1);
    assert!(p["summary"]["wape"].is_number());
    assert_eq!(p["series"][0]["id"], "broken");
    assert!(p["series"][0]["error"].is_string());
    let north = &p["series"][1];
    assert_eq!(north["id"], "north");
    assert_eq!(north["observations"], 24);
    assert_eq!(north["forecast"][0]["period"], "2025-01-01");
    assert_eq!(north["forecast"].as_array().unwrap().len(), 3);
    assert!(north["best"]["validation"]["wape"].is_number());
    assert!(north.get("history").is_none() && north.get("paths").is_none());
    let mut rolling = args.clone();
    rolling.as_object_mut().unwrap().remove("holdout");
    rolling["backtest_length"] = json!(5);
    rolling["stride"] = json!(2);
    let r = c.tool("forecast_data", rolling);
    let bt = &r["series"][1]["backtest"];
    assert_eq!(bt["folds"][0]["origin"], 19);
    assert_eq!(bt["folds"].as_array().unwrap().len(), 3);
    assert_eq!(bt["methods"][0]["aggregate"]["n"], 7);
    assert!(bt["folds"][0].get("methods").is_none());
    let mut bad = args;
    bad["regressors"] = json!([{ "column": "sales" }]);
    assert!(c.tool_error("forecast_data", bad).contains("regressors"));
    assert!(
        c.tool_error(
            "forecast_data",
            json!({ "values": [1, 2, 3, 4], "id": "store" })
        )
        .contains("file")
    );
    assert!(
        c.tool_error("forecast_data", json!({ "file": file, "id": "" }))
            .contains("non-empty")
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reconciliation_via_mcp_preserves_joint_scenarios() {
    let mut c = Client::start();
    let request = json!({
        "hierarchy": [{"parent":"total","child":"a"},{"parent":"total","child":"b"}],
        "series": [
            {"id":"a","labels":["next"],"forecast":[5],"paths":[[0],[10]]},
            {"id":"b","labels":["next"],"forecast":[5],"paths":[[10],[0]]}
        ], "interval": 0.8
    });
    let result = c.tool("reconcile_forecasts", request.clone());
    let total = result["series"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "total")
        .unwrap();
    assert_eq!(total["forecast"], json!([10.0]));
    assert_eq!(total["paths"], json!([[10.0], [10.0]]));
    assert_eq!(total["lower"], json!([10.0]));
    assert_eq!(total["upper"], json!([10.0]));
    let mut bad = request;
    bad["series"][1]["labels"] = json!(["another period"]);
    assert!(
        c.tool_error("reconcile_forecasts", bad)
            .contains("unaligned")
    );
}

#[test]
fn an_agent_builds_runs_and_reports_a_model_via_mcp() {
    let dir = std::env::temp_dir().join(format!("8ball-mcp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Client::start();

    // Handshake.
    let init = c.request("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "0" } }));
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "8ball");
    assert!(init["result"]["capabilities"]["tools"].is_object());
    c.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    let tools = c.request("tools/list", json!({}));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    for t in [
        "model_schema",
        "validate_model",
        "run_simulation",
        "sensitivity",
        "optimize",
        "efficient_frontier",
        "forecast_data",
        "fit_distribution",
        "statistical_test",
        "write_report",
    ] {
        assert!(names.contains(&t), "{t} missing from {names:?}");
    }

    // The agent learns the format, then drafts a model with a mistake and fixes it from the diagnostics.
    let schema = c.tool("model_schema", json!({}));
    assert_eq!(schema["title"], "Model");
    let draft = "schema: 8ball/v0\nname: Launch\nassumptions:\n  units: { dist: { type: triangular, min: 800, mode: 1200, max: 2000 } }\n  price: { dist: { type: normal, mean: 25, sd: 3 } }\ninputs:\n  fixed_cost: 15000\nformulas:\n  profit: units * price - fixed_costs\noutputs:\n  profit: { certainty: { min: 0 } }\n";
    let v = c.tool("validate_model", json!({ "model": draft }));
    assert_eq!(v["ok"], false);
    assert!(v["diagnostics"].to_string().contains("fixed_costs"), "{v}");
    let model = draft.replace("- fixed_costs", "- fixed_cost");
    assert_eq!(
        c.tool("validate_model", json!({ "model": model }))["ok"],
        true
    );

    // Data → distribution fit → simulation → sensitivity → report.
    let fit = c.tool("fit_distribution", json!({ "values": [22.1, 25.3, 24.8, 27.9, 23.5, 26.1, 24.0, 25.7, 28.2, 21.9, 24.4, 26.6] }));
    assert!(fit["fits"][0]["dist"]["type"].is_string());
    let run = c.tool(
        "run_simulation",
        json!({ "model": model, "trials": 5000, "seed": 1 }),
    );
    let profit = &run["outputs"][0];
    assert_eq!(profit["name"], "profit");
    let mean = profit["summary"]["mean"].as_f64().unwrap();
    assert!((mean - (1333.3 * 25.0 - 15000.0)).abs() < 600.0, "{mean}");
    assert!(profit["certainty"]["certainty"].as_f64().unwrap() > 0.9);
    let tornado = c.tool("sensitivity", json!({ "model": model }));
    assert_eq!(tornado["outputs"][0]["bars"][0]["assumption"], "units");
    let path = dir.join("launch.8ball.yaml");
    std::fs::write(&path, &model).unwrap();
    let report = dir.join("launch.html");
    let w = c.tool(
        "write_report",
        json!({ "path": path, "output": report, "seed": 1 }),
    );
    assert!(w["bytes"].as_u64().unwrap() > 1000);
    assert!(std::fs::read_to_string(&report).unwrap().contains("<svg"));
    let (pdf, xlsx) = (dir.join("launch.pdf"), dir.join("launch.xlsx"));
    let w = c.tool(
        "write_report",
        json!({ "path": path, "output": report, "pdf": pdf, "xlsx": xlsx, "seed": 1 }),
    );
    assert_eq!(w["files"].as_array().unwrap().len(), 3);
    assert_eq!(w["files"][1]["path"], json!(pdf));
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF-"));
    assert!(std::fs::read(&xlsx).unwrap().starts_with(b"PK"));
    assert!(
        c.tool_error("write_report", json!({ "path": path }))
            .contains("give `output`")
    );

    // Templates with data, forecasting and optimization through the same interface.
    let t = c.tool(
        "get_template",
        json!({ "id": "inventory-order", "write_to": dir }),
    );
    let opt = c.tool(
        "optimize",
        json!({ "path": t["path"], "apply_to": dir.join("applied.yaml") }),
    );
    assert_eq!(opt["best"]["feasible"], true);
    assert!(dir.join("applied.yaml").exists());
    let t = c.tool(
        "get_template",
        json!({ "id": "cvar-allocation", "write_to": dir }),
    );
    let f = c.tool(
        "efficient_frontier",
        json!({ "path": t["path"], "points": 3, "max_candidates": 30, "trials": 1000 }),
    );
    assert!(f["points"].as_array().unwrap().len() >= 2, "{f}");
    assert_eq!(f["objectives"][1]["maximize"]["stat"], "cvar");
    let t = c.tool(
        "get_template",
        json!({ "id": "airline-capacity", "write_to": dir }),
    );
    let run = c.tool(
        "run_simulation",
        json!({ "path": t["path"], "trials": 500, "seed": 2 }),
    );
    assert!(
        run["notes"][0]
            .as_str()
            .unwrap()
            .contains("forecast 'demand'")
    );
    let fc = c.tool(
        "forecast_data",
        json!({ "file": dir.join("data/airline-passengers.csv"), "horizon": 6, "holdout": 12 }),
    );
    assert_eq!(fc["best"]["method"], "Holt-Winters multiplicative");
    assert_eq!(fc["forecast"].as_array().unwrap().len(), 6);

    // Failures come back as readable tool errors, protocol errors as JSON-RPC errors.
    assert!(
        c.tool_error("run_simulation", json!({}))
            .contains("`model`")
    );
    assert!(
        c.tool_error("run_simulation", json!({ "model": draft }))
            .contains("fixed_costs")
    );
    let bad = c.request("tools/call", json!({ "name": "nope", "arguments": {} }));
    assert_eq!(bad["error"]["code"], -32602);
    assert_eq!(c.request("ping", json!({}))["result"], json!({}));
}

#[test]
fn discovery_and_value_of_information_tools() {
    let mut c = Client::start();
    c.request(
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {} }),
    );
    let model = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/inventory-order.8ball.yaml"
    ))
    .unwrap();
    let d = c.tool(
        "scenario_discovery",
        json!({ "model": model, "output": "profit", "below": 20000, "trials": 5000, "seed": 1 }),
    );
    let b = &d["trajectory"][d["suggested"].as_u64().unwrap() as usize];
    assert_eq!(b["limits"][0]["assumption"], "demand", "{d}");
    let v = c.tool(
        "value_of_information",
        json!({ "model": model, "output": "profit", "levels": 4, "trials": 4000, "seed": 1 }),
    );
    assert!(v["evpi"].as_f64().unwrap() > 0.0);
    assert_eq!(v["evppi"][0]["assumption"], "demand");
}

#[test]
fn run_simulation_returns_risk_when_the_output_declares_it() {
    let mut c = Client::start();
    c.request(
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {} }),
    );
    let tools = c.request("tools/list", json!({}));
    let run = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "run_simulation")
        .unwrap();
    assert!(run["description"].as_str().unwrap().contains("CVaR"));
    let model = "schema: 8ball/v0\nname: r\nassumptions:\n  z: { dist: { type: normal, mean: 0, sd: 1 } }\nformulas: { plain: z }\noutputs:\n  z: { risk: { confidence: 0.99 } }\n  plain: {}\n";
    let r = c.tool(
        "run_simulation",
        json!({ "model": model, "trials": 20000, "seed": 5 }),
    );
    let out = |n: &str| {
        r["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["name"] == n)
            .unwrap()
            .clone()
    };
    let risk = &out("z")["risk"];
    assert_eq!(risk["confidence"], 0.99);
    assert!(
        (risk["var"].as_f64().unwrap() + 2.326).abs() < 0.08,
        "{risk}"
    );
    assert!(risk["cvar"].as_f64().unwrap() < risk["var"].as_f64().unwrap());
    assert!(out("plain").get("risk").is_none());
}

#[test]
fn optimize_and_decision_table_accept_cvar_via_mcp() {
    let mut c = Client::start();
    c.request(
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {} }),
    );
    let tools = c.request("tools/list", json!({}));
    let table = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "decision_table")
        .unwrap();
    assert!(
        table["inputSchema"]["properties"]["stat"]["enum"]
            .as_array()
            .unwrap()
            .contains(&json!("cvar"))
    );
    let model = "schema: 8ball/v0\nname: Mix\nsettings: { trials: 3000, seed: 5, sampling: latin_hypercube }\nassumptions:\n  a: { dist: { type: normal, mean: 10, sd: 10 } }\n  b: { dist: { type: normal, mean: 10, sd: 20 } }\nformulas:\n  ret: w * a + (1 - w) * b\noutputs:\n  ret: { risk: {} }\ndecisions:\n  w: { type: continuous, min: 0, max: 1 }\noptimize:\n  objectives: [{ maximize: { output: ret, stat: cvar } }]\n  trials_per_candidate: 3000\n  max_candidates: 60\n";
    let r = c.tool("optimize", json!({ "model": model }));
    let w = r["best"]["decisions"]["w"].as_f64().unwrap();
    assert!((w - 0.8).abs() < 0.06, "w {w}");
    let r = c.tool("optimize", json!({ "model": model, "islands": 3 }));
    let w = r["best"]["decisions"]["w"].as_f64().unwrap();
    assert!((w - 0.8).abs() < 0.06, "islands w {w}");
    let e = c.tool_error("optimize", json!({ "model": model, "islands": 0 }));
    assert!(e.contains("islands must be >= 1"), "{e}");
    let t = c.tool(
        "decision_table",
        json!({ "model": model, "variables": ["w"], "output": "ret", "stat": "cvar", "points": 6 }),
    );
    assert_eq!(t["best"]["w"], 0.8);
    let e = c.tool_error(
        "decision_table",
        json!({ "model": model.replace("ret: { risk: {} }", "ret: {}").replace("stat: cvar", "stat: mean"),
                "variables": ["w"], "output": "ret", "stat": "cvar" }),
    );
    assert!(e.contains("cvar needs `risk`"), "{e}");
}

#[test]
fn forecast_data_with_garch_reports_volatility() {
    let mut c = Client::start();
    c.request(
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {} }),
    );
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/data/garch-returns.csv"
    );
    let r = c.tool(
        "forecast_data",
        json!({ "file": file, "methods": ["garch"], "horizon": 3 }),
    );
    assert_eq!(r["best"]["method"], "GARCH(1,1)");
    let rows = r["forecast"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert!(
        rows.iter()
            .all(|row| row["volatility"].as_f64().unwrap() > 0.0),
        "{rows:?}"
    );
}

#[test]
fn forecast_data_with_regression_arima_reports_coefficients() {
    let mut c = Client::start();
    c.request(
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {} }),
    );
    let (mut sales, mut price, mut u, mut state) = (vec![], vec![], 0.0, 7u64);
    // Pseudo-random price and noise (a periodic pattern would overfit the automatic order).
    let mut uniform = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) as f64 / (1u64 << 31) as f64
    };
    for _ in 0..72 {
        let p = 10.0 + 6.0 * uniform();
        u = 0.7 * u + 8.0 * (uniform() - 0.5);
        price.push(p);
        sales.push(300.0 - 8.0 * p + u);
    }
    let dir = std::env::temp_dir().join(format!("8ball-mcp-regarima-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("sales.csv");
    let rows: Vec<String> = sales
        .iter()
        .zip(&price)
        .enumerate()
        .map(|(t, (s, p))| format!("{}-{:02}-01,{s},{p}", 2019 + t / 12, t % 12 + 1))
        .collect();
    std::fs::write(&file, format!("month,sales,price\n{}\n", rows.join("\n"))).unwrap();
    let r = c.tool(
        "forecast_data",
        json!({ "file": file, "value": "sales", "methods": ["regression_arima"], "horizon": 3,
            "regressors": [{ "column": "price" }] }),
    );
    assert!(
        r["best"]["method"]
            .as_str()
            .unwrap()
            .starts_with("Regression with ARIMA")
    );
    let coefficients = r["regression_arima"]["coefficients"].as_array().unwrap();
    assert_eq!(coefficients[0]["term"], "price");
    assert!(coefficients[0]["std_error"].as_f64().unwrap() > 0.0);
    assert_eq!(r["forecast"].as_array().unwrap().len(), 3);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn statistical_test_reports_chi_square_and_clear_errors() {
    let dir = std::env::temp_dir().join(format!("8ball-mcp-stats-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("survey.csv");
    let mut csv = String::from("region,answer,score\n");
    for i in 0..60 {
        let region = ["north", "south", "east"][i % 3];
        let answer = if (i * 7) % 5 < 2 + i % 3 { "yes" } else { "no" };
        csv.push_str(&format!(
            "{region},{answer},{}\n",
            (i * 37 % 11) as f64 / 2.0
        ));
    }
    csv.push_str("west,,1.5\n");
    std::fs::write(&file, csv).unwrap();
    let mut c = Client::start();
    c.request(
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {} }),
    );
    let r = c.tool(
        "statistical_test",
        json!({ "file": file, "kind": "chi_square", "value": "region", "group": "answer" }),
    );
    assert_eq!(r["statistic_name"], "chi2");
    assert_eq!(r["df"], 2.0);
    assert_eq!(r["missing"], 1);
    assert_eq!(r["table"]["rows"], json!(["north", "south", "east"]));
    assert_eq!(r["effect_size_name"], "cramers_v");
    let k = c.tool(
        "statistical_test",
        json!({ "file": file, "kind": "kruskal", "value": "score", "group": "region" }),
    );
    assert_eq!(k["samples"].as_array().unwrap().len(), 4, "{k}");
    let e = c.tool_error(
        "statistical_test",
        json!({ "file": file, "kind": "anova", "value": "score", "group": "region" }),
    );
    assert!(e.contains("group 'west' has 1 value"), "{e}");
    let e = c.tool_error(
        "statistical_test",
        json!({ "file": file, "kind": "pearson", "value": "score" }),
    );
    assert!(e.contains("needs `value2`"), "{e}");
    let d = c.tool(
        "statistical_test",
        json!({ "file": file, "kind": "dunn", "value": "score", "group": "region", "p_adjust": "bonferroni" }),
    );
    assert_eq!(d["pairwise"].as_array().unwrap().len(), 6, "{d}");
    let e = c.tool_error(
        "statistical_test",
        json!({ "file": file, "kind": "kruskal", "value": "score", "group": "region", "alternative": "less" }),
    );
    assert!(e.contains("one-sided"), "{e}");
    let r = c.tool(
        "regression",
        json!({ "file": file, "y": "score", "x": ["region"], "reference": { "region": "south" } }),
    );
    assert_eq!(r["references"][0]["level"], "south", "{r}");
    assert_eq!(r["missing"], 0);
    let terms: Vec<&str> = r["coefficients"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["term"].as_str().unwrap())
        .collect();
    assert_eq!(
        terms,
        [
            "Intercept",
            "region[T.east]",
            "region[T.north]",
            "region[T.west]"
        ]
    );
    let l = c.tool(
        "regression",
        json!({ "file": file, "y": "answer", "x": ["score"], "logistic": true }),
    );
    assert_eq!(
        (l["event"].as_str(), l["missing"].as_u64()),
        (Some("yes"), Some(1)),
        "{l}"
    );
    let e = c.tool_error(
        "regression",
        json!({ "file": file, "y": "region", "x": ["score"], "logistic": true }),
    );
    assert!(e.contains("binary outcome"), "{e}");
}

#[test]
fn estimate_tools_report_elasticity_and_lift() {
    let data = |f: &str| {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../templates/data")
            .join(f)
    };
    let mut c = Client::start();
    let e = c.tool(
        "estimate_elasticity",
        json!({ "file": data("beauty-mascara-weekly-sales.csv"), "units": "units", "price": "price",
            "promotion": "promotion", "depth": "depth", "seasonality": "week" }),
    );
    assert_eq!(e["elasticity"]["term"], "log_price", "{e}");
    assert!(e["regression"]["coefficients"].as_array().unwrap().len() > 50);
    let l = c.tool(
        "estimate_lift",
        json!({ "file": data("beauty-serum-weekly-sales.csv"), "units": "units",
            "promotion": "promotion", "trend": false, "seasonality": "month" }),
    );
    assert_eq!(
        l["baseline"]["coefficients"][1]["term"], "month[T.02]",
        "{l}"
    );
    assert!(l.get("average_dip").is_none());
    let err = c.tool_error(
        "estimate_lift",
        json!({ "file": data("beauty-serum-weekly-sales.csv"), "units": "units",
            "promotion": "promotion", "trend": false }),
    );
    assert!(err.contains("at least one term"), "{err}");
    let err = c.tool_error(
        "estimate_lift",
        json!({ "file": data("beauty-serum-weekly-sales.csv"), "units": "units",
            "promotion": "promotion", "seasonality": "quarter" }),
    );
    assert!(err.contains("quarter"), "{err}");
}

#[test]
fn encrypted_model_and_data_open_through_mcp_with_env_passphrase() {
    let dir = std::env::temp_dir().join(format!("8ball-mcp-age-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("data")).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates");
    let model = std::fs::read_to_string(root.join("toledo-gas.8ball.yaml")).unwrap();
    let csv = std::fs::read(root.join("data/toledo-gas.csv")).unwrap();
    let pass = "mcp passphrase";
    let seal = |name: &str, plain: &[u8]| {
        std::fs::write(
            dir.join(name),
            eightball_crypt::encrypt(plain, pass).unwrap(),
        )
        .unwrap();
    };
    seal("data/toledo-gas.csv.age", &csv);
    seal(
        "gas.8ball.yaml.age",
        model
            .replace("data/toledo-gas.csv", "data/toledo-gas.csv.age")
            .as_bytes(),
    );
    let run = json!({ "path": dir.join("gas.8ball.yaml.age"), "trials": 200, "seed": 3 });

    let mut c = Client::start();
    let plain = c.tool(
        "run_simulation",
        json!({ "model": model, "base_dir": root, "trials": 200, "seed": 3 }),
    );
    let mut command = Command::new(env!("CARGO_BIN_EXE_8ball"));
    command.env("EIGHTBALL_PASSPHRASE", pass);
    let encrypted = Client::start_with(command).tool("run_simulation", run.clone());
    assert_eq!(
        encrypted["receipt"]["outputs_sha256"],
        plain["receipt"]["outputs_sha256"]
    );

    let mut command = Command::new(env!("CARGO_BIN_EXE_8ball"));
    command.env("EIGHTBALL_PASSPHRASE", "wrong");
    let e = Client::start_with(command).tool_error("run_simulation", run);
    assert!(e.contains("wrong passphrase"), "{e}");
}

#[test]
fn decision_tree_tool_rolls_back_the_template() {
    let mut c = Client::start();
    c.request(
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {} }),
    );
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/product-launch-decision-tree.8ball.yaml"
    );
    let t = c.tool("decision_tree", json!({ "path": path }));
    assert!((t["value"].as_f64().unwrap() - 352.5).abs() < 1e-9, "{t}");
    assert_eq!(t["policy"][0]["option"], "test market first");
    assert!(t.get("simulation").is_none());
    let tree_less = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/inventory-order.8ball.yaml"
    ))
    .unwrap();
    assert!(
        c.tool_error("decision_tree", json!({ "model": tree_less }))
            .contains("no decision_tree")
    );
}

#[test]
fn compare_runs_flags_a_shifted_mean_via_mcp() {
    let mut c = Client::start();
    let model = |mean: f64| {
        format!(
            "schema: 8ball/v0\nname: c\nassumptions:\n  x: {{ dist: {{ type: normal, mean: {mean}, sd: 10 }} }}\noutputs:\n  x: {{}}\n"
        )
    };
    let run = |c: &mut Client, mean: f64, seed: u64| {
        c.tool(
            "run_simulation",
            json!({ "model": model(mean), "trials": 10000, "seed": seed }),
        )
    };
    let (a, b, shifted) = (
        run(&mut c, 100.0, 1),
        run(&mut c, 100.0, 2),
        run(&mut c, 101.0, 3),
    );
    let file = std::env::temp_dir().join(format!("8ball-mcp-compare-{}.json", std::process::id()));
    std::fs::write(&file, b.to_string()).unwrap();
    let r = c.tool(
        "compare_runs",
        json!({ "runs": [a, file, shifted], "labels": ["base", "same"] }),
    );
    assert_eq!(r["runs"][0]["label"], "base");
    assert_eq!(r["runs"][2]["label"], "run 3");
    let mean = &r["outputs"][0]["stats"][0];
    assert_eq!(mean["stat"], "mean");
    assert_eq!(mean["beyond_error"], json!([null, false, true]));
    assert!(
        c.tool_error("compare_runs", json!({ "runs": [a] }))
            .contains("at least two")
    );
}
