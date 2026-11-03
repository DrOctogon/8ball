use serde_json::Value;
use std::process::Command;

#[test]
fn classify_cli_reports_abc_xyz_and_refuses_formula_ids_in_csv() {
    let dir = std::env::temp_dir().join(format!("8ball-classify-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = dir.join("items.csv");
    std::fs::write(
        &input,
        "sku,week,units\nbolt,1,70\nbolt,2,70\nnut,1,10\nnut,2,30\ngear,1,0\ngear,2,30\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["--json", "classify", "--id", "sku", "--value", "units"])
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rows: Value = serde_json::from_slice(&out.stdout).unwrap();
    let classes: Vec<(String, String, String)> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["id"].as_str().unwrap().into(),
                r["abc"].as_str().unwrap().into(),
                r["xyz"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        classes,
        [
            ("bolt".into(), "A".into(), "X".into()),
            ("nut".into(), "A".into(), "X".into()),
            ("gear".into(), "B".into(), "Y".into())
        ]
    );
    std::fs::write(&input, "sku,week,units\n=cmd,1,5\n=cmd,2,5\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["classify", "--id", "sku", "--out"])
        .arg(dir.join("out.csv"))
        .arg(&input)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(!dir.join("out.csv").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn decision_table_and_sim2d_cli_run_shipped_templates() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args([
            "--json",
            "decision-table",
            "--vars",
            "order_qty",
            "--output",
            "profit",
            "--points",
            "3",
            "--trials",
            "300",
        ])
        .arg(root.join("templates/inventory-order.8ball.yaml"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let t: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(t["values"][0].as_array().unwrap().len(), 3);
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args([
            "--json",
            "sim2d",
            "--uncertain",
            "units_rented",
            "--outer",
            "5",
            "--inner",
            "200",
        ])
        .arg(root.join("templates/futura-apartments.8ball.yaml"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let r: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(r["outputs"][0]["samples"].as_array().unwrap().len(), 5);
}

#[test]
fn forecast_hierarchy_cli_builds_levels_and_writes_csv() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::temp_dir().join(format!("8ball-hier-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args([
            "--json",
            "forecast-hierarchy",
            "--id",
            "store",
            "--hierarchy",
        ])
        .arg(root.join("templates/shop-hierarchy.csv"))
        .args([
            "--horizon",
            "3",
            "--paths",
            "200",
            "--methods",
            "single_exponential_smoothing",
            "--out",
        ])
        .arg(dir.join("h.csv"))
        .arg(root.join("templates/data/shop-sales.csv"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let r: Value = serde_json::from_slice(&out.stdout).unwrap();
    let series = r["reconciliation"]["series"].as_array().unwrap();
    assert_eq!(series.len(), 7);
    let f = |id: &str| {
        series.iter().find(|s| s["id"] == id).unwrap()["forecast"][0]
            .as_f64()
            .unwrap()
    };
    assert!((f("total") - f("north") - f("south")).abs() < 1e-9);
    let csv = std::fs::read_to_string(dir.join("h.csv")).unwrap();
    assert!(csv.starts_with("node,period,base,forecast,lower,upper\n"));
    assert_eq!(csv.lines().count(), 1 + 7 * 3);
    std::fs::remove_dir_all(dir).unwrap();
}
