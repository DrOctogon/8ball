use eightball_model::io;
use eightball_sim::{RunOptions, prim::discover};

#[test]
fn prim_finds_the_region_where_losses_happen() {
    // Loss when (price − 8)·demand < 100: low prices drive it, noise is irrelevant.
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: p\nassumptions:\n  demand: { dist: { type: uniform, min: 50, max: 150 } }\n  price: { dist: { type: uniform, min: 8, max: 12 } }\n  noise: { dist: { type: uniform, min: 0, max: 1 } }\nformulas:\n  profit: (price - 8) * demand - 100 + noise\noutputs:\n  profit: {}\n",
    )
    .unwrap();
    let o = RunOptions {
        trials: Some(20_000),
        seed: Some(5),
        ..Default::default()
    };
    let r = discover(&m, &o, "profit", Some(0.0), None, 0.5).unwrap();
    assert!(r.base_rate > 0.15 && r.base_rate < 0.35, "{}", r.base_rate);
    assert_eq!(r.trajectory[0].coverage, 1.0);
    // Peeling raises density while coverage falls.
    for w in r.trajectory.windows(2) {
        assert!(w[1].coverage <= w[0].coverage + 1e-12);
    }
    let b = &r.trajectory[r.suggested.unwrap()];
    assert!(b.density > 2.0 * r.base_rate, "{b:?}");
    assert!(b.coverage >= 0.5);
    let price = b
        .limits
        .iter()
        .find(|l| l.assumption == "price")
        .expect("price restricted");
    assert!(
        price.max.unwrap() < 10.0 && price.min.is_none(),
        "{price:?}"
    );
    assert!(b.limits.iter().all(|l| l.assumption != "noise"), "{b:?}");
    assert!(discover(&m, &o, "profit", None, None, 0.5).is_err());
}
