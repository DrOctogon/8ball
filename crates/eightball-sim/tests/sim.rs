use std::sync::atomic::AtomicBool;

use eightball_model::{Model, Sampling, io};
use eightball_sim::{RunOptions, SimError, StopReason, analysis::spearman, run};

fn futura() -> Model {
    io::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/futura-apartments.8ball.yaml"
    )))
    .unwrap()
}

fn model(yaml: &str) -> Model {
    io::from_yaml_str(yaml).unwrap()
}

fn opts(trials: u64, seed: u64) -> RunOptions<'static> {
    RunOptions {
        trials: Some(trials),
        seed: Some(seed),
        ..Default::default()
    }
}

#[test]
fn futura_apartments_matches_the_tutorial() {
    // Tutorial 1: ~90% chance of profit; most likely $2,000–$4,000; range roughly −$2,000 … +$7,000.
    let r = run(&futura(), &opts(100_000, 999)).unwrap();
    let p = r.output("profit").unwrap();
    let c = p.certainty.as_ref().unwrap().certainty;
    assert!((c - 0.909).abs() < 0.005, "P(profit >= 0) = {c}");
    let s = p.summary.as_ref().unwrap();
    assert!((s.mean - 2500.0).abs() < 25.0, "mean {}", s.mean);
    assert!((s.std - 1871.0).abs() < 25.0, "std {}", s.std);
    // Sensitivity: occupancy dominates and is positive; costs are negative.
    let sens = &p.sensitivity;
    assert_eq!(sens[0].assumption, "units_rented");
    assert!(sens[0].contribution_to_variance > 0.6);
    assert!(sens[1].contribution_to_variance < -0.2);
    assert_eq!(r.receipt.trials_run, 100_000);
    assert_eq!(r.receipt.stop_reason, StopReason::TrialsReached);
}

#[test]
fn results_are_reproducible_and_independent_of_thread_count() {
    let m = futura();
    let a = run(&m, &opts(50_000, 7)).unwrap();
    let single = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    let b = single.install(|| run(&m, &opts(50_000, 7))).unwrap();
    assert_eq!(a.receipt.outputs_sha256, b.receipt.outputs_sha256);
    assert_eq!(a.outputs[0].values, b.outputs[0].values);
    let c = run(&m, &opts(50_000, 8)).unwrap();
    assert_ne!(a.receipt.outputs_sha256, c.receipt.outputs_sha256);
    // A prefix of a longer run equals a shorter run (draws depend only on trial index).
    let d = run(&m, &opts(10_000, 7)).unwrap();
    assert_eq!(&a.outputs[0].values[..10_000], &d.outputs[0].values[..]);
}

#[test]
fn stratified_sampling_reduces_error() {
    let m = model(
        "schema: 8ball/v0\nname: t\nassumptions:\n  x: { dist: { type: lognormal, mean: 10, sd: 4 } }\noutputs: { x: {} }\n",
    );
    let err = |s: Sampling| -> f64 {
        (0..20)
            .map(|seed| {
                let o = RunOptions {
                    trials: Some(2000),
                    seed: Some(seed),
                    sampling: Some(s),
                    ..Default::default()
                };
                (run(&m, &o).unwrap().outputs[0]
                    .summary
                    .as_ref()
                    .unwrap()
                    .mean
                    - 10.0)
                    .abs()
            })
            .sum::<f64>()
    };
    let (mc, lhs, sobol) = (
        err(Sampling::MonteCarlo),
        err(Sampling::LatinHypercube),
        err(Sampling::Sobol),
    );
    assert!(
        lhs < mc / 3.0 && sobol < mc / 3.0,
        "mc {mc} lhs {lhs} sobol {sobol}"
    );
}

#[test]
fn correlation_methods_hit_the_target_rank_correlation() {
    for method in ["iman_conover", "gaussian_copula", "t_copula"] {
        for sampling in ["monte_carlo", "latin_hypercube"] {
            let m = model(&format!(
                "schema: 8ball/v0\nname: t\nsettings: {{ sampling: {sampling} }}\nassumptions:\n  a: {{ dist: {{ type: normal, mean: 0, sd: 1 }} }}\n  b: {{ dist: {{ type: gamma, shape: 2, scale: 1 }} }}\n  c: {{ dist: {{ type: uniform, min: 0, max: 1 }} }}\ncorrelations:\n  method: {method}\n  pairs:\n    - [a, b, 0.8]\n    - [a, c, -0.4]\nformulas:\n  s: a + b + c\noutputs: {{ s: {{}} }}\n"
            ));
            let r = run(&m, &opts(40_000, 3)).unwrap();
            let v = |n: &str| {
                r.assumptions
                    .iter()
                    .find(|a| a.name == n)
                    .unwrap()
                    .values
                    .clone()
            };
            let (ab, ac, bc) = (
                spearman(&v("a"), &v("b")),
                spearman(&v("a"), &v("c")),
                spearman(&v("b"), &v("c")),
            );
            assert!((ab - 0.8).abs() < 0.03, "{method}/{sampling} ab {ab}");
            assert!((ac + 0.4).abs() < 0.03, "{method}/{sampling} ac {ac}");
            assert!(bc.abs() < 0.45, "{method}/{sampling} bc {bc}");
            // Marginals are preserved.
            let mean_c = v("c").iter().sum::<f64>() / 40_000.0;
            assert!(
                (mean_c - 0.5).abs() < 0.01,
                "{method}/{sampling} mean c {mean_c}"
            );
        }
    }
}

#[test]
fn clayton_copula_hits_the_rank_target_and_has_lower_tail_dependence() {
    // Bivariate Clayton θ = 2: Kendall τ = 0.5 and closed-form lower-tail λ = 2^(−1/θ).
    let rho = eightball_sim::correlate::clayton_spearman(2.0);
    assert!((rho - 0.6822).abs() < 2e-3, "spearman(θ=2) {rho}");
    let yaml = |method: &str| {
        format!(
            "schema: 8ball/v0\nname: t\nassumptions:\n  a: {{ dist: {{ type: uniform, min: 0, max: 1 }} }}\n  b: {{ dist: {{ type: uniform, min: 0, max: 1 }} }}\n  c: {{ dist: {{ type: normal, mean: 0, sd: 1 }} }}\ncorrelations:\n  method: {method}\n  pairs: [[a, b, 0.6], [a, c, 0.6], [b, c, 0.6]]\nformulas:\n  s: a + b + c\noutputs: {{ s: {{}} }}\n"
        )
    };
    let tail = |method: &str| {
        let r = run(&model(&yaml(method)), &opts(60_000, 9)).unwrap();
        let v = |n: &str| {
            r.assumptions
                .iter()
                .find(|a| a.name == n)
                .unwrap()
                .values
                .clone()
        };
        let (a, b) = (v("a"), v("b"));
        assert!((spearman(&a, &b) - 0.6).abs() < 0.03, "{method} ab");
        assert!((spearman(&a, &v("c")) - 0.6).abs() < 0.03, "{method} ac");
        assert!((a.iter().sum::<f64>() / a.len() as f64 - 0.5).abs() < 0.01);
        a.iter()
            .zip(&b)
            .filter(|(x, y)| **x < 0.02 && **y < 0.02)
            .count() as f64
            / a.iter().filter(|x| **x < 0.02).count() as f64
    };
    // P(B < q | A < q) at q = 2%: Clayton keeps lower-tail dependence, the Gaussian copula fades.
    let (clayton, gaussian) = (tail("clayton_copula"), tail("gaussian_copula"));
    assert!(
        clayton > 0.3 && clayton > 2.0 * gaussian,
        "clayton {clayton} gaussian {gaussian}"
    );
    let bad = model(&yaml("clayton_copula").replace("[b, c, 0.6]", "[b, c, 0.3]"));
    assert!(
        run(&bad, &opts(100, 1))
            .unwrap_err()
            .to_string()
            .contains("exchangeable")
    );
}

#[test]
fn inconsistent_correlations_are_repaired_with_a_warning() {
    let m = model(
        "schema: 8ball/v0\nname: t\nassumptions:\n  a: { dist: { type: normal, mean: 0, sd: 1 } }\n  b: { dist: { type: normal, mean: 0, sd: 1 } }\n  c: { dist: { type: normal, mean: 0, sd: 1 } }\ncorrelations:\n  pairs: [[a, b, 0.9], [b, c, 0.9], [a, c, -0.9]]\noutputs: { a: {} }\n",
    );
    let r = run(&m, &opts(5000, 1)).unwrap();
    assert!(r.warnings.iter().any(|w| w.contains("adjusted")));
}

#[test]
fn precision_control_stops_early() {
    let m = model(
        "schema: 8ball/v0\nname: t\nsettings:\n  trials: 1000000\n  seed: 5\n  precision:\n    targets:\n      - { output: x, stat: mean, relative_half_width: 0.01 }\nassumptions:\n  x: { dist: { type: normal, mean: 100, sd: 20 } }\noutputs: { x: {} }\n",
    );
    let r = run(&m, &RunOptions::default()).unwrap();
    assert_eq!(r.receipt.stop_reason, StopReason::PrecisionReached);
    // Needs n ≈ (1.96·20 / 1)² ≈ 1537 → stops at the 2,000-trial check.
    assert_eq!(r.receipt.trials_run, 2000);
}

#[test]
fn expression_parameters_vary_per_trial() {
    let m = model(
        "schema: 8ball/v0\nname: t\nassumptions:\n  base: { dist: { type: uniform, min: 0, max: 100 } }\n  noisy: { dist: { type: normal, mean: base * 2, sd: 0.001 } }\nformulas:\n  diff: noisy - 2 * base\noutputs: { diff: {} }\n",
    );
    let r = run(&m, &opts(5000, 2)).unwrap();
    let s = r.outputs[0].summary.as_ref().unwrap();
    assert!(s.mean.abs() < 1e-3 && s.std < 0.002, "{s:?}");
}

#[test]
fn process_capability_and_cancellation() {
    let m = model(
        "schema: 8ball/v0\nname: t\nassumptions:\n  t: { dist: { type: normal, mean: 90, sd: 3 } }\noutputs:\n  t: { spec: { usl: 96 } }\n",
    );
    let r = run(&m, &opts(100_000, 4)).unwrap();
    let c = r.outputs[0].capability.as_ref().unwrap();
    assert!((c.cpk.unwrap() - 2.0 / 3.0).abs() < 0.01, "{c:?}");
    assert!((c.p_above.unwrap() - 0.02275).abs() < 0.002);

    let cancel = AtomicBool::new(true);
    let o = RunOptions {
        trials: Some(1_000_000),
        seed: Some(1),
        cancel: Some(&cancel),
        ..Default::default()
    };
    let r = run(&m, &o).unwrap();
    assert_eq!(r.receipt.stop_reason, StopReason::Cancelled);
    assert!(r.receipt.trials_run < 1_000_000);
}

#[test]
fn errors_are_reported() {
    let bad = model("schema: 8ball/v0\nname: t\nformulas: { a: ghost }\noutputs: { a: {} }\n");
    assert!(matches!(run(&bad, &opts(10, 1)), Err(SimError::Invalid(d)) if d[0].code == "E021"));
    let fc = model(
        "schema: 8ball/v0\nname: t\ndata: { h: { source: x.csv, value: v } }\nforecasts: { f: { series: h, horizon: 3 } }\nassumptions: { a: { from_forecast: { forecast: f } } }\noutputs: { a: {} }\n",
    );
    assert!(
        matches!(run(&fc, &opts(10, 1)), Err(SimError::Unsupported(m)) if m.contains("cannot read"))
    );
}

#[test]
fn decisions_feed_formulas() {
    let m = model(
        "schema: 8ball/v0\nname: t\ndecisions:\n  price: { type: continuous, min: 1, max: 9 }\nformulas:\n  rev: price * 10\noutputs: { rev: {} }\n",
    );
    assert_eq!(
        run(&m, &opts(10, 1)).unwrap().outputs[0]
            .summary
            .as_ref()
            .unwrap()
            .mean,
        50.0
    );
    let mut o = opts(10, 1);
    o.decisions.insert("price".into(), 2.0);
    assert_eq!(
        run(&m, &o).unwrap().outputs[0]
            .summary
            .as_ref()
            .unwrap()
            .mean,
        20.0
    );
}

#[test]
fn progress_streams_growing_partial_results() {
    use std::sync::Mutex;
    let seen = Mutex::new(Vec::new());
    let cb = |p: eightball_sim::Progress, outputs: &[Vec<f64>]| {
        assert_eq!(outputs[0].len() as u64, p.trials_done);
        seen.lock().unwrap().push(p.trials_done);
    };
    let o = RunOptions {
        trials: Some(100_000),
        seed: Some(1),
        progress: Some(&cb),
        ..Default::default()
    };
    let streamed = run(&futura(), &o).unwrap();
    let seen = seen.into_inner().unwrap();
    // Rounds start at one block (4,096 trials) and double, so the first update comes early.
    assert_eq!(seen[0], 4096);
    assert!(
        seen.windows(2).all(|w| w[0] < w[1]) && *seen.last().unwrap() == 100_000,
        "{seen:?}"
    );
    // Streaming does not change the answer.
    let plain = run(&futura(), &opts(100_000, 1)).unwrap();
    assert_eq!(
        streamed.receipt.outputs_sha256,
        plain.receipt.outputs_sha256
    );
}

#[test]
fn risk_reports_var_and_cvar_only_when_declared() {
    // Standard normal: 5% quantile −1.6449, mean of the worst 5% −φ(1.6449)/0.05 = −2.0627.
    let m = model(
        "schema: 8ball/v0\nname: t\nassumptions:\n  z: { dist: { type: normal, mean: 0, sd: 1 } }\nformulas: { cost: z, plain: z }\noutputs:\n  z: { risk: {} }\n  cost: { risk: { confidence: 0.95, tail: upper } }\n  plain: {}\n",
    );
    let r = run(&m, &opts(200_000, 11)).unwrap();
    let lower = r.output("z").unwrap().risk.as_ref().unwrap();
    assert_eq!(lower.confidence, 0.95);
    assert!((lower.var + 1.6449).abs() < 0.01, "{lower:?}");
    assert!((lower.cvar + 2.0627).abs() < 0.02, "{lower:?}");
    let p5 = r
        .output("z")
        .unwrap()
        .percentiles
        .iter()
        .find(|p| p.0 == 0.05)
        .unwrap()
        .1;
    assert!((lower.var - p5).abs() < 1e-9, "VaR 95% is P5");
    let upper = r.output("cost").unwrap().risk.as_ref().unwrap();
    assert!((upper.var - 1.6449).abs() < 0.01, "{upper:?}");
    assert!((upper.cvar - 2.0627).abs() < 0.02, "{upper:?}");

    assert!(r.output("plain").unwrap().risk.is_none());
    let json = serde_json::to_value(&r).unwrap();
    let out = |name: &str| {
        json["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["name"] == name)
            .unwrap()
            .clone()
    };
    assert!(
        out("plain").get("risk").is_none(),
        "no risk key unless declared"
    );
    assert_eq!(out("z")["risk"]["tail"], "lower");
    assert!(out("z")["risk"].get("max_drawdown").is_none());
}

#[test]
fn iterated_cycles_solve_per_trial_and_warn_when_they_do_not_converge() {
    // debt = 0.5 * value, interest = rate * debt, value = 100 - interest: a fixed point per trial.
    let yaml = |g: &str| {
        format!(
            "schema: 8ball/v0\nname: t\nsettings: {{ iteration: {{ max_change: 1.0e-9 }} }}\nassumptions:\n  rate: {{ dist: {{ type: uniform, min: 0, max: {g} }} }}\nformulas:\n  debt: 0.5 * value\n  interest: rate * debt\n  value: 100 - interest\noutputs:\n  value: {{}}\n"
        )
    };
    let r = run(&model(&yaml("0.1")), &opts(500, 3)).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let rates = &r.assumptions[0].values;
    for (v, rate) in r.output("value").unwrap().values.iter().zip(rates) {
        assert!((v - 100.0 / (1.0 + 0.5 * rate)).abs() < 1e-8);
    }
    // rate above 2 diverges (|0.5 * rate| > 1); above 1.5 may converge too slowly.
    let r = run(&model(&yaml("4")), &opts(500, 3)).unwrap();
    let diverging = r.assumptions[0].values.iter().filter(|&&x| x > 2.0).count();
    let slow = r.assumptions[0].values.iter().filter(|&&x| x > 1.5).count();
    let [w] = r.warnings.as_slice() else {
        panic!("{:?}", r.warnings)
    };
    let n: usize = w
        .strip_prefix("circular reference among debt, interest, value: ")
        .and_then(|w| w.split_once(" of 500 trial(s) did not converge within 100 iterations (max change 0.000000001); they keep the last iteration's values"))
        .and_then(|(n, rest)| rest.is_empty().then(|| n.parse().ok())?)
        .unwrap_or_else(|| panic!("{w}"));
    assert!(
        diverging > 0 && (diverging..=slow).contains(&n),
        "{n} {diverging} {slow}"
    );
}

#[test]
fn values_dropped_after_their_last_reader_do_not_change_results() {
    // `b` is read by `c`, `d` and `e` (dropped after `e`), `unused` by nothing (dropped at once).
    let m = model(
        "schema: 8ball/v0\nname: t\nassumptions:\n  a: { dist: { type: normal, mean: 1, sd: 1 } }\n\
         formulas:\n  b: a * 2\n  c: b + 1\n  unused: a * 100\n  d: b * c\n  e: d - b + c\n  a_out: a\n\
         outputs:\n  a_out: {}\n  e: {}\n  b: {}\n",
    );
    let r = run(&m, &opts(5000, 3)).unwrap();
    let (a, e, b) = (
        &r.output("a_out").unwrap().values,
        &r.output("e").unwrap().values,
        &r.output("b").unwrap().values,
    );
    for t in 0..a.len() {
        let (bb, c) = (a[t] * 2.0, a[t] * 2.0 + 1.0);
        assert_eq!(b[t].to_bits(), bb.to_bits());
        assert_eq!(e[t].to_bits(), (bb * c - bb + c).to_bits());
    }
}

/// e34: a text output has category frequencies merged across blocks (more trials than one
/// block), error trials counted as invalid, no numeric statistics; its hash covers the strings.
#[test]
fn text_output_has_category_frequencies() {
    let m = model(
        "schema: 8ball/v0\nname: t\nassumptions:\n  x: { dist: { type: uniform, min: 0, max: 1 } }\nformulas:\n  band: IF(x < 0.1, MID(\"a\", 0, 1), IF(x < 0.5, \"low\", \"high\"))\noutputs:\n  band: {}\n",
    );
    let r = run(&m, &opts(10_000, 7)).unwrap();
    let o = r.output("band").unwrap();
    assert!(o.summary.is_none() && o.percentiles.is_empty() && o.sensitivity.is_empty());
    let cats = &o.text.as_ref().unwrap().categories;
    let got: Vec<(&str, u64)> = cats.iter().map(|c| (c.value.as_str(), c.count)).collect();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].0, "high");
    assert_eq!(got[1].0, "low");
    assert_eq!(got[0].1 + got[1].1 + o.invalid_trials as u64, 10_000);
    assert!((o.invalid_trials as f64 / 10_000.0 - 0.1).abs() < 0.01);
    assert!((cats[0].share + cats[1].share - 1.0).abs() < 1e-12);
    let again = run(&m, &opts(10_000, 7)).unwrap();
    assert_eq!(r.receipt.outputs_sha256, again.receipt.outputs_sha256);
    let json = serde_json::to_value(&r).unwrap();
    assert_eq!(json["outputs"][0]["text"]["categories"][0]["value"], "high");
}
