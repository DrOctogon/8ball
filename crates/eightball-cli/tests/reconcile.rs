use serde_json::{Value, json};
use std::process::Command;

#[test]
fn reconcile_cli_sums_leaf_forecasts_and_rejects_missing_members() {
    let dir = std::env::temp_dir().join(format!("8ball-reconcile-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = dir.join("hierarchy.json");
    let mut request = json!({
        "hierarchy": [{"parent":"total","child":"a"},{"parent":"total","child":"b"}],
        "series": [
            {"id":"a","labels":["2027-01","2027-02"],"forecast":[1,2]},
            {"id":"b","labels":["2027-01","2027-02"],"forecast":[10,20]}
        ]
    });
    std::fs::write(&input, request.to_string()).unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_8ball"))
            .args(["--json", "reconcile"])
            .arg(&input)
            .output()
            .unwrap()
    };
    let out = run();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["method"], "bottom_up");
    let total = result["series"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "total")
        .unwrap();
    assert_eq!(total["forecast"], json!([11.0, 22.0]));
    assert!(total.get("lower").is_none());
    request["series"].as_array_mut().unwrap().pop();
    std::fs::write(&input, request.to_string()).unwrap();
    let out = run();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("missing leaf"));
    assert!(out.stdout.is_empty());
    // A base forecast for the total switches to top-down via --method.
    request["series"].as_array_mut().unwrap().extend([
        json!({"id":"b","labels":["2027-01","2027-02"],"forecast":[10,20]}),
        json!({"id":"total","labels":["2027-01","2027-02"],"forecast":[22,44]}),
    ]);
    std::fs::write(&input, request.to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["--json", "reconcile", "--method", "top_down"])
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["method"], "top_down");
    let a = result["series"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "a")
        .unwrap();
    assert_eq!(a["forecast"], json!([2.0, 4.0]));
    // --non-negative zeroes a negative leaf and keeps the total its sum.
    request["series"][0]["forecast"] = json!([-10, 2]);
    std::fs::write(&input, request.to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(["--json", "reconcile", "--method", "ols", "--non-negative"])
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    let get = |id: &str| -> Vec<f64> {
        let s = result["series"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == id)
            .unwrap();
        serde_json::from_value(s["forecast"].clone()).unwrap()
    };
    assert_eq!(get("a")[0], 0.0);
    assert!((get("total")[0] - get("b")[0]).abs() < 1e-12);
    std::fs::remove_dir_all(dir).unwrap();
}
