//! Parity with the Crystal Ball tutorials (docs/reference/crystal_ball_tutorials.pdf).
//!
//! The guide's numbers come from 1,000-trial runs (one standard error ≈ 1.4 points for a ~75%
//! certainty), so we run 200,000 trials and allow about two of the guide's standard errors.

use eightball_model::{Bounds, CustomEntry, Distribution, Model, io};
use eightball_sim::{OutputResult, RunOptions, SimResult, run};

fn template(name: &str) -> Model {
    let p = format!("{}/../../templates/{name}", env!("CARGO_MANIFEST_DIR"));
    io::load(std::path::Path::new(&p)).unwrap()
}

fn sim(m: &Model) -> SimResult {
    run(
        m,
        &RunOptions {
            trials: Some(200_000),
            seed: Some(999),
            ..Default::default()
        },
    )
    .unwrap()
}

fn certainty_with(m: &Model, output: &str, min: Option<f64>, max: Option<f64>) -> f64 {
    let mut m = m.clone();
    m.outputs[output].certainty = Some(Bounds { min, max });
    sim(&m)
        .output(output)
        .unwrap()
        .certainty
        .as_ref()
        .unwrap()
        .certainty
}

fn near(got: f64, want: f64, tol: f64, what: &str) {
    assert!(
        (got - want).abs() <= tol,
        "{what}: got {got:.4}, guide {want}"
    );
}

#[test]
fn tutorial_1_futura_apartments() {
    // "the chance of making a profit is about 90%"
    let c = certainty_with(
        &template("futura-apartments.8ball.yaml"),
        "profit",
        Some(0.0),
        None,
    );
    near(c, 0.90, 0.02, "P(profit >= 0)");
}

#[test]
fn tutorial_2_vision_research() {
    let m = template("vision-research.8ball.yaml");
    // "about 79%" / "about 72%" / "almost 66%"
    near(
        certainty_with(&m, "net_profit", Some(0.0), None),
        0.79,
        0.02,
        "P(net >= 0)",
    );
    near(
        certainty_with(&m, "net_profit", Some(2.0), None),
        0.72,
        0.02,
        "P(net >= 2)",
    );
    near(
        certainty_with(&m, "net_profit", Some(4.0), None),
        0.66,
        0.02,
        "P(net >= 4)",
    );
    // "the display range includes values from approximately –$15 million"
    let r = sim(&m);
    near(
        r.output("net_profit")
            .unwrap()
            .summary
            .as_ref()
            .unwrap()
            .min,
        -15.0,
        0.1,
        "min net",
    );
}

fn loan_summary(o: &OutputResult) -> (f64, f64, f64) {
    let cap = o.capability.as_ref().unwrap();
    (
        o.certainty.as_ref().unwrap().certainty,
        cap.cpk.unwrap(),
        cap.p_above.unwrap(),
    )
}

#[test]
fn tutorial_3_process_quality() {
    let m = template("loan-process-quality.8ball.yaml");
    let r = sim(&m);
    let o = r.output("cycle_time").unwrap();
    let (certainty, cpk, p_above) = loan_summary(o);
    // "Certainty field contains 72.31", "p(N/C)-above is about .28", "Cpk … about 0.21"
    near(certainty, 0.7231, 0.025, "P(cycle <= USL)");
    near(p_above, 0.28, 0.025, "p(N/C)-above");
    near(cpk, 0.21, 0.015, "Cpk");
    // "Document Verification (Step 3). Obviously, this is an ideal target for improvement."
    assert_eq!(o.sensitivity[0].assumption, "step3_verification");

    // Improvement: verification always 2–3 days → "about 93.5%", "PPM-total drops to 62,548".
    let mut improved = m.clone();
    improved.assumptions["step3_verification"].dist = Some(Distribution::Custom {
        entries: vec![CustomEntry::Range {
            min: 16.0,
            max: 24.0,
            weight: 1.0,
            step: None,
        }],
    });
    let r = sim(&improved);
    let o = r.output("cycle_time").unwrap();
    let (certainty, _, _) = loan_summary(o);
    near(certainty, 0.935, 0.02, "improved P(cycle <= USL)");
    near(
        o.capability.as_ref().unwrap().ppm_total,
        62_548.0,
        20_000.0,
        "improved PPM",
    );
}
