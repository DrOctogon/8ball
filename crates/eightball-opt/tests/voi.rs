use eightball_model::io;
use eightball_opt::voi::voi;

#[test]
fn value_of_information_matches_the_closed_form() {
    // Invest (payoff 2m − 100) or not (0), market m ~ U(0, 120): investing is best on average
    // (E = 20). EVPI = E[max(0, 2m − 100)] − 20 = 4900/120 − 20 ≈ 20.83, all of it from `market`.
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: v\nassumptions:\n  market: { dist: { type: uniform, min: 0, max: 120 } }\n  noise: { dist: { type: normal, mean: 0, sd: 1 } }\ndecisions:\n  invest: { type: categorical, values: [hold, invest] }\nformulas:\n  payoff: IF(invest = 2, 2 * market - 100, 0) + 0 * noise\noutputs:\n  payoff: {}\n",
    )
    .unwrap();
    let r = voi(&m, "payoff", true, 40_000, 3, 5, None).unwrap();
    assert_eq!(r.alternatives.len(), 2);
    assert_eq!(r.alternatives[r.best].decisions["invest"], 2.0);
    assert!((r.alternatives[r.best].expected - 20.0).abs() < 1.0);
    assert!((r.evpi - 20.83).abs() < 0.8, "{}", r.evpi);
    assert_eq!(r.evppi[0].assumption, "market");
    assert!(r.evppi[0].share_of_evpi > 0.95, "{:?}", r.evppi);
    let noise = r.evppi.iter().find(|e| e.assumption == "noise").unwrap();
    assert!(noise.share_of_evpi < 0.1, "{noise:?}");
}
