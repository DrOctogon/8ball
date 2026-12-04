//! Vintage backtests on recorded FRED/ALFRED data (GDPC1, 2010–2019): each rolling window fits on
//! the values as published on its cut-off date, not on today's revised (and rebased) values.

use std::path::PathBuf;

use eightball_forecast::{Method, Options, Validation};
use eightball_model::snapshot::{self, SnapshotMeta};
use eightball_model::{Model, io};
use eightball_sim::forecasting::backtest_vintages;
use eightball_sim::{RunOptions, run};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../eightball-connectors/tests/fixtures")
        .join(name)
}

fn model(vintages: bool) -> Model {
    io::from_yaml_str(&format!(
        "schema: 8ball/v0\nname: gdp\ndata:\n  gdp: {{ source: gdp.csv, time: date, value: gdp, fetch: {{ source: fred, series: GDPC1 }} }}\n\
         forecasts:\n  gdp_fc: {{ series: gdp, horizon: 2, methods: [single_exponential_smoothing, double_exponential_smoothing], validation: {{ kind: rolling_windows, size: 4, vintages: {vintages} }} }}\n\
         assumptions:\n  next: {{ from_forecast: {{ forecast: gdp_fc, aggregate: sum }} }}\noutputs:\n  next: {{}}\n"
    ))
    .unwrap()
}

/// The snapshot, its vintages and metadata as `8ball data refresh` writes them.
fn setup(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("8ball-vintages-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let csv = std::fs::read(fixture("fred-gdpc1-2010-2019.csv")).unwrap();
    let vintages = std::fs::read(fixture("alfred-gdpc1-vintages-2019.csv")).unwrap();
    let path = dir.join("gdp.csv");
    std::fs::write(&path, &csv).unwrap();
    std::fs::write(snapshot::vintages_path(&path), &vintages).unwrap();
    let meta = SnapshotMeta {
        request: serde_json::json!({ "source": "fred", "series": "GDPC1" }),
        url: "https://fred.stlouisfed.org/graph/fredgraph.csv?id=GDPC1".into(),
        fetched_at: snapshot::format_rfc3339(snapshot::now_unix()),
        sha256: snapshot::sha256_hex(&csv),
        units: None,
        adjustment: Default::default(),
        currency: None,
        frequency: None,
        attribution: "Source: FRED".into(),
        licence: "FRED terms".into(),
        cadence_days: Some(92),
        description: None,
        vintages_sha256: Some(snapshot::sha256_hex(&vintages)),
    };
    std::fs::write(
        snapshot::meta_path(&path),
        serde_json::to_string(&meta).unwrap(),
    )
    .unwrap();
    dir
}

/// `(cutoff, date) → value` straight from the recorded vintages file.
fn as_published(cutoff: &str, date: &str) -> Option<f64> {
    std::fs::read_to_string(fixture("alfred-gdpc1-vintages-2019.csv"))
        .unwrap()
        .lines()
        .find_map(|l| {
            let mut c = l.split(',');
            (c.next() == Some(cutoff) && c.next() == Some(date))
                .then(|| c.next().unwrap().parse().ok())
                .flatten()
        })
}

#[test]
fn rolling_windows_fit_on_the_vintage_of_their_cutoff() {
    let dir = setup("windows");
    let m = model(true);
    assert!(
        eightball_model::validate(&m)
            .iter()
            .chain(&snapshot::check(
                &m,
                Some(&dir),
                "MODEL",
                snapshot::now_unix()
            ))
            .all(|d| d.severity != eightball_model::Severity::Error),
    );
    let table = eightball_data::load(&dir.join("gdp.csv"), None).unwrap();
    let series = eightball_data::series(&table, Some("date"), Some("gdp")).unwrap();
    assert_eq!(series.labels.len(), 40);
    let windows = backtest_vintages(&m, Some(&dir), &m.forecasts["gdp_fc"], &series).unwrap();
    // Cut-offs are the first held-out quarter of each window: 2019-01-01 … 2019-10-01.
    assert_eq!(
        windows.iter().map(|(o, _)| *o).collect::<Vec<_>>(),
        [36, 37, 38, 39]
    );
    for (origin, training) in &windows {
        let cutoff = &series.labels[*origin];
        assert_eq!(training.len(), *origin);
        for (t, v) in training.iter().enumerate() {
            assert_eq!(*v, as_published(cutoff, &series.labels[t]), "{cutoff}");
        }
    }
    // Explicit values: at 2019-01-01, 2018 Q4 was not yet published (missing) and 2018 Q3 was
    // 18664.973 in 2012 dollars; today's snapshot has 20276.154 (2017 dollars).
    let first = &windows[0].1;
    assert_eq!(first[35], None);
    assert_eq!(first[34], Some(18664.973));
    assert_eq!(series.values[34], Some(20276.154));
    assert_eq!(windows[3].1[35], Some(18783.548));

    // Each fold forecast is the forecast fitted on that vintage alone.
    let opts = |vintages| Options {
        horizon: 2,
        methods: Some(vec![Method::SingleExponentialSmoothing]),
        validation: Validation::RollingWindows {
            backtest_length: 4,
            stride: 1,
        },
        paths: 0,
        vintages,
        ..Options::default()
    };
    let with = eightball_forecast::forecast(&series.values, &opts(windows.clone())).unwrap();
    let without = eightball_forecast::forecast(&series.values, &opts(vec![])).unwrap();
    let (bt, revised) = (with.backtest.unwrap(), without.backtest.unwrap());
    for ((fold, old), (origin, training)) in bt.folds.iter().zip(&revised.folds).zip(&windows) {
        assert_eq!(fold.origin, *origin);
        let direct = eightball_forecast::forecast(
            training,
            &Options {
                horizon: fold.horizon,
                methods: Some(vec![Method::SingleExponentialSmoothing]),
                paths: 0,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(fold.methods[0].forecast, direct.forecast);
        assert_ne!(fold.methods[0].forecast, old.methods[0].forecast);
    }
    // The final forecast still uses today's values.
    assert_eq!(with.forecast, without.forecast);
}

#[test]
fn reports_say_whether_a_backtest_used_vintages() {
    let dir = setup("report");
    let o = RunOptions {
        trials: Some(200),
        seed: Some(1),
        base_dir: Some(dir.clone()),
        ..Default::default()
    };
    let r = run(&model(true), &o).unwrap();
    assert_eq!(r.forecasts[0].backtest_vintages, Some(true));
    assert!(
        r.notes[0].ends_with("; backtest on as-published vintages"),
        "{:?}",
        r.notes
    );
    let r = run(&model(false), &o).unwrap();
    assert_eq!(r.forecasts[0].backtest_vintages, Some(false));
    assert!(r.notes[0].ends_with("; backtest on revised data"));

    // Missing vintages are an error naming the refresh command.
    std::fs::remove_file(snapshot::vintages_path(&dir.join("gdp.csv"))).unwrap();
    let e = format!("{:?}", run(&model(true), &o).unwrap_err());
    assert!(
        e.contains("E015") && e.contains("8ball data refresh MODEL gdp"),
        "{e}"
    );
    // A series that is not FRED-backed cannot use vintages.
    let mut m = model(true);
    m.data["gdp"].fetch = None;
    assert!(eightball_model::validate(&m).iter().any(|d| {
        d.message
            .contains("vintages need data 'gdp' fetched from FRED")
    }));
}
