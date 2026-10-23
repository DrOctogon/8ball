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
    let dir = std::env::temp_dir().join(format!("8ball-fc-{}", std::process::id()));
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
