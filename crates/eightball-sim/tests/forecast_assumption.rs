use eightball_model::io;
use eightball_sim::{RunOptions, run};

const AIR: [f64; 144] = [
    112., 118., 132., 129., 121., 135., 148., 148., 136., 119., 104., 118., 115., 126., 141., 135.,
    125., 149., 170., 170., 158., 133., 114., 140., 145., 150., 178., 163., 172., 178., 199., 199.,
    184., 162., 146., 166., 171., 180., 193., 181., 183., 218., 230., 242., 209., 191., 172., 194.,
    196., 196., 236., 235., 229., 243., 264., 272., 237., 211., 180., 201., 204., 188., 235., 227.,
    234., 264., 302., 293., 259., 229., 203., 229., 242., 233., 267., 269., 270., 315., 364., 347.,
    312., 274., 237., 278., 284., 277., 317., 313., 318., 374., 413., 405., 355., 306., 271., 306.,
    315., 301., 356., 348., 355., 422., 465., 467., 404., 347., 305., 336., 340., 318., 362., 348.,
    363., 435., 491., 505., 404., 359., 310., 337., 360., 342., 406., 396., 420., 472., 548., 559.,
    463., 407., 362., 405., 417., 391., 419., 461., 472., 535., 622., 606., 508., 461., 390., 432.,
];

fn setup() -> std::path::PathBuf {
    // One directory per call: tests run in parallel and would otherwise rewrite the same CSV
    // while another test reads it.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("8ball-fc-{}-{n}", std::process::id()));
    std::fs::create_dir_all(dir.join("data")).unwrap();
    let mut csv = String::from("month,passengers\n");
    for (i, v) in AIR.iter().enumerate() {
        csv.push_str(&format!("{}-{:02}-01,{v}\n", 1949 + i / 12, i % 12 + 1));
    }
    std::fs::write(dir.join("data/air.csv"), csv).unwrap();
    dir
}

const MODEL: &str = "schema: 8ball/v0\nname: airline\ndata:\n  air: { source: data/air.csv, time: month, value: passengers }\nforecasts:\n  traffic: { series: air, horizon: 12 }\nassumptions:\n  next_year: { from_forecast: { forecast: traffic, aggregate: sum } }\n  january: { from_forecast: { forecast: traffic, aggregate: period, period: 1 } }\n  fare: { dist: { type: triangular, min: 90, mode: 100, max: 120 } }\nformulas:\n  revenue: next_year * fare\noutputs:\n  revenue: {}\n  next_year: {}\n  january: {}\n";

#[test]
fn forecast_backed_assumptions_flow_into_the_simulation() {
    let dir = setup();
    let m = io::from_yaml_str(MODEL).unwrap();
    let o = RunOptions {
        trials: Some(20_000),
        seed: Some(3),
        base_dir: Some(dir.clone()),
        ..Default::default()
    };
    let r = run(&m, &o).unwrap();
    let stat = |n: &str| r.output(n).unwrap().summary.clone().unwrap();
    // The 1961 total of the multiplicative Holt-Winters point forecast is ≈ 5,900 passengers;
    // the simulated sum should be centred there with real spread.
    let ny = stat("next_year");
    assert!(
        (5400.0..6400.0).contains(&ny.mean),
        "next_year mean {}",
        ny.mean
    );
    assert!(ny.std > 50.0 && ny.std < 800.0, "next_year sd {}", ny.std);
    let jan = stat("january");
    assert!(
        (400.0..490.0).contains(&jan.mean),
        "january mean {}",
        jan.mean
    );
    assert!(
        jan.std < ny.std,
        "a single month is less uncertain than the year"
    );
    assert!(
        r.notes
            .iter()
            // In-sample RMSE puts the auto-selected seasonal ARIMA and Holt-Winters within 1%.
            .any(|w| w.contains("forecast 'traffic'")
                && (w.contains("Holt-Winters") || w.contains("ARIMA("))),
        "{:?}",
        r.notes
    );
    // Rank sensitivity sees the forecast-backed assumption like any other.
    assert!(
        r.output("revenue")
            .unwrap()
            .sensitivity
            .iter()
            .any(|s| s.assumption == "next_year")
    );
    // Reproducible, and works with Latin hypercube sampling.
    let again = run(&m, &o).unwrap();
    assert_eq!(r.receipt.outputs_sha256, again.receipt.outputs_sha256);
    let lhs = RunOptions {
        sampling: Some(eightball_model::Sampling::LatinHypercube),
        ..o
    };
    assert!(run(&m, &lhs).is_ok());
}

#[test]
fn missing_data_is_a_clear_error() {
    let m = io::from_yaml_str(MODEL).unwrap();
    let o = RunOptions {
        trials: Some(10),
        seed: Some(1),
        base_dir: Some("/nonexistent".into()),
        ..Default::default()
    };
    let e = run(&m, &o).unwrap_err();
    assert!(
        format!("{e}").contains("cannot read")
            || matches!(&e, eightball_sim::SimError::Unsupported(m) if m.contains("cannot read")),
        "{e:?}"
    );
}

#[test]
fn arima_backed_assumptions_with_fixed_orders() {
    let dir = setup();
    let text = MODEL.replace(
        "traffic: { series: air, horizon: 12 }",
        "traffic: { series: air, horizon: 12, arima: { order: [0, 1, 1], seasonal: [0, 1, 1] } }",
    );
    let m = io::from_yaml_str(&text).unwrap();
    let o = RunOptions {
        trials: Some(5_000),
        seed: Some(3),
        base_dir: Some(dir),
        ..Default::default()
    };
    let r = run(&m, &o).unwrap();
    assert!(
        r.notes.iter().any(|n| n.contains("ARIMA(0,1,1)(0,1,1)12")),
        "{:?}",
        r.notes
    );
    let jan = r.output("january").unwrap().summary.clone().unwrap();
    // statsmodels' airline-model forecast for January 1961 is 447.05 (oracles/fixtures/arima.json).
    assert!((jan.mean - 447.05).abs() < 3.0, "january mean {}", jan.mean);
}

/// `arima: { search: fast }` keeps automatic orders (and every method) and reaches the search;
/// it is refused next to fixed orders, as are seasonal/constant without `order`.
#[test]
fn arima_search_fast_is_automatic_and_validated() {
    let dir = setup();
    let m = io::from_yaml_str(&MODEL.replace(
        "traffic: { series: air, horizon: 12 }",
        "traffic: { series: air, horizon: 12, methods: [arima], arima: { search: fast } }",
    ))
    .unwrap();
    assert!(
        eightball_model::validate(&m)
            .iter()
            .all(|d| d.severity != eightball_model::Severity::Error)
    );
    let fc = eightball_sim::forecasting::run_forecasts(&m, Some(&dir), 3).unwrap();
    assert!(fc["traffic"].summary.method.contains("ARIMA"));
    for (arima, field) in [
        ("{ order: [0, 1, 1], search: fast }", "arima.search"),
        ("{ seasonal: [0, 1, 1] }", "arima.order"),
    ] {
        let bad = io::from_yaml_str(&MODEL.replace(
            "traffic: { series: air, horizon: 12 }",
            &format!("traffic: {{ series: air, horizon: 12, arima: {arima} }}"),
        ))
        .unwrap();
        assert!(
            eightball_model::validate(&bad)
                .iter()
                .any(|d| d.severity == eightball_model::Severity::Error && d.path.ends_with(field)),
            "{arima}"
        );
    }
}

#[test]
fn events_resolve_by_date_and_shift_the_forecast() {
    let dir = setup();
    // A recurring December promotion, and a one-off strike: dates map to periods of the data.
    let text = MODEL.replace(
        "traffic: { series: air, horizon: 12 }",
        "traffic:\n    series: air\n    horizon: 12\n    events:\n      - { name: december, start: 1949-12, every: 12 }\n      - { name: strike, start: 1955-03-01, duration: 2 }",
    );
    let m = io::from_yaml_str(&text).unwrap();
    assert!(
        eightball_model::validate(&m)
            .iter()
            .all(|d| d.severity != eightball_model::Severity::Error)
    );
    let o = RunOptions {
        trials: Some(2_000),
        seed: Some(3),
        base_dir: Some(dir.clone()),
        ..Default::default()
    };
    assert!(run(&m, &o).is_ok());
    let bad = io::from_yaml_str(&MODEL.replace(
        "traffic: { series: air, horizon: 12 }",
        "traffic: { series: air, horizon: 12, events: [{ name: x, start: 1890-01 }] }",
    ))
    .unwrap();
    let o = RunOptions {
        trials: Some(10),
        seed: Some(3),
        base_dir: Some(dir),
        ..Default::default()
    };
    let e = run(&bad, &o).unwrap_err();
    assert!(format!("{e:?}").contains("no period matches"), "{e:?}");
}

/// Holidays in a data entry (`events_from`) give exactly the result of the same dates written
/// as an explicit event: dates map to the month that contains them, two in one month are one
/// occurrence, and rows with value 0 or outside the history and horizon are ignored.
#[test]
fn events_from_a_holiday_entry_equal_the_explicit_event() {
    let dir = setup();
    let mut csv = String::from("date,holiday\n1940-12-25,1\n1955-07-04,0\n1975-12-25,1\n");
    for y in 1949..=1961 {
        csv.push_str(&format!("{y}-12-25,1\n"));
    }
    csv.push_str("1950-12-26,1\n");
    std::fs::write(dir.join("data/holidays.csv"), csv).unwrap();
    let from = io::from_yaml_str(
        &MODEL
            .replace(
                "traffic: { series: air, horizon: 12 }",
                "traffic: { series: air, horizon: 12, events_from: holidays }",
            )
            .replace(
                "data:\n",
                "data:\n  holidays: { source: data/holidays.csv, time: date, value: holiday }\n",
            ),
    )
    .unwrap();
    let dates: Vec<String> = (1950..=1961).map(|y| format!("{y}-12")).collect();
    let explicit = io::from_yaml_str(&MODEL.replace(
        "traffic: { series: air, horizon: 12 }",
        &format!(
            "traffic: {{ series: air, horizon: 12, events: [{{ name: holidays, start: 1949-12, dates: [{}] }}] }}",
            dates.join(", ")
        ),
    ))
    .unwrap();
    for m in [&from, &explicit] {
        assert!(
            eightball_model::validate(m)
                .iter()
                .all(|d| d.severity != eightball_model::Severity::Error),
            "{:?}",
            eightball_model::validate(m)
        );
    }
    let o = RunOptions {
        trials: Some(2_000),
        seed: Some(3),
        base_dir: Some(dir.clone()),
        ..Default::default()
    };
    let (a, b) = (run(&from, &o).unwrap(), run(&explicit, &o).unwrap());
    assert_eq!(
        serde_json::to_string(&a.outputs).unwrap(),
        serde_json::to_string(&b.outputs).unwrap()
    );
    assert_eq!(a.notes, b.notes);
    let plain = run(&io::from_yaml_str(MODEL).unwrap(), &o).unwrap();
    assert_ne!(
        serde_json::to_string(&a.outputs).unwrap(),
        serde_json::to_string(&plain.outputs).unwrap(),
        "the holidays change the forecast"
    );

    let bad = |forecast: &str, data: &str| {
        let m = io::from_yaml_str(
            &MODEL
                .replace("traffic: { series: air, horizon: 12 }", forecast)
                .replace("data:\n", &format!("data:\n{data}")),
        )
        .unwrap();
        eightball_model::validate(&m)
            .into_iter()
            .filter(|d| d.severity == eightball_model::Severity::Error)
            .map(|d| d.message)
            .collect::<Vec<_>>()
            .join("; ")
    };
    let e = bad(
        "traffic: { series: air, horizon: 12, events_from: [nope] }",
        "",
    );
    assert!(e.contains("unknown data source 'nope'"), "{e}");
    let e = bad(
        "traffic: { series: air, horizon: 12, events_from: holidays }",
        "  holidays: { source: data/holidays.csv }\n",
    );
    assert!(e.contains("needs a `time` column"), "{e}");
}

fn templates() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates")
}

/// A hierarchy node's reconciled paths back the assumption: the simulated six-month total equals
/// the sum of the reconciled total forecast (bootstrap residuals have mean ≈ 0).
#[test]
fn hierarchy_node_paths_back_assumptions() {
    let dir = templates();
    let m = io::load(&dir.join("shop-hierarchy-plan.8ball.yaml")).unwrap();
    let r = run(
        &m,
        &RunOptions {
            base_dir: Some(dir.clone()),
            trials: Some(4000),
            ..Default::default()
        },
    )
    .unwrap();
    let sales = r.assumptions.iter().find(|a| a.name == "sales_6m").unwrap();
    let mean = sales.summary.as_ref().unwrap().mean;
    let fc = eightball_sim::forecasting::run_forecasts(&m, Some(&dir), 3).unwrap();
    let paths = &fc["total_sales"].paths;
    assert_eq!(paths.len(), eightball_sim::forecasting::PATHS);
    let path_mean = paths.iter().map(|p| p.iter().sum::<f64>()).sum::<f64>() / paths.len() as f64;
    assert!(
        (mean - path_mean).abs() < 0.02 * path_mean,
        "{mean} vs {path_mean}"
    );
    assert!(
        r.notes
            .iter()
            .any(|n| n.contains("node 'total'") && n.contains("mint_shrink")),
        "{:?}",
        r.notes
    );
}

/// `non_negative: true` reaches the reconciler: every path of the chosen node is ≥ 0.
#[test]
fn hierarchy_non_negative_option_constrains_node_paths() {
    let dir = templates();
    let text = std::fs::read_to_string(dir.join("shop-hierarchy-plan.8ball.yaml")).unwrap();
    let m = io::from_yaml_str(&text.replace(
        "method: mint_shrink",
        "method: mint_shrink\n      non_negative: true",
    ))
    .unwrap();
    assert!(
        m.forecasts["total_sales"]
            .hierarchy
            .as_ref()
            .unwrap()
            .non_negative
    );
    let fc = eightball_sim::forecasting::run_forecasts(&m, Some(&dir), 3).unwrap();
    assert!(fc["total_sales"].paths.iter().flatten().all(|v| *v >= 0.0));
}

#[test]
fn hierarchy_forecast_definitions_are_validated() {
    let bad = "schema: 8ball/v0\nname: h\ndata:\n  d: { source: x.csv, value: v }\nforecasts:\n  f:\n    series: d\n    horizon: 3\n    hierarchy: { node: total, keys: [region], crossed: true, method: top_down, id: store }\nassumptions:\n  a: { from_forecast: { forecast: f, aggregate: sum } }\noutputs:\n  a: {}\n";
    let diags = eightball_model::validate(&io::from_yaml_str(bad).unwrap());
    let msgs: Vec<&str> = diags.iter().map(|d| d.message.as_str()).collect();
    assert!(
        msgs.iter()
            .any(|m| m.contains("`id` with `edges`, or `keys`")),
        "{msgs:?}"
    );
    assert!(msgs.iter().any(|m| m.contains("need a tree")), "{msgs:?}");
}

#[test]
fn garch_forecast_backs_an_assumption_with_its_volatility() {
    let dir = templates();
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: vol\ndata:\n  r: { source: data/garch-returns.csv, time: date, value: ret }\nforecasts:\n  vol: { series: r, horizon: 10, methods: [garch] }\nassumptions:\n  ten_day: { from_forecast: { forecast: vol, aggregate: sum } }\noutputs:\n  ten_day: { risk: {} }\n",
    )
    .unwrap();
    let r = eightball_sim::run(
        &m,
        &eightball_sim::RunOptions {
            trials: Some(20_000),
            seed: Some(3),
            base_dir: Some(dir.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        r.notes.iter().any(|n| n.contains("GARCH(1,1)")),
        "{:?}",
        r.notes
    );
    // Reference: the same forecast directly. Sum of 10 uncorrelated shocks: variance Σ σ²ₖ.
    let y: Vec<f64> = std::fs::read_to_string(dir.join("data/garch-returns.csv"))
        .unwrap()
        .lines()
        .skip(1)
        .map(|l| l.split(',').nth(1).unwrap().parse().unwrap())
        .collect();
    let g = eightball_forecast::garch::fit(&y).unwrap();
    let want_sd = eightball_forecast::garch::variance_forecast(&g, &y, 10)
        .iter()
        .sum::<f64>()
        .sqrt();
    let s = r.output("ten_day").unwrap().summary.as_ref().unwrap();
    assert!(
        (s.std / want_sd - 1.0).abs() < 0.03,
        "sd {} vs {want_sd}",
        s.std
    );
    let mu = g.mu;
    // The assumption resamples the forecast's 5,000 paths, so their count sets the error.
    let se = s.std / (eightball_sim::forecasting::PATHS as f64).sqrt();
    assert!(
        (s.mean - 10.0 * mu).abs() < 4.0 * se,
        "mean {} vs {} (se {se})",
        s.mean,
        10.0 * mu
    );
    assert!(r.output("ten_day").unwrap().risk.as_ref().unwrap().cvar < s.mean);
}

#[test]
fn forecasts_report_their_method_and_backtest_coverage() {
    let dir = setup();
    let o = RunOptions {
        trials: Some(2_000),
        seed: Some(3),
        base_dir: Some(dir),
        ..Default::default()
    };
    // Without rolling windows the forecast is summarised but its coverage is not measured.
    let r = run(&io::from_yaml_str(MODEL).unwrap(), &o).unwrap();
    let f = &r.forecasts[0];
    assert_eq!((f.name.as_str(), f.observations), ("traffic", Some(144)));
    assert!(!f.method.is_empty() && f.calibration.is_none());

    let text = MODEL.replace(
        "traffic: { series: air, horizon: 12 }",
        "traffic: { series: air, horizon: 12, methods: [holt_winters_multiplicative], validation: { kind: rolling_windows, size: 36, stride: 2 } }",
    );
    let r = run(&io::from_yaml_str(&text).unwrap(), &o).unwrap();
    let c = r.forecasts[0]
        .calibration
        .as_ref()
        .expect("rolling windows measure coverage");
    let levels: Vec<f64> = c.coverage.iter().map(|v| v.level).collect();
    assert_eq!(levels, [0.8, 0.95]);
    for v in &c.coverage {
        let model = v.model.expect("model coverage");
        assert!((0.0..=1.0).contains(&model) && v.model_n > 0, "{v:?}");
    }
    // Serialised with the result, so CLI JSON, MCP and Python see it too.
    let json = serde_json::to_value(&r).unwrap();
    assert!(json["forecasts"][0]["calibration"]["coverage"].is_array());
}

/// Daily data takes the exact date (a weekend holiday in business-day data is dropped); weekly
/// data takes the week that contains the date, including forecast weeks.
#[test]
fn event_dates_map_to_daily_and_weekly_periods() {
    use eightball_data::{Frequency, Series};
    use eightball_forecast::events::Repeat;
    use eightball_sim::forecasting::date_event;
    let series = |labels: &[&str], frequency| Series {
        name: "y".into(),
        time: Some("date".into()),
        labels: labels.iter().map(|l| l.to_string()).collect(),
        values: vec![Some(1.0); labels.len()],
        frequency,
    };
    let days = series(
        &["2024-12-23", "2024-12-24", "2024-12-26", "2024-12-27"],
        Frequency::Daily,
    );
    let dates = ["2024-12-25", "2024-12-26", "2024-12-28", "2025-01-01"].map(String::from);
    let e = date_event("h", &dates, &days, 7).unwrap().unwrap();
    // 12-25 is not a row; 12-28 and 01-01 are forecast days 1 and 5 (indices 4 and 8).
    assert_eq!(e.start, 2);
    assert_eq!(e.repeat, Repeat::Custom { starts: vec![4, 8] });
    let weeks = series(
        &["2024-12-02", "2024-12-09", "2024-12-16"],
        Frequency::Weekly,
    );
    let e = date_event("h", &dates, &weeks, 2).unwrap().unwrap();
    assert_eq!((e.start, e.repeat), (3, Repeat::Custom { starts: vec![4] }));
    assert!(
        date_event("h", &["1990-01-01".into()], &weeks, 2)
            .unwrap()
            .is_none()
    );
}

#[test]
fn forecast_cache_gives_the_same_results_and_ignores_other_seeds() {
    let dir = setup();
    let m = io::from_yaml_str(MODEL).unwrap();
    let opts = |seed: u64, forecasts| RunOptions {
        trials: Some(500),
        seed: Some(seed),
        base_dir: Some(dir.clone()),
        forecasts,
        ..Default::default()
    };
    let sha = |o: &RunOptions| run(&m, o).unwrap().receipt.outputs_sha256;
    let cache = eightball_sim::forecasting::ForecastCache::new(3);
    let fresh = sha(&opts(3, None));
    assert_eq!(sha(&opts(3, Some(&cache))), fresh);
    // Second run reuses the fits.
    assert_eq!(sha(&opts(3, Some(&cache))), fresh);
    assert_eq!(sha(&opts(4, Some(&cache))), sha(&opts(4, None)));
    assert_ne!(sha(&opts(4, None)), fresh);
}
