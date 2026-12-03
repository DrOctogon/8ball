//! Parallel CMA-ES islands: the default (one island) is unchanged, several islands give the same
//! answer whatever the thread count, and they still find the analytic optima.

use eightball_model::io;
use eightball_opt::{Method, OptOptions, OptResult, optimize};

fn template(name: &str) -> eightball_model::Model {
    let path = format!(
        "{}/../../templates/{name}.8ball.yaml",
        env!("CARGO_MANIFEST_DIR")
    );
    io::from_yaml_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Hash of every candidate's decisions and objectives, bit for bit.
fn fingerprint(r: &OptResult) -> u64 {
    let s: String = r
        .candidates
        .iter()
        .map(|c| {
            let d: Vec<u64> = c.decisions.values().map(|v| v.to_bits()).collect();
            let o: Vec<u64> = c.objectives.iter().map(|v| v.to_bits()).collect();
            format!("{d:?}{o:?};")
        })
        .collect();
    eightball_stats::rng::stream_id(&s)
}

#[test]
fn default_settings_are_bit_identical_to_single_population_cma_es() {
    // `islands: 1` takes the same path as no setting, on every platform.
    for name in ["segment-pricing", "cvar-allocation"] {
        let m = template(name);
        let default = optimize(&m, &OptOptions::default()).unwrap();
        assert_eq!(default.method, Method::CmaEs);
        let one = optimize(&m, &islands(1)).unwrap();
        assert_eq!(fingerprint(&default), fingerprint(&one), "{name}");
    }
    // Fingerprints recorded with the code before islands existed. Libm results (exp, ln) differ
    // between platforms in the last bits, so the recorded values hold only where they were taken.
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        let r = optimize(&template("segment-pricing"), &OptOptions::default()).unwrap();
        assert_eq!(
            (r.candidates.len(), fingerprint(&r)),
            (305, 14601249951905850736)
        );
        let r = optimize(&template("cvar-allocation"), &OptOptions::default()).unwrap();
        assert_eq!(
            (r.candidates.len(), fingerprint(&r)),
            (300, 12678551991386641962)
        );
    }
}

fn islands(n: u64) -> OptOptions<'static> {
    OptOptions {
        islands: Some(n),
        ..Default::default()
    }
}

#[test]
fn islands_give_the_same_result_whatever_the_thread_count() {
    let m = template("segment-pricing");
    let opts = OptOptions {
        trials: Some(1000),
        max_candidates: Some(200),
        ..islands(4)
    };
    let run = |threads: usize| {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| optimize(&m, &opts).unwrap())
    };
    let (one, many) = (run(1), run(8));
    assert_eq!(one.candidates.len(), 200);
    assert_eq!(
        one.best_candidate().unwrap().decisions,
        many.best_candidate().unwrap().decisions
    );
    assert_eq!(fingerprint(&one), fingerprint(&many));
    // And the islands search differently from one population.
    let single = optimize(
        &m,
        &OptOptions {
            islands: None,
            ..opts
        },
    )
    .unwrap();
    assert_ne!(fingerprint(&single), fingerprint(&one));
}

#[test]
fn four_islands_find_the_newsvendor_optimum() {
    // Demand N(100, 20), price 10, unit cost 6 → Q* = 100 + 20 Φ⁻¹(0.4) ≈ 94.93.
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: newsvendor\nsettings: { trials: 4000, seed: 11 }\ninputs: { price: 10, unit_cost: 6 }\nassumptions:\n  demand: { dist: { type: normal, mean: 100, sd: 20 } }\ndecisions:\n  order: { type: continuous, min: 50, max: 150 }\nformulas:\n  sold: MIN(order, demand)\n  profit: price * sold - unit_cost * order\noutputs:\n  profit: {}\noptimize:\n  objectives: [{ maximize: { output: profit, stat: mean } }]\n  trials_per_candidate: 4000\n  islands: 4\n",
    )
    .unwrap();
    let r = optimize(&m, &OptOptions::default()).unwrap();
    assert_eq!(r.method, Method::CmaEs);
    assert!(r.evaluations <= r.budget && r.budget == 300);
    let q = r.best_candidate().unwrap().decisions["order"];
    assert!((q - 94.93).abs() < 2.5, "order {q}");
}

#[test]
fn four_islands_find_the_cvar_allocation_optimum() {
    // Risky share ≈ 0.635 where CVaR 95% = −5 (see tests/frontier.rs).
    let r = optimize(&template("cvar-allocation"), &islands(4)).unwrap();
    let c = r.best_candidate().unwrap();
    let w = c.decisions["risky_share"];
    assert!(c.feasible);
    assert!((w - 0.635).abs() < 0.03, "w {w}");
}

#[test]
fn islands_are_validated_and_ignored_outside_cma_es() {
    let mut m = template("segment-pricing");
    let err = optimize(&m, &islands(0)).unwrap_err();
    assert!(err.to_string().contains("islands must be >= 1"), "{err}");
    m.optimize.as_mut().unwrap().islands = Some(0);
    let d = eightball_model::validate(&m);
    assert!(
        d.iter()
            .any(|d| d.code == "E011" && d.path == "optimize.islands"),
        "{d:?}"
    );
    let o = m.optimize.as_mut().unwrap();
    o.islands = Some(4);
    o.algorithm = eightball_model::Algorithm::Bayes;
    let d = eightball_model::validate(&m);
    assert!(
        d.iter()
            .any(|d| d.code == "W005" && d.path == "optimize.islands"),
        "{d:?}"
    );
    let r = optimize(
        &m,
        &OptOptions {
            max_candidates: Some(8),
            trials: Some(200),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(r.method, Method::Bayes);
    assert!(
        r.warnings.iter().any(|w| w.contains("islands")),
        "{:?}",
        r.warnings
    );
}
