//! Tail risk vs empyrical (oracles/fixtures/risk.json).

use eightball_stats::{max_drawdown, sort_finite, tail_risk};
use serde_json::Value;

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracles/fixtures/risk.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

#[test]
fn tail_risk_matches_empyrical() {
    let f = fixture();
    let cases = f["tail"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    for c in cases {
        let mut x = floats(&f["samples"][c["sample"].as_str().unwrap()]);
        sort_finite(&mut x);
        let conf = c["confidence"].as_f64().unwrap();
        for (tail, upper) in [("lower", false), ("upper", true)] {
            let (var, cvar) = tail_risk(&x, conf, upper);
            for (what, got, want) in [
                ("var", var, c[tail]["var"].as_f64().unwrap()),
                ("cvar", cvar, c[tail]["cvar"].as_f64().unwrap()),
            ] {
                assert!(
                    (got - want).abs() <= 1e-12 * want.abs().max(1.0),
                    "{} {conf} {tail} {what}: got {got}, want {want}",
                    c["sample"]
                );
            }
        }
    }
}

#[test]
fn tail_risk_edge_cases() {
    let (var, cvar) = tail_risk(&[], 0.95, false);
    assert!(var.is_nan() && cvar.is_nan());
    // 0..=100: P5 is exactly 5; the lower tail is the six worst values 0..=5.
    let x: Vec<f64> = (0..=100).map(f64::from).collect();
    let close = |got: (f64, f64), want: (f64, f64)| {
        assert!(
            (got.0 - want.0).abs() < 1e-12 && (got.1 - want.1).abs() < 1e-12,
            "{got:?}"
        );
    };
    close(tail_risk(&x, 0.95, false), (5.0, 2.5));
    close(tail_risk(&x, 0.95, true), (95.0, 97.5));
    // CVaR is never on the good side of VaR.
    let (v, c) = tail_risk(&x, 0.9, false);
    assert!(c <= v);
}

#[test]
fn max_drawdown_matches_numpy() {
    let f = fixture();
    let cases = f["drawdown"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
    for c in cases {
        let (got, want) = (
            max_drawdown(&floats(&c["path"])),
            c["max_drawdown"].as_f64().unwrap(),
        );
        assert!(
            (got - want).abs() <= 1e-12,
            "{}: got {got}, want {want}",
            c["path"]
        );
    }
}

#[test]
fn max_drawdown_edge_cases() {
    assert_eq!(max_drawdown(&[1.0, 2.0, 3.0]), 0.0, "never falls");
    assert_eq!(
        max_drawdown(&[5.0, 9.0, 2.0, 7.0, -4.0, 3.0]),
        13.0,
        "9 down to -4"
    );
    assert_eq!(max_drawdown(&[7.0]), 0.0);
    assert!(max_drawdown(&[]).is_nan());
    assert!(
        max_drawdown(&[1.0, f64::NAN, 0.0]).is_nan(),
        "undefined paths are excluded later"
    );
}
