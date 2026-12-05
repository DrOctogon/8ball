//! `prepare:` on data entries: steps run after the file is read and before `resample`, the same
//! way every run.

use std::path::PathBuf;

use eightball_model::{Model, io};
use eightball_sim::forecasting::{load_data_entry, run_forecasts};

fn dir() -> PathBuf {
    // One directory per call: tests run in parallel and would rewrite each other's files.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("8ball-prepare-sim-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn model(data: &str) -> Model {
    io::from_yaml_str(&format!(
        "schema: 8ball/v0\nname: prep\ndata:\n{data}forecasts:\n  fc: {{ series: sales, horizon: 4, methods: [holt_winters_additive, single_exponential_smoothing] }}\n\
         assumptions:\n  next: {{ from_forecast: {{ forecast: fc, aggregate: sum }} }}\noutputs:\n  next: {{}}\n"
    ))
    .unwrap()
}

fn paths(m: &Model, d: &std::path::Path) -> Vec<Vec<f64>> {
    run_forecasts(m, Some(d), 5)
        .unwrap()
        .remove("fc")
        .unwrap()
        .paths
}

#[test]
fn prepared_long_file_forecasts_like_the_plain_file_and_reruns_identically() {
    let d = dir();
    // Daily rows for two stores (store b first each day); store a's monthly totals are the plain file.
    let (mut long, mut monthly) = (
        String::from("day,store,units\n"),
        String::from("month,units\n"),
    );
    for (k, (y, m)) in (2021..2024)
        .flat_map(|y| (1..=12).map(move |m| (y, m)))
        .enumerate()
    {
        let mut total = 0;
        for day in 1..=28 {
            let v = 40 + (k as i64 % 12) * 2 + i64::from(day % 5);
            total += v;
            long.push_str(&format!("{y}-{m:02}-{day:02},b,{}\n", v * 3));
            long.push_str(&format!("{y}-{m:02}-{day:02},a,{v}\n"));
        }
        monthly.push_str(&format!("{y}-{m:02}-01,{total}\n"));
    }
    std::fs::write(d.join("long.csv"), long).unwrap();
    std::fs::write(d.join("monthly.csv"), monthly).unwrap();
    let prepared = model(
        "  sales:\n    source: long.csv\n    time: day\n    value: units\n    resample: { to: monthly, how: sum }\n    prepare:\n      - filter: { column: store, equals: a }\n      - select: [day, units]\n",
    );
    let plain = model("  sales: { source: monthly.csv, time: month, value: units }\n");
    assert!(eightball_model::validate(&prepared).is_empty());
    let (_, counts) = load_data_entry(&prepared, Some(&d), "sales").unwrap();
    assert_eq!(
        counts
            .iter()
            .map(|c| (c.rows_in, c.rows_out))
            .collect::<Vec<_>>(),
        [(2016, 1008), (1008, 1008)]
    );
    let first = paths(&prepared, &d);
    assert_eq!(first, paths(&plain, &d));
    assert_eq!(first, paths(&prepared, &d));
}

#[test]
fn a_failing_step_names_the_data_entry_step_and_column() {
    let d = dir();
    std::fs::write(d.join("tiny.csv"), "month,units\n2024-01-01,1\n").unwrap();
    let m = model(
        "  sales:\n    source: tiny.csv\n    prepare:\n      - drop_missing: {}\n      - sort: { by: [unit] }\n",
    );
    let e = load_data_entry(&m, Some(&d), "sales").unwrap_err();
    assert!(
        e.starts_with("data 'sales': prepare step 2 (sort): no column 'unit'"),
        "{e}"
    );
}
