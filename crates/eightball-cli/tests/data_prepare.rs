//! `8ball data prepare` and `8ball data preview`.
use std::process::{Command, Output};

use serde_json::Value;

fn bin(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(args)
        .output()
        .unwrap()
}

fn dir() -> std::path::PathBuf {
    // One directory per call: tests run in parallel and would rewrite each other's files.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("8ball-cli-prepare-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("sales.csv"),
        "region,month,units\nWest,2024-01,3\nEast,2024-01,\nWest,2024-02,5\nEast,2024-02,7\n",
    )
    .unwrap();
    std::fs::write(
        d.join("steps.yaml"),
        "- drop_missing: {}\n- aggregate: { by: [region], columns: { total: { column: units, how: sum } } }\n- sort: { by: [total], descending: true }\n",
    )
    .unwrap();
    d
}

#[test]
fn prepare_writes_csv_and_reports_rows_per_step() {
    let d = dir();
    let (file, steps, out) = (d.join("sales.csv"), d.join("steps.yaml"), d.join("out.csv"));
    let o = bin(&[
        "data",
        "prepare",
        file.to_str().unwrap(),
        "--steps",
        steps.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(
        std::fs::read_to_string(&out).unwrap(),
        "region,total\nWest,8\nEast,7\n"
    );
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("step 1 drop_missing: 4 → 3 rows"), "{err}");
    assert!(err.contains("step 2 aggregate: 3 → 2 rows"), "{err}");

    let o = bin(&[
        "data",
        "prepare",
        file.to_str().unwrap(),
        "--steps",
        steps.to_str().unwrap(),
        "--json",
    ]);
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["columns"], serde_json::json!(["region", "total"]));
    assert_eq!(v["steps"][2]["rows_out"], 2);

    std::fs::write(d.join("bad.yaml"), "- sort: { by: [unit] }\n").unwrap();
    let o = bin(&[
        "data",
        "prepare",
        file.to_str().unwrap(),
        "--steps",
        d.join("bad.yaml").to_str().unwrap(),
    ]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("prepare step 1 (sort): no column 'unit'"),
        "{err}"
    );
}

#[test]
fn preview_shows_a_model_entry_after_its_steps() {
    let d = dir();
    let model = d.join("m.8ball.yaml");
    std::fs::write(
        &model,
        "schema: 8ball/v0\nname: t\ndata:\n  sales:\n    source: sales.csv\n    prepare:\n      - filter: { column: region, equals: West }\n",
    )
    .unwrap();
    let o = bin(&[
        "data",
        "preview",
        model.to_str().unwrap(),
        "sales",
        "--rows",
        "1",
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "step 1 filter: 4 → 2 rows\nregion  month    units\nWest    2024-01  3\n1 of 2 rows\n"
    );
    let o = bin(&[
        "--json",
        "data",
        "preview",
        model.to_str().unwrap(),
        "sales",
    ]);
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["rows"][1], serde_json::json!(["West", "2024-02", 5.0]));
}
