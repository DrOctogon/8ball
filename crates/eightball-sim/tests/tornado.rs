use eightball_model::io;
use eightball_sim::{RunOptions, tornado::tornado};

#[test]
fn linear_model_swings_are_exact() {
    // y = a + 2b, a ~ U(0, 10), b ~ U(0, 10): P10/P90 of each is 1/9.
    let m = io::from_yaml_str("schema: 8ball/v0\nname: t\nassumptions:\n  a: { dist: { type: uniform, min: 0, max: 10 } }\n  b: { dist: { type: uniform, min: 0, max: 10 } }\nformulas:\n  y: a + 2 * b\noutputs: { y: {} }\n").unwrap();
    let r = tornado(&m, &RunOptions::default(), &[0.1, 0.9]).unwrap();
    let o = &r.outputs[0];
    assert!((o.base - 15.0).abs() < 1e-9, "base = 5 + 2·5");
    assert_eq!(o.bars[0].assumption, "b");
    assert!((o.bars[0].swing - 16.0).abs() < 1e-9 && (o.bars[1].swing - 8.0).abs() < 1e-9);
    let p = &o.bars[1].points;
    assert!((p[0].input - 1.0).abs() < 1e-9 && (p[0].output - 11.0).abs() < 1e-9);
}

#[test]
fn futura_tornado_ranks_occupancy_first() {
    let m = io::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/futura-apartments.8ball.yaml"
    )))
    .unwrap();
    let r = tornado(&m, &RunOptions::default(), &[0.1, 0.3, 0.5, 0.7, 0.9]).unwrap();
    let o = &r.outputs[0];
    assert_eq!(o.bars[0].assumption, "units_rented");
    // Spider: output rises with occupancy and falls with costs.
    let rising = |i: usize| {
        o.bars[i]
            .points
            .windows(2)
            .all(|w| w[1].output >= w[0].output)
    };
    assert!(rising(0) && !rising(1));
    assert!(tornado(&m, &RunOptions::default(), &[1.0]).is_err());
}
