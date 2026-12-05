//! Data preparation steps against pandas (oracles/gen_prepare.py).

use eightball_data::{Cell, Table, load, prepare};
use eightball_model::PrepareStep;
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../oracles/fixtures/prepare.json")).unwrap()
}

fn input(name: &str, csv: &str) -> Table {
    // One directory per call: tests run in parallel and would rewrite each other's files.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("8ball-prepare-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join(format!("{name}.csv"));
    std::fs::write(&p, csv).unwrap();
    load(&p, None).unwrap()
}

fn steps(v: &Value) -> Vec<PrepareStep> {
    serde_json::from_value(v.clone()).unwrap()
}

fn same(got: &Cell, want: &Value) -> bool {
    match want {
        Value::Null => *got == Cell::Empty,
        Value::String(s) => *got != Cell::Empty && got.text() == *s,
        Value::Number(n) => {
            let w = n.as_f64().unwrap();
            got.number()
                .is_some_and(|g| (g - w).abs() <= 1e-12 * w.abs().max(1.0))
        }
        _ => false,
    }
}

#[test]
fn every_step_kind_matches_pandas() {
    let f = fixture();
    let cases = f["cases"].as_array().unwrap();
    assert!(cases.len() >= 30);
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let src = c["input"].as_str().unwrap();
        let t = input(src, f["inputs"][src].as_str().unwrap());
        let (out, counts) =
            prepare(t, &steps(&c["steps"])).unwrap_or_else(|e| panic!("{name}: {e}"));
        let columns: Vec<&str> = out.columns.iter().map(|c| c.name.as_str()).collect();
        let want: Vec<&str> = c["columns"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(columns, want, "{name}: columns");
        let rows = c["rows"].as_array().unwrap();
        assert_eq!(out.rows(), rows.len(), "{name}: rows");
        for (r, row) in rows.iter().enumerate() {
            for (k, want) in row.as_array().unwrap().iter().enumerate() {
                let got = &out.columns[k].cells[r];
                assert!(
                    same(got, want),
                    "{name}: row {r} column {}: got {got:?}, pandas {want}",
                    columns[k]
                );
            }
        }
        let counts: Vec<[usize; 2]> = counts.iter().map(|s| [s.rows_in, s.rows_out]).collect();
        let want: Vec<[usize; 2]> = serde_json::from_value(c["counts"].clone()).unwrap();
        assert_eq!(counts, want, "{name}: rows in → out");
    }
}

#[test]
fn prepare_reruns_identically() {
    let f = fixture();
    let c = f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "pipeline")
        .unwrap();
    let t = input("sales", f["inputs"]["sales"].as_str().unwrap());
    let a = prepare(t.clone(), &steps(&c["steps"])).unwrap().0;
    let b = prepare(t, &steps(&c["steps"])).unwrap().0;
    assert_eq!(a.to_csv().unwrap(), b.to_csv().unwrap());
}

#[test]
fn errors_name_the_step_and_column() {
    let f = fixture();
    let t = input("sales", f["inputs"]["sales"].as_str().unwrap());
    let run = |s: Value| {
        prepare(t.clone(), &steps(&s))
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };
    let e = run(serde_json::json!([{ "select": ["units"] }, { "sort": { "by": ["regin"] } }]));
    assert!(
        e.contains("prepare step 2 (sort)") && e.contains("'regin'"),
        "{e}"
    );
    let e = run(serde_json::json!([{ "compute": { "name": "x", "expr": "unitz * 2" } }]));
    assert!(
        e.contains("prepare step 1 (compute)") && e.contains("'unitz'"),
        "{e}"
    );
    let e = run(serde_json::json!([{ "filter": { "expr": "region > 1" } }]));
    assert!(e.contains("'region' is text"), "{e}");
    let e = run(serde_json::json!([
        { "aggregate": { "by": ["region"], "columns": { "s": { "column": "store", "how": "sum" } } } }
    ]));
    assert!(
        e.contains("step 1 (aggregate)") && e.contains("'store' has text"),
        "{e}"
    );
    let e = run(serde_json::json!([
        { "pivot_wider": { "id": "region", "names_from": "month", "values_from": "units" } }
    ]));
    assert!(
        e.contains("step 1 (pivot_wider)") && e.contains("more than one 'units'"),
        "{e}"
    );
    let e = run(serde_json::json!([{ "rename": { "units": "price" } }]));
    assert!(e.contains("column 'price' would appear twice"), "{e}");
}

#[test]
fn csv_output_refuses_formula_text() {
    let t = input("f", "a,b\n=1+1,-2\n");
    assert!(t.to_csv().unwrap_err().to_string().contains("formula"));
    let t = input("g", "a,b\n\"x, y\",-2.5\n");
    assert_eq!(t.to_csv().unwrap(), "a,b\n\"x, y\",-2.5\n");
}
