//! Frequency alignment in model forecasts: `resample:` on data entries, as-of joins of
//! regressors from other data entries, and the W010/W011 warnings.

use std::path::{Path, PathBuf};

use eightball_data::{Frequency, Series};
use eightball_model::{Model, io};
use eightball_sim::forecasting::{align_regressor, alignment_warnings, run_forecasts};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("8ball-align-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write(dir: &Path, file: &str, body: String) {
    std::fs::write(dir.join(file), body).unwrap();
}

fn model(data: &str, forecast: &str) -> Model {
    io::from_yaml_str(&format!(
        "schema: 8ball/v0\nname: align\ndata:\n{data}forecasts:\n  fc: {forecast}\n\
         assumptions:\n  next: {{ from_forecast: {{ forecast: fc, aggregate: sum }} }}\noutputs:\n  next: {{}}\n"
    ))
    .unwrap()
}

fn paths(m: &Model, dir: &Path) -> Vec<Vec<f64>> {
    let errors: Vec<_> = eightball_model::validate(m)
        .into_iter()
        .filter(|d| d.severity == eightball_model::Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    run_forecasts(m, Some(dir), 11)
        .unwrap()
        .remove("fc")
        .unwrap()
        .paths
}

fn days_in(y: i32, m: u32) -> u32 {
    match m {
        2 if y % 4 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[test]
fn resampled_daily_data_forecasts_like_the_monthly_file() {
    let d = dir("resample");
    let (mut daily, mut monthly) = (String::from("date,units\n"), String::from("month,units\n"));
    for (k, (y, m)) in (2021..2024)
        .flat_map(|y| (1..=12).map(move |m| (y, m)))
        .enumerate()
    {
        let mut total = 0;
        for day in 1..=days_in(y, m) {
            let v = 50 + (k as i64 % 12) * 3 + i64::from(day % 7);
            total += v;
            daily.push_str(&format!("{y}-{m:02}-{day:02},{v}\n"));
        }
        monthly.push_str(&format!("{y}-{m:02}-01,{total}\n"));
    }
    write(&d, "daily.csv", daily);
    write(&d, "monthly.csv", monthly);
    let fc = "{ series: sales, horizon: 6, methods: [holt_winters_additive, single_exponential_smoothing] }";
    let resampled = model(
        "  sales: { source: daily.csv, time: date, value: units, resample: { to: monthly, how: sum } }\n",
        fc,
    );
    let file = model(
        "  sales: { source: monthly.csv, time: month, value: units }\n",
        fc,
    );
    assert_eq!(paths(&resampled, &d), paths(&file, &d));
}

#[test]
fn regressor_from_another_entry_is_joined_by_date() {
    let d = dir("asof");
    let x = |i: i32| 10.0 + f64::from(i % 5) + f64::from(i) * 0.5;
    let month = |i: i32| format!("{}-{:02}-01", 2020 + i.div_euclid(12), i.rem_euclid(12) + 1);
    // Sales 2020-01 … 2022-12; the price file runs 2019-07 … 2023-06 (more rows, other dates).
    let mut same = String::from("month,sales,price\n");
    for i in 0..36 {
        let y = 100.0 + 3.0 * x(i) + f64::from((i * 7) % 4);
        same.push_str(&format!("{},{y},{}\n", month(i), x(i)));
    }
    let mut price = String::from("date,price\n");
    for i in -6..42 {
        price.push_str(&format!("{},{}\n", month(i), x(i)));
    }
    write(&d, "same.csv", same);
    write(&d, "price.csv", price);
    let fc = "{ series: sales, horizon: 3, methods: [multiple_linear_regression], regressors: [{ series: price }] }";
    let joined = model(
        "  sales: { source: same.csv, time: month, value: sales }\n  price: { source: price.csv, time: date, value: price }\n",
        fc,
    );
    let one_file = model(
        "  sales: { source: same.csv, time: month, value: sales }\n  price: { source: same.csv, time: month, value: price }\n",
        fc,
    );
    assert_eq!(paths(&joined, &d), paths(&one_file, &d));
    assert!(alignment_warnings(&joined, Some(&d)).is_empty());
}

#[test]
fn regression_arima_model_forecast_honours_the_fixed_order() {
    let d = dir("regarima");
    let mut csv = String::from("month,sales,price\n");
    let mut u = 0.0;
    for i in 0..48 {
        u = 0.7 * u + f64::from((i * 37) % 11) - 5.0;
        let price = 10.0 + f64::from((i * 5) % 7);
        csv.push_str(&format!(
            "{}-{:02}-01,{},{price}\n",
            2020 + i / 12,
            i % 12 + 1,
            300.0 - 8.0 * price + u
        ));
    }
    write(&d, "s.csv", csv);
    let m = model(
        "  sales: { source: s.csv, time: month, value: sales }\n  price: { source: s.csv, time: month, value: price }\n",
        "{ series: sales, horizon: 3, methods: [regression_arima], arima: { order: [1, 0, 0], constant: true }, regressors: [{ series: price }] }",
    );
    assert!(paths(&m, &d).iter().all(|p| p.len() == 3));
    let run = run_forecasts(&m, Some(&d), 11)
        .unwrap()
        .remove("fc")
        .unwrap();
    assert!(
        run.summary.method.contains("ARIMA(1,0,0) errors"),
        "{}",
        run.summary.method
    );
}

fn dated(labels: &[&str], values: &[f64]) -> Series {
    Series {
        name: "x".into(),
        time: Some("date".into()),
        labels: labels.iter().map(|s| s.to_string()).collect(),
        values: values.iter().copied().map(Some).collect(),
        frequency: eightball_data::infer_frequency(
            &labels.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        ),
    }
}

#[test]
fn known_future_regressor_rows_stay_after_the_series() {
    let series = dated(
        &["2024-01-01", "2024-02-01", "2024-03-01", "2024-04-01"],
        &[1.0, 2.0, 3.0, 4.0],
    );
    assert_eq!(series.frequency, Frequency::Monthly);
    // Mid-month prices, known two months past the series.
    let price = dated(
        &[
            "2023-12-15",
            "2024-01-15",
            "2024-02-15",
            "2024-03-15",
            "2024-04-15",
            "2024-05-15",
            "2024-06-15",
        ],
        &[9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0],
    );
    let joined = |future| align_regressor(&series, price.clone(), future, 12).unwrap();
    // Each month takes the price in force on its first day. Future months run up to the last
    // price row (06-15): May and June, not July.
    assert_eq!(joined(true), [9.0, 10.0, 11.0, 12.0, 13.0, 14.0].map(Some));
    assert_eq!(joined(false), [9.0, 10.0, 11.0, 12.0].map(Some));
    // Same labels, or no dates: the rows as they are.
    let same = dated(&["2024-01-01", "2024-02-01"], &[7.0, 8.0]);
    let two = dated(&["2024-01-01", "2024-02-01"], &[1.0, 2.0]);
    assert_eq!(
        align_regressor(&two, same, true, 12).unwrap(),
        [7.0, 8.0].map(Some)
    );
    let mut rows = dated(
        &["2024-01-01", "2024-02-01", "2024-03-01"],
        &[5.0, 6.0, 7.0],
    );
    rows.time = None;
    assert_eq!(
        align_regressor(&series, rows, false, 12).unwrap(),
        [5.0, 6.0, 7.0].map(Some)
    );
}

#[test]
fn mixed_units_adjustment_and_coarser_regressors_warn() {
    let d = dir("warn");
    let mut weekly = String::from("week,sales\n");
    // Weekly (Sunday) sales over 2024 and monthly CPI.
    let sunday = eightball_data::parse_date("2024-01-07").unwrap();
    for i in 0..52 {
        let days = sunday + 7 * i;
        weekly.push_str(&format!(
            "{},{}\n",
            eightball_data::excel_serial_to_iso((days + 25_569) as f64),
            100 + i
        ));
    }
    let mut cpi = String::from("date,cpi\n");
    for m in 1..=12 {
        cpi.push_str(&format!("2024-{m:02}-01,{}\n", 300 + m));
    }
    write(&d, "weekly.csv", weekly);
    write(&d, "cpi.csv", cpi);
    let fc = "{ series: sales, horizon: 4, regressors: [{ series: cpi }] }";
    let m = model(
        "  sales: { source: weekly.csv, time: week, value: sales, units: dollars, adjustment: nsa }\n  cpi: { source: cpi.csv, time: date, value: cpi, units: index 1982-1984=100, adjustment: sa }\n",
        fc,
    );
    let codes: Vec<_> = alignment_warnings(&m, Some(&d))
        .into_iter()
        .map(|w| (w.code, w.path, w.message))
        .collect();
    assert_eq!(codes.len(), 3, "{codes:?}");
    assert!(
        codes
            .iter()
            .all(|c| c.1 == "forecasts.fc.regressors[0].series")
    );
    assert_eq!(codes[0].0, "W010");
    assert!(codes[0].2.contains("index 1982-1984=100"), "{}", codes[0].2);
    assert_eq!(codes[1].0, "W010");
    assert!(codes[1].2.contains("seasonally adjusted"), "{}", codes[1].2);
    assert_eq!(codes[2].0, "W011");
    assert!(
        codes[2].2.contains("'cpi' is monthly and 'sales' weekly"),
        "{}",
        codes[2].2
    );
    // Resampling the series to months removes the forward-fill warning.
    let m = model(
        "  sales: { source: weekly.csv, time: week, value: sales, resample: { to: monthly, how: sum } }\n  cpi: { source: cpi.csv, time: date, value: cpi }\n",
        fc,
    );
    assert!(alignment_warnings(&m, Some(&d)).is_empty());
}

#[test]
fn same_row_count_with_other_dates_pairs_in_order_and_warns() {
    // Month-end regressor dates against month-start series dates: before v3 these were paired
    // row by row, and they still are (a date join would shift every value by one month).
    let series = dated(
        &["2024-01-01", "2024-02-01", "2024-03-01"],
        &[1.0, 2.0, 3.0],
    );
    let month_end = dated(
        &["2024-01-31", "2024-02-29", "2024-03-31"],
        &[5.0, 6.0, 7.0],
    );
    assert_eq!(
        align_regressor(&series, month_end, false, 12).unwrap(),
        [5.0, 6.0, 7.0].map(Some)
    );
    let d = dir("rowcount");
    write(
        &d,
        "s.csv",
        "month,sales\n2024-01-01,1\n2024-02-01,2\n2024-03-01,3\n".into(),
    );
    write(
        &d,
        "p.csv",
        "date,price\n2024-01-31,5\n2024-02-29,6\n2024-03-31,7\n".into(),
    );
    let m = model(
        "  sales: { source: s.csv, time: month, value: sales }\n  price: { source: p.csv, time: date, value: price }\n",
        "{ series: sales, horizon: 1, methods: [multiple_linear_regression], regressors: [{ series: price }] }",
    );
    let w = alignment_warnings(&m, Some(&d));
    assert!(w.iter().any(|x| x.code == "W012"), "{w:?}");
}
