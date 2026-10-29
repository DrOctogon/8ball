use serde_json::Value;
use std::{path::PathBuf, process::Command};

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("8ball-panel-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn quoted_panel_identifiers_round_trip_and_formula_ids_cannot_overwrite_csv() {
    let dir = dir("csv");
    let input = dir.join("input.csv");
    let output = dir.join("output.csv");
    let mut csv = String::from("id,period,v\n");
    let ids = ["north,west", "quote\"here", "two\nlines"];
    for id in ids {
        for t in 1..=8 {
            csv.push_str(&format!(
                "\"{}\",{t},{}\n",
                id.replace('"', "\"\""),
                100 + t
            ));
        }
    }
    std::fs::write(&input, csv).unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_8ball"))
            .arg("forecast")
            .arg(&input)
            .args([
                "--id",
                "id",
                "--time",
                "period",
                "--value",
                "v",
                "--methods",
                "single_moving_average",
                "--horizon",
                "2",
                "--out",
            ])
            .arg(&output)
            .output()
            .unwrap()
    };
    let result = run();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let table = eightball_data::load(&output, None).unwrap();
    assert_eq!(table.columns.len(), 5);
    assert_eq!(table.rows(), 6);
    assert_eq!(
        table
            .column("id")
            .unwrap()
            .cells
            .iter()
            .map(|v| v.text())
            .collect::<Vec<_>>(),
        ids.iter()
            .flat_map(|id| [id.to_string(), id.to_string()])
            .collect::<Vec<_>>()
    );
    std::fs::write(
        &input,
        "id,period,v\n=1+1,1,100\n=1+1,2,102\n=1+1,3,105\n=1+1,4,108\n",
    )
    .unwrap();
    std::fs::write(&output, "keep my existing output").unwrap();
    let result = run();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("spreadsheet formula"));
    assert_eq!(
        std::fs::read_to_string(&output).unwrap(),
        "keep my existing output"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn panel_series_order_cannot_change_seasonal_hints() {
    let dir = dir("frequency");
    let mut monthly = String::new();
    let mut yearly = String::new();
    for t in 0..48 {
        let v = 100.0 + 20.0 * (std::f64::consts::TAU * t as f64 / 6.0).sin();
        monthly.push_str(&format!(
            "monthly,{}-{:02}-01,{v}\n",
            2020 + t / 12,
            1 + t % 12
        ));
        yearly.push_str(&format!("yearly,{}-01-01,{v}\n", 1970 + t));
    }
    let mut periods = vec![];
    for (name, rows) in [
        ("monthly-first", format!("{monthly}{yearly}")),
        ("yearly-first", format!("{yearly}{monthly}")),
    ] {
        let file = dir.join(format!("{name}.csv"));
        std::fs::write(&file, format!("id,date,v\n{rows}")).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
            .args(["--json", "forecast"])
            .arg(&file)
            .args([
                "--id",
                "id",
                "--time",
                "date",
                "--value",
                "v",
                "--methods",
                "seasonal_additive",
                "--horizon",
                "1",
            ])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let json: Value = serde_json::from_slice(&out.stdout).unwrap();
        let yearly = json["series"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "yearly")
            .unwrap();
        periods.push(yearly["forecast"]["period"].clone());
    }
    assert_eq!(periods[0], periods[1]);
    std::fs::remove_dir_all(dir).unwrap();
}
