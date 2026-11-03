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
