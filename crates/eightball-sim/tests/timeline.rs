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

/// Final-period trial values of a per-period output.
fn final_values(r: &eightball_sim::SimResult, name: &str) -> Vec<f64> {
    r.output(name).unwrap().values.clone()
}

fn mean_var(v: &[f64]) -> (f64, f64) {
    let n = v.len() as f64;
    let m = v.iter().sum::<f64>() / n;
    (
        m,
        v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0),
    )
}

#[test]
fn gbm_process_matches_its_analytic_moments() {
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: gbm\ntimeline: { periods: 12 }\ninputs: { g: 0.01 }\nassumptions:\n  price: { process: { type: gbm, start: 100, drift: g, volatility: 0.05 } }\nformulas:\n  log_price: LN(price)\noutputs:\n  price: {}\n  log_price: {}\n",
    )
    .unwrap();
    let r = run(&m, &opts(40_000)).unwrap();
    let (mean, _) = mean_var(&final_values(&r, "price"));
    let want = 100.0 * (0.12f64).exp();
    assert!((mean - want).abs() < 0.2, "E[x_12] {mean} vs {want}");
    // ln x_t ~ N(ln 100 + (μ − σ²/2)t, σ²t).
    let (lm, lv) = mean_var(&final_values(&r, "log_price"));
    assert!(
        (lm - (100f64.ln() + (0.01 - 0.00125) * 12.0)).abs() < 0.002,
        "{lm}"
    );
    assert!((lv - 0.0025 * 12.0).abs() < 0.0015, "{lv}");
    // Period 1 is one step from start; the fan widens.
    let p = r.output("price").unwrap().periods.as_ref().unwrap();
    assert!(
        (p[0].mean - 100.0 * (0.01f64).exp()).abs() < 0.1,
        "{}",
        p[0].mean
    );
    assert!(p[11].std > p[0].std * 3.0);
    // Deterministic for a seed.
    assert_eq!(
        run(&m, &opts(40_000)).unwrap().receipt.outputs_sha256,
        r.receipt.outputs_sha256
    );
}

#[test]
fn mean_reverting_process_matches_ornstein_uhlenbeck() {
    // θ = 5, κ = 0.3, σ = 0.4, x₀ = 1: E[x_t] = 5 − 4e^(−0.3t), Var = 0.16(1 − e^(−0.6t))/0.6.
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: ou\ntimeline: { periods: 6 }\nassumptions:\n  rate: { process: { type: mean_reverting, start: 1, mean: 5, speed: 0.3, volatility: 0.4 } }\noutputs:\n  rate: {}\n",
    )
    .unwrap();
    let r = run(&m, &opts(40_000)).unwrap();
    let p = r.output("rate").unwrap().periods.as_ref().unwrap();
    for (i, s) in p.iter().enumerate() {
        let t = (i + 1) as f64;
        let mean = 5.0 - 4.0 * (-0.3 * t).exp();
        let sd = (0.16 * (1.0 - (-0.6 * t).exp()) / 0.6).sqrt();
        assert!(
            (s.mean - mean).abs() < 0.01,
            "t {t}: mean {} vs {mean}",
            s.mean
        );
        assert!((s.std - sd).abs() < 0.01, "t {t}: sd {} vs {sd}", s.std);
    }
    // A large speed is still stable (exact transition): the path sits at the mean.
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: ou\ntimeline: { periods: 3 }\nassumptions:\n  rate: { process: { type: mean_reverting, start: 1, mean: 5, speed: 40, volatility: 0.4 } }\noutputs:\n  rate: {}\n",
    )
    .unwrap();
    let (mean, var) = mean_var(&final_values(&run(&m, &opts(20_000)).unwrap(), "rate"));
    assert!(
        (mean - 5.0).abs() < 0.01 && (var - 0.16 / 80.0).abs() < 0.0003,
        "{mean} {var}"
    );
}

#[test]
fn jump_diffusion_process_matches_merton_moments() {
    // Per period: log return variance σ² + λ(μJ² + σJ²) = 0.0025 + 0.2(0.04 + 0.01) = 0.0125.
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: jd\ntimeline: { periods: 10 }\nassumptions:\n  s: { process: { type: jump_diffusion, start: 50, drift: 0.005, volatility: 0.05, jump_rate: 0.2, jump_mean: -0.2, jump_sd: 0.1 } }\nformulas:\n  r: LN(s / PREV(s, 50))\n  logs: LN(s)\noutputs:\n  s: {}\n  r: {}\n  logs: {}\n",
    )
    .unwrap();
    let r = run(&m, &opts(80_000)).unwrap();
    let (mean, _) = mean_var(&final_values(&r, "s"));
    let want = 50.0 * (0.05f64).exp();
    assert!((mean - want).abs() < 0.25, "E[s_10] {mean} vs {want}");
    let (_, rv) = mean_var(&final_values(&r, "r"));
    assert!((rv - 0.0125).abs() < 0.0006, "per-period log variance {rv}");
    let (_, lv) = mean_var(&final_values(&r, "logs"));
    assert!((lv - 0.125).abs() < 0.005, "10-period log variance {lv}");
    // Jumps are downward: returns are left-skewed.
    let s = r.output("r").unwrap().summary.as_ref().unwrap();
    assert!(s.skewness < -0.5, "skew {}", s.skewness);
}

#[test]
fn process_parameters_may_be_expressions_and_decisions() {
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: e\ntimeline: { periods: 4 }\ninputs: { annual_vol: 0.2 }\nassumptions:\n  p: { process: { type: gbm, start: 10, drift: 0, volatility: annual_vol / SQRT(4) } }\nformulas:\n  logs: LN(p)\noutputs:\n  logs: {}\n",
    )
    .unwrap();
    let (_, v) = mean_var(&final_values(&run(&m, &opts(40_000)).unwrap(), "logs"));
    assert!(
        (v - 0.04).abs() < 0.002,
        "four quarters of 0.1 volatility: {v}"
    );
}

#[test]
fn invalid_process_parameters_from_expressions_give_nan_trials() {
    // Validation refuses these as literals; as expressions they must not run as valid paths.
    for (process, why) in [
        (
            "{ type: mean_reverting, start: 1, mean: 5, speed: k - 1, volatility: 0.4 }",
            "speed <= 0",
        ),
        (
            "{ type: gbm, start: k - 1, drift: 0, volatility: 0.1 }",
            "start <= 0",
        ),
        (
            "{ type: gbm, start: 10, drift: 0, volatility: k - 1.1 }",
            "volatility < 0",
        ),
    ] {
        let m = io::from_yaml_str(&format!(
            "schema: 8ball/v0\nname: e\ntimeline: {{ periods: 3 }}\ninputs: {{ k: 0.5 }}\nassumptions:\n  p: {{ process: {process} }}\noutputs:\n  p: {{}}\n"
        ))
        .unwrap();
        let r = run(&m, &opts(200)).unwrap();
        assert!(
            r.warnings.iter().any(|w| w.contains("NaN")),
            "{why}: {:?}",
            r.warnings
        );
    }
}

#[test]
fn jump_counts_stay_finite_for_large_per_period_rates() {
    // e^-800 underflows; the normal approximation keeps E[log return] = drift.
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: j\ntimeline: { periods: 1 }\nassumptions:\n  s: { process: { type: jump_diffusion, start: 1, drift: 0.01, volatility: 0.01, jump_rate: rate, jump_mean: 0.0001, jump_sd: 0.0001 } }\ninputs: { rate: 800 }\nformulas:\n  logs: LN(s)\noutputs:\n  logs: {}\n",
    )
    .unwrap();
    let (mean, _) = mean_var(&final_values(&run(&m, &opts(20_000)).unwrap(), "logs"));
    // E[log s] = drift − σ²/2 − λk + λμJ, with k = e^(μJ+σJ²/2) − 1.
    let k = (0.0001f64 + 0.5e-8).exp() - 1.0;
    let want = 0.01 - 0.00005 - 800.0 * k + 800.0 * 0.0001;
    assert!((mean - want).abs() < 1e-3, "{mean} vs {want}");
}

const TWO_ASSETS: &str = "schema: 8ball/v0\nname: two\nsettings: { sampling: latin_hypercube }\ntimeline: { periods: 12 }\nassumptions:\n  a: { process: { type: gbm, start: 100, drift: 0.01, volatility: 0.05 } }\n  b: { process: { type: jump_diffusion, start: 100, drift: 0.01, volatility: 0.08, jump_rate: 0.05, jump_mean: -0.1, jump_sd: 0.05 } }\nformulas:\n  ra: LN(a / PREV(a, 100))\n  rb: LN(b / PREV(b, 100))\n  ra_before: PREV(ra, 0)\n  rb_before: PREV(rb, 0)\noutputs:\n  ra: {}\n  rb: {}\n  ra_before: {}\n  rb_before: {}\n";

#[test]
fn correlated_process_shocks_move_together_within_each_period_only() {
    use eightball_sim::analysis::spearman;
    for method in ["gaussian_copula", "iman_conover"] {
        let m = io::from_yaml_str(&format!(
            "{TWO_ASSETS}correlations: {{ method: {method}, pairs: [[a, b, 0.8]] }}\n"
        ))
        .unwrap();
        let r = run(&m, &opts(40_000)).unwrap();
        let v = |n: &str| final_values(&r, n);
        let now = spearman(&v("ra"), &v("rb"));
        let before = spearman(&v("ra_before"), &v("rb_before"));
        // Jumps are not correlated, so b's return correlation is a little below the shock's.
        assert!((now - 0.78).abs() < 0.04, "{method}: same-period {now}");
        assert!(
            (before - now).abs() < 0.03,
            "{method}: every period {before} vs {now}"
        );
        for (x, y) in [
            ("ra", "ra_before"),
            ("ra", "rb_before"),
            ("rb", "ra_before"),
        ] {
            let c = spearman(&v(x), &v(y));
            assert!(c.abs() < 0.03, "{method}: {x} vs {y} across periods {c}");
        }
    }
}

#[test]
fn correlated_per_period_draws_and_one_draw_groups_coexist() {
    use eightball_sim::analysis::spearman;
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: mix\ntimeline: { periods: 4 }\nassumptions:\n  x: { dist: { type: normal, mean: 0, sd: 1 }, per_period: true }\n  y: { dist: { type: uniform, min: 0, max: 1 }, per_period: true }\n  u: { dist: { type: normal, mean: 0, sd: 1 } }\n  w: { dist: { type: normal, mean: 0, sd: 1 } }\nformulas:\n  fx: x * 1\n  fy: y * 1\n  fu: u + 0 * PERIOD()\n  fw: w + 0 * PERIOD()\noutputs:\n  fx: {}\n  fy: {}\n  fu: {}\n  fw: {}\ncorrelations:\n  method: gaussian_copula\n  pairs: [[x, y, -0.6], [u, w, 0.5]]\n",
    )
    .unwrap();
    let r = run(&m, &opts(40_000)).unwrap();
    let v = |n: &str| final_values(&r, n);
    let xy = spearman(&v("fx"), &v("fy"));
    let uw = spearman(&v("fu"), &v("fw"));
    assert!((xy + 0.6).abs() < 0.03, "per-period pair {xy}");
    assert!((uw - 0.5).abs() < 0.03, "one-draw pair {uw}");
    assert!(spearman(&v("fx"), &v("fu")).abs() < 0.03);

    // Mixing kinds is refused with a clear reason.
    let bad = io::from_yaml_str(
        "schema: 8ball/v0\nname: bad\ntimeline: { periods: 4 }\nassumptions:\n  x: { dist: { type: normal, mean: 0, sd: 1 }, per_period: true }\n  u: { dist: { type: normal, mean: 0, sd: 1 } }\nformulas:\n  f: x + u\noutputs:\n  f: {}\ncorrelations:\n  pairs: [[x, u, 0.5]]\n",
    )
    .unwrap();
    match run(&bad, &opts(100)) {
        Err(SimError::Unsupported(msg)) => assert!(
            msg.contains("'x' is per-period and 'u' is drawn once per trial"),
            "{msg}"
        ),
        other => panic!(
            "expected an error, got {:?}",
            other.map(|r| r.receipt.trials_run)
        ),
    }
}

#[test]
fn conditional_aggregates_over_per_period_rows() {
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: t\ntimeline: { periods: 5, start: 2027 }\ninputs:\n  flags: [1, 0, 1, 0, 1]\nformulas:\n  year: 2026 + PERIOD()\n  cash: 100 * PERIOD()\n  late: SUMIFS(cash, year, \">=2029\")\n  flagged: SUMIFS(cash, flags, 1)\n  count: COUNTIFS(year, \"<>2028\", flags, 0)\noutputs:\n  late: {}\n  flagged: {}\n  count: {}\n",
    )
    .unwrap();
    let r = run(&m, &opts(3)).unwrap();
    let mean = |n: &str| r.output(n).unwrap().summary.as_ref().unwrap().mean;
    assert_eq!(mean("late"), 300.0 + 400.0 + 500.0);
    assert_eq!(mean("flagged"), 100.0 + 300.0 + 500.0);
    assert_eq!(mean("count"), 1.0);
}
