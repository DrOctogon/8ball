//! `8ball data resample`, and the alignment warnings (W010, W011) on validate and run.
use std::process::{Command, Output};

use serde_json::Value;

fn bin(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(args)
        .output()
        .unwrap()
}

fn dir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("8ball-cli-resample-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn resample_writes_calendar_periods() {
    let d = dir();
    let file = d.join("daily.csv");
    // 2024-02-26 is a Monday; weeks end Wednesday. 03-01 has no value, 03-02 … 03-05 no rows.
    std::fs::write(
        &file,
        "day,units,note\n2024-02-26,1,a\n2024-02-28,2,b\n2024-02-29,4,c\n2024-03-01,,d\n2024-03-12,8,e\n",
    )
    .unwrap();
    let out = d.join("weekly.csv");
    let o = bin(&[
        "data",
        "resample",
        file.to_str().unwrap(),
        "--time",
        "day",
        "--value",
        "units",
        "--to",
        "weekly",
        "--how",
        "sum",
        "--week-end",
        "wed",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(
        std::fs::read_to_string(&out).unwrap(),
        "day,units\n2024-02-28,3\n2024-03-06,4\n2024-03-13,8\n"
    );
    let o = bin(&[
        "data",
        "resample",
        file.to_str().unwrap(),
        "--to",
        "monthly",
        "--how",
        "mean",
    ]);
    assert_eq!(
        String::from_utf8(o.stdout).unwrap(),
        "day,units\n2024-02-01,2.3333333333333335\n2024-03-01,8\n"
    );
}

#[test]
fn validate_and_run_warn_about_mixed_and_coarser_regressors() {
    let d = dir();
    let mut sales = String::from("week,sales\n");
    let mut cpi = String::from("date,cpi\n");
    for m in 1..=12 {
        cpi.push_str(&format!("2023-{m:02}-01,{}\n", 300 + m));
        for day in [1, 8, 15, 22] {
            sales.push_str(&format!("2023-{m:02}-{day:02},{}\n", 90 + m + day % 5));
        }
    }
    std::fs::write(d.join("sales.csv"), sales).unwrap();
    std::fs::write(d.join("cpi.csv"), cpi).unwrap();
    let model = d.join("m.8ball.yaml");
    std::fs::write(
        &model,
        "schema: 8ball/v0\nname: align\ndata:\n  sales: { source: sales.csv, time: week, value: sales, adjustment: nsa }\n  cpi: { source: cpi.csv, time: date, value: cpi, adjustment: sa }\n\
         forecasts:\n  fc: { series: sales, horizon: 4, methods: [multiple_linear_regression], regressors: [{ series: cpi }] }\n\
         assumptions:\n  next: { from_forecast: { forecast: fc, aggregate: sum } }\noutputs:\n  next: {}\n",
    )
    .unwrap();
    let v = bin(&["--json", "validate", model.to_str().unwrap()]);
    assert!(v.status.success());
    let report: Value = serde_json::from_slice(&v.stdout).unwrap();
    let codes: Vec<&str> = report[0]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["code"].as_str().unwrap())
        .collect();
    assert_eq!(codes, ["W010", "W011"]);
    let run: Value = serde_json::from_slice(
        &bin(&["--json", "run", model.to_str().unwrap(), "--trials", "200"]).stdout,
    )
    .unwrap();
    let warnings = run["warnings"].to_string();
    assert!(
        warnings.contains("seasonally adjusted") && warnings.contains("as-of join"),
        "{warnings}"
    );
}

#[test]
fn mcp_resample_data_equals_the_cli_json() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../templates/data/daily-shop-sales.csv");
    let f = file.to_str().unwrap();
    let o = bin(&[
        "--json",
        "data",
        "resample",
        f,
        "--to",
        "weekly",
        "--how",
        "sum",
        "--week-end",
        "wed",
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let cli: Value = serde_json::from_slice(&o.stdout).unwrap();
    let args = serde_json::json!({ "file": f, "to": "weekly", "how": "sum", "week_end": "wed" });
    assert_eq!(eightball_mcp::call("resample_data", &args).unwrap(), cli);
    assert_eq!(cli["frequency"], "weekly");
    let err = eightball_mcp::call(
        "resample_data",
        &serde_json::json!({ "file": f, "to": "monthly", "how": "sum", "week_end": "wed" }),
    )
    .unwrap_err();
    assert!(err.contains("week_end only applies"), "{err}");
    let err = eightball_mcp::call(
        "resample_data",
        &serde_json::json!({ "file": f, "to": "hourly", "how": "sum" }),
    )
    .unwrap_err();
    assert!(err.starts_with("resample:"), "{err}");
}
