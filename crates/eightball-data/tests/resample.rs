//! Resampling and as-of joins against pandas (oracles/gen_resample.py).

use eightball_data::{Aggregation, Frequency, Series, as_of, infer_frequency, resample};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../oracles/fixtures/resample.json")).unwrap()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

fn numbers(v: &Value) -> Vec<Option<f64>> {
    v.as_array().unwrap().iter().map(Value::as_f64).collect()
}

fn dated(labels: Vec<String>, values: Vec<Option<f64>>) -> Series {
    Series {
        name: "x".into(),
        time: Some("date".into()),
        frequency: infer_frequency(&labels),
        labels,
        values,
    }
}

fn close(got: &[Option<f64>], want: &[Option<f64>], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        match (g, w) {
            (Some(g), Some(w)) => assert!(
                (g - w).abs() <= 1e-12 * w.abs().max(1.0),
                "{what}[{i}]: {g} vs pandas {w}"
            ),
            _ => assert_eq!(g, w, "{what}[{i}]"),
        }
    }
}

#[test]
fn resample_matches_pandas() {
    let f = fixture();
    let cases = f["resample"].as_array().unwrap();
    assert_eq!(cases.len(), 96);
    for c in cases {
        let input = &f["inputs"][c["input"].as_str().unwrap()];
        let s = dated(strings(&input["labels"]), numbers(&input["values"]));
        let to = match c["to"].as_str().unwrap() {
            "daily" => Frequency::Daily,
            "weekly" => Frequency::Weekly,
            "monthly" => Frequency::Monthly,
            "quarterly" => Frequency::Quarterly,
            _ => Frequency::Yearly,
        };
        let how = match c["how"].as_str().unwrap() {
            "sum" => Aggregation::Sum,
            "mean" => Aggregation::Mean,
            "first" => Aggregation::First,
            "last" => Aggregation::Last,
            "max" => Aggregation::Max,
            _ => Aggregation::Min,
        };
        let week_end = c["week_end"].as_u64().unwrap_or(6) as u32;
        let what = format!("{} {} {}", c["input"], c["rule"], c["how"]);
        let r = resample(&s, to, how, week_end).unwrap();
        assert_eq!(r.labels, strings(&c["labels"]), "{what}: labels");
        close(&r.values, &numbers(&c["values"]), &what);
        assert_eq!(r.frequency, to);
    }
}

#[test]
fn resample_refuses_upsampling_and_needs_dates() {
    let f = fixture();
    let input = &f["inputs"]["weekly"];
    let s = dated(strings(&input["labels"]), numbers(&input["values"]));
    let e = resample(&s, Frequency::Daily, Aggregation::Sum, 6).unwrap_err();
    assert!(
        e.to_string()
            .contains("cannot resample weekly data to daily"),
        "{e}"
    );
    let rows = dated(vec!["1".into(), "2".into()], vec![Some(1.0), Some(2.0)]);
    let e = resample(&rows, Frequency::Monthly, Aggregation::Sum, 6).unwrap_err();
    assert!(e.to_string().contains("not a date"), "{e}");
}

#[test]
fn as_of_matches_pandas_merge_asof() {
    let f = fixture();
    for c in f["as_of"].as_array().unwrap() {
        let s = dated(strings(&c["labels"]), numbers(&c["values"]));
        let got = as_of(&s, &strings(&c["on"])).unwrap();
        close(&got, &numbers(&c["expected"]), c["name"].as_str().unwrap());
    }
}
