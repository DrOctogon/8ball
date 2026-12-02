use eightball_model::io;
use eightball_sim::{RunOptions, SimError, run};

fn opts(trials: u64) -> RunOptions<'static> {
    RunOptions {
        trials: Some(trials),
        seed: Some(11),
        ..Default::default()
    }
}

#[test]
fn deterministic_growth_and_npv() {
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: dcf\ntimeline: { periods: 5, start: 2027 }\nformulas:\n  revenue: PREV(revenue, 100) * 1.1\n  counter: PREV(counter, 0) + PERIOD()\n  npv: NPV(0.1, revenue)\n  total: SUM(revenue)\noutputs:\n  revenue: {}\n  counter: {}\n  npv: {}\n  total: {}\n",
    )
    .unwrap();
    let r = run(&m, &opts(10)).unwrap();
    let mean = |n: &str| r.output(n).unwrap().summary.as_ref().unwrap().mean;
    // revenue_t = 100·1.1^t → NPV at 10% = 5 × 100 exactly.
    assert!((mean("npv") - 500.0).abs() < 1e-9, "{}", mean("npv"));
    assert!((mean("total") - (110.0 + 121.0 + 133.1 + 146.41 + 161.051)).abs() < 1e-9);
    assert!(
        (mean("revenue") - 161.051).abs() < 1e-9,
        "headline = final period"
    );
    assert_eq!(mean("counter"), 15.0);
    let periods = r.output("revenue").unwrap().periods.as_ref().unwrap();
    let labels: Vec<&str> = periods.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(labels, ["2027", "2028", "2029", "2030", "2031"]);
    assert!((periods[0].mean - 110.0).abs() < 1e-9);
    assert!(r.output("npv").unwrap().periods.is_none());
}

#[test]
fn per_period_draws_are_independent_and_single_draws_are_shared() {
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: t\ntimeline: { periods: 10 }\nassumptions:\n  fresh: { dist: { type: normal, mean: 0, sd: 1 }, per_period: true }\n  once: { dist: { type: normal, mean: 0, sd: 1 } }\nformulas:\n  f: fresh * 1\n  o: once + 0 * PERIOD()\n  sum_fresh: SUM(f)\n  sum_once: SUM(o)\noutputs:\n  sum_fresh: {}\n  sum_once: {}\n",
    )
    .unwrap();
    let r = run(&m, &opts(40_000)).unwrap();
    let sd = |n: &str| r.output(n).unwrap().summary.as_ref().unwrap().std;
    assert!(
        (sd("sum_fresh") - 10f64.sqrt()).abs() < 0.05,
        "{}",
        sd("sum_fresh")
    );
    assert!((sd("sum_once") - 10.0).abs() < 0.15, "{}", sd("sum_once"));
}

#[test]
fn random_walk_spreads_like_sqrt_t() {
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: walk\ntimeline: { periods: 12, labels: [Jan, Feb, Mar, Apr, May, Jun, Jul, Aug, Sep, Oct, Nov, Dec] }\nassumptions:\n  shock: { dist: { type: normal, mean: 0, sd: 1 }, per_period: true }\nformulas:\n  price: PREV(price, 100) + shock\noutputs:\n  price: {}\n",
    )
    .unwrap();
    let r = run(&m, &opts(40_000)).unwrap();
    let periods = r.outputs[0].periods.as_ref().unwrap();
    assert_eq!(periods[11].label, "Dec");
    for (t, p) in periods.iter().enumerate() {
        let want = ((t + 1) as f64).sqrt();
        assert!(
            (p.std - want).abs() < 0.05 * want,
            "period {t}: sd {} vs {want}",
            p.std
        );
        assert!((p.mean - 100.0).abs() < 0.1);
    }
    // Deterministic and block-independent like scalar models.
    let short = run(&m, &opts(5_000)).unwrap();
    assert_eq!(&r.outputs[0].values[..5_000], &short.outputs[0].values[..]);
}

#[test]
fn timeline_errors() {
    let code = |yaml: &str| match run(&io::from_yaml_str(yaml).unwrap(), &opts(10)) {
        Err(SimError::Invalid(d)) => d[0].code.to_string(),
        Err(SimError::Unsupported(m)) => format!("unsupported: {m}"),
        Ok(_) => "ok".into(),
    };
    // A per-period formula aggregating its own row needs future periods.
    assert_eq!(
        code(
            "schema: 8ball/v0\nname: t\ntimeline: { periods: 3 }\nformulas:\n  r: PREV(r, 1) * 2\n  share: r / SUM(r)\noutputs: { share: {} }\n"
        ),
        "E025"
    );
    assert_eq!(
        code("schema: 8ball/v0\nname: t\nformulas:\n  r: PREV(r, 1) * 2\noutputs: { r: {} }\n"),
        "E025"
    );
    assert_eq!(
        code(
            "schema: 8ball/v0\nname: t\nassumptions:\n  a: { dist: { type: normal, mean: 0, sd: 1 }, per_period: true }\noutputs: { a: {} }\n"
        ),
        "E014"
    );
    assert!(code("schema: 8ball/v0\nname: t\ntimeline: { periods: 3 }\nassumptions:\n  a: { dist: { type: normal, mean: 0, sd: 1 }, per_period: true }\n  b: { dist: { type: normal, mean: 0, sd: 1 } }\ncorrelations: { pairs: [[a, b, 0.5]] }\noutputs: { b: {} }\n").starts_with("unsupported"));
}

#[test]
fn max_drawdown_is_reported_for_per_period_outputs_that_declare_risk() {
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: dd\ntimeline: { periods: 5 }\nassumptions:\n  shock: { dist: { type: normal, mean: 0, sd: 1 }, per_period: true }\nformulas:\n  hill: 10 - (PERIOD() - 3) ^ 2\n  rising: PREV(rising, 100) * 1.1\n  walk: PREV(walk, 100) + shock\n  quiet: PREV(quiet, 100) + shock\n  total: SUM(walk)\noutputs:\n  hill: { risk: {} }\n  rising: { risk: {} }\n  walk: { risk: {} }\n  quiet: {}\n  total: { risk: {} }\n",
    )
    .unwrap();
    let r = run(&m, &opts(20_000)).unwrap();
    let dd = |n: &str| {
        r.output(n)
            .unwrap()
            .risk
            .as_ref()
            .unwrap()
            .max_drawdown
            .clone()
    };
    // hill = 6, 9, 10, 9, 6: peak 10, then down to 6, in every trial.
    let hill = dd("hill").unwrap();
    assert_eq!(
        (hill.mean, hill.p50, hill.p95, hill.p99),
        (4.0, 4.0, 4.0, 4.0)
    );
    let rising = dd("rising").unwrap();
    assert_eq!((rising.mean, rising.p99), (0.0, 0.0), "never falls");
    let walk = dd("walk").unwrap();
    assert!(
        walk.mean > 0.5 && 0.0 <= walk.p50 && walk.p50 < walk.p95 && walk.p95 < walk.p99,
        "{walk:?}"
    );
    assert!(
        walk.p99 < 8.0,
        "four unit shocks cannot plausibly fall this far: {walk:?}"
    );
    // Scalar outputs have no path; outputs without risk are unchanged.
    assert!(dd("total").is_none());
    assert!(r.output("quiet").unwrap().risk.is_none());
    let json = serde_json::to_value(&r).unwrap();
    let total = json["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "total")
        .unwrap();
    assert!(total["risk"].get("max_drawdown").is_none());
}
