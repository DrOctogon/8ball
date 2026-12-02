use eightball_model::io;
use eightball_sim::{RunOptions, run};

#[test]
fn futura_report_is_self_contained_and_says_the_answer() {
    let m = io::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/futura-apartments.8ball.yaml"
    )))
    .unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(20_000),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let html = eightball_report::render(&m, &r, "2026-10-22");
    assert!(html.starts_with("<!doctype html>"));
    assert!(
        html.contains("chance that Profit or loss per month is at least $0"),
        "certainty sentence"
    );
    assert!(html.contains("<svg") && html.contains(r#"class="in""#));
    // Printable as a PDF from any browser without page-split charts or tables.
    assert!(html.contains("@media print") && html.contains("break-inside: avoid"));
    assert!(html.contains("units_rented") && html.contains("uniform discrete(min 30, max 40)"));
    // No scripts or external resources.
    for bad in ["<script", "http://", "https://", "src="] {
        assert!(!html.contains(bad), "report contains {bad}");
    }
}

#[test]
fn model_text_is_escaped() {
    let m = io::from_yaml_str("schema: 8ball/v0\nname: \"<script>alert(1)</script>\"\nassumptions:\n  a: { dist: { type: uniform, min: 0, max: 1 } }\noutputs: { a: { label: \"x<y\" } }\n").unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(100),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let html = eightball_report::render(&m, &r, "now");
    assert!(
        !html.contains("<script>") && html.contains("&lt;script&gt;") && html.contains("x&lt;y")
    );
}

#[test]
fn risk_is_explained_in_plain_words() {
    let m = io::from_yaml_str("schema: 8ball/v0\nname: r\nassumptions:\n  z: { dist: { type: normal, mean: 100, sd: 20 } }\nformulas: { cost: z, plain: z }\noutputs:\n  z: { label: Profit, risk: {} }\n  cost: { label: Cost, risk: { confidence: 0.99, tail: upper } }\n  plain: {}\n").unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(5_000),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let html = eightball_report::render(&m, &r, "2026-11-04");
    assert!(
        html.contains("In 95% of cases Profit is at least"),
        "{html}"
    );
    assert!(html.contains("In 99% of cases Cost is at most"));
    assert!(html.contains("worst 5% of cases") && html.contains("worst 1% of cases"));
    assert!(html.contains("Value at Risk (95%)") && html.contains("Conditional VaR (99%)"));
    assert_eq!(
        html.matches("Value at Risk").count(),
        2,
        "only outputs that declare risk"
    );
}

#[test]
fn max_drawdown_is_explained_for_per_period_outputs() {
    let m = io::from_yaml_str("schema: 8ball/v0\nname: r\ntimeline: { periods: 12 }\nassumptions:\n  flow: { dist: { type: normal, mean: 1, sd: 5 }, per_period: true }\nformulas:\n  cash: PREV(cash, 100) + flow\n  total: SUM(flow)\noutputs:\n  cash: { label: Cash balance, risk: {} }\n  total: { risk: {} }\n").unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(5_000),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let html = eightball_report::render(&m, &r, "2026-12-01");
    assert!(
        html.contains("largest fall from a peak") && html.contains("1 trial in 20"),
        "{html}"
    );
    assert_eq!(
        html.matches("Max drawdown (mean)").count(),
        1,
        "per-period outputs only"
    );
    assert!(html.contains("Max drawdown (P95)") && html.contains("Max drawdown (P99)"));
}

#[test]
fn process_assumptions_are_described() {
    let m = io::from_yaml_str("schema: 8ball/v0\nname: p\ntimeline: { periods: 3 }\nassumptions:\n  price: { process: { type: gbm, start: 100, drift: 0.01, volatility: 0.05 } }\n  rate: { process: { type: mean_reverting, start: 0.03, mean: 0.04, speed: 0.2, volatility: 0.002 } }\noutputs:\n  price: {}\n").unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(500),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let html = eightball_report::render(&m, &r, "2026-12-01");
    assert!(
        html.contains("GBM process, per period(start 100, drift 0.01, volatility 0.05)"),
        "{html}"
    );
    assert!(html.contains(
        "mean-reverting process, per period(start 0.03, mean 0.04, speed 0.2, volatility 0.002)"
    ));
    assert!(!html.contains("from forecast"));
}
