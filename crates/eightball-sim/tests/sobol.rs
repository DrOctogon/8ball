use eightball_model::io;
use eightball_sim::{RunOptions, sobol::sobol};

fn idx(r: &eightball_sim::sobol::SobolResult, name: &str) -> (f64, f64) {
    let i = r.outputs[0]
        .indices
        .iter()
        .find(|i| i.assumption == name)
        .unwrap();
    (i.first_order, i.total)
}

#[test]
fn ishigami_matches_analytic_indices() {
    // f = sin x_1 + 7 sin² x_2 + 0.1 x_3⁴ sin x_1, xi ~ U(−π, π).
    // Analytic: S = (0.3139, 0.4424, 0), ST = (0.5576, 0.4424, 0.2437).
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: ishigami\nassumptions:\n  x_1: { dist: { type: uniform, min: -3.141592653589793, max: 3.141592653589793 } }\n  x_2: { dist: { type: uniform, min: -3.141592653589793, max: 3.141592653589793 } }\n  x_3: { dist: { type: uniform, min: -3.141592653589793, max: 3.141592653589793 } }\nformulas:\n  y: SIN(x_1) + 7 * SIN(x_2)^2 + 0.1 * x_3^4 * SIN(x_1)\noutputs: { y: {} }\n",
    )
    .unwrap();
    let r = sobol(
        &m,
        &RunOptions {
            seed: Some(1),
            ..Default::default()
        },
        1 << 15,
    )
    .unwrap();
    assert_eq!(r.evaluations, 5 * (1 << 15));
    let want = [
        ("x_1", 0.3139, 0.5576),
        ("x_2", 0.4424, 0.4424),
        ("x_3", 0.0, 0.2437),
    ];
    for (name, s1, st) in want {
        let (g1, gt) = idx(&r, name);
        assert!((g1 - s1).abs() < 0.02, "{name} S1 {g1} vs {s1}");
        assert!((gt - st).abs() < 0.02, "{name} ST {gt} vs {st}");
    }
    assert_eq!(r.outputs[0].indices[0].assumption, "x_1");
}

#[test]
fn linear_model_indices_are_variance_shares() {
    // y = a + 2b with a, b ~ U(0, 1): S_a = 1/5, S_b = 4/5, no interactions.
    let m = io::from_yaml_str("schema: 8ball/v0\nname: lin\nassumptions:\n  a: { dist: { type: uniform, min: 0, max: 1 } }\n  b: { dist: { type: uniform, min: 0, max: 1 } }\nformulas:\n  y: a + 2 * b\noutputs: { y: {} }\n").unwrap();
    let r = sobol(
        &m,
        &RunOptions {
            seed: Some(3),
            ..Default::default()
        },
        1 << 13,
    )
    .unwrap();
    let (sa, ta) = idx(&r, "a");
    let (sb, tb) = idx(&r, "b");
    for (got, want) in [(sa, 0.2), (ta, 0.2), (sb, 0.8), (tb, 0.8)] {
        assert!((got - want).abs() < 0.01, "{got} vs {want}");
    }
}
