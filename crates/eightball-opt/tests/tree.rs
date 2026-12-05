//! Decision tree rollback against hand-solved references (exact rationals, checked to 1e-9).

use eightball_model::io;
use eightball_opt::tree::{TreeResult, decision_tree};
use eightball_sim::{RunOptions, SimError};

fn solve(yaml: &str) -> TreeResult {
    decision_tree(&io::from_yaml_str(yaml).unwrap(), &RunOptions::default()).unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn node<'a>(r: &'a TreeResult, name: &str) -> &'a eightball_opt::tree::NodeResult {
    r.nodes.iter().find(|n| n.name == name).unwrap()
}

fn policy(r: &TreeResult) -> Vec<(String, String)> {
    r.policy
        .iter()
        .map(|c| (c.node.clone(), c.option.clone()))
        .collect()
}

/// Launch now (success 0.4: +1000, failure: -500), abandon (0), or test-market first for 50.
/// The test reads favourable with probability 0.8 after a success and 0.2 after a failure, so
/// P(favourable) = 0.44, P(success | favourable) = 8/11, P(success | unfavourable) = 1/7.
pub const LAUNCH: &str = r#"
schema: 8ball/v0
name: launch
decision_tree:
  root: start
  nodes:
    start:
      decision:
        options:
          test market: test
          launch now: market_now
          abandon: stop
    test:
      chance:
        branches:
          - { p: 0.44, child: after_fav }
          - { p: 0.56, child: after_unfav }
    after_fav:
      decision:
        options: { launch: market_fav, abandon: test_stop }
    after_unfav:
      decision:
        options: { launch: market_unfav, abandon: test_stop }
    market_fav:
      chance:
        branches:
          - { p: "8/11", child: test_success }
          - { p: "3/11", child: test_failure }
    market_unfav:
      chance:
        branches:
          - { p: "1/7", child: test_success }
          - { p: "6/7", child: test_failure }
    market_now:
      chance:
        branches:
          - { p: 0.4, child: success }
          - { p: 0.6, child: failure }
    success: { end: { payoff: 1000 } }
    failure: { end: { payoff: -500 } }
    test_success: { end: { payoff: 950 } }
    test_failure: { end: { payoff: -550 } }
    test_stop: { end: { payoff: -50 } }
    stop: { end: { payoff: 0 } }
"#;

#[test]
fn launch_tree_rolls_back_to_the_hand_solved_policy() {
    let r = solve(LAUNCH);
    // EV(launch now) = 0.4·1000 − 0.6·500 = 100; after a favourable test, launch:
    // 8/11·950 − 3/11·550 = 5950/11; after an unfavourable one, abandon (−50 beats −2350/7);
    // EV(test) = 0.44·5950/11 − 0.56·50 = 238 − 28 = 210.
    close(r.value, 210.0);
    close(r.expected_value, 210.0);
    close(node(&r, "market_now").value, 100.0);
    close(node(&r, "after_fav").value, 5950.0 / 11.0);
    close(node(&r, "market_unfav").value, -2350.0 / 7.0);
    close(node(&r, "after_unfav").value, -50.0);
    assert_eq!(
        policy(&r),
        [
            ("start".into(), "test market".into()),
            ("after_fav".into(), "launch".into()),
            ("after_unfav".into(), "abandon".into()),
        ]
    );
    // Path probabilities under the policy; end nodes shared by several paths add up.
    close(node(&r, "test_success").probability, 0.32);
    close(node(&r, "test_failure").probability, 0.12);
    close(node(&r, "test_stop").probability, 0.56);
    close(node(&r, "success").probability, 0.0);
    assert!(node(&r, "market_fav").optimal_path && !node(&r, "market_unfav").optimal_path);
    assert!(!node(&r, "market_now").optimal_path && !node(&r, "stop").optimal_path);
    let start = node(&r, "start");
    assert_eq!(start.options.len(), 3);
    close(start.options[1].value, 100.0);
}

/// A textbook-style oil-wildcatter tree (solved by hand here): drill (dry 0.5: −70, wet 0.3:
/// +50, soaking 0.2: +200, in $k), do not drill (0), or buy a seismic test for 10 first. The
/// test reads no / open / closed structure with likelihoods dry .6/.3/.1, wet .3/.4/.3,
/// soaking .1/.4/.5, so P(test reading) = .41/.35/.24 and the posteriors are the joint
/// probabilities divided by them.
const WILDCATTER: &str = r#"
schema: 8ball/v0
name: wildcatter
decision_tree:
  root: decide
  nodes:
    decide:
      decision:
        options: { drill: state, do not drill: nothing, seismic test: seismic }
    state:
      chance:
        branches:
          - { p: 0.5, child: dry }
          - { p: 0.3, child: wet }
          - { p: 0.2, child: soaking }
    seismic:
      chance:
        branches:
          - { p: 0.41, child: after_none }
          - { p: 0.35, child: after_open }
          - { p: 0.24, child: after_closed }
    after_none:
      decision:
        options: { drill: state_none, do not drill: tested_nothing }
    after_open:
      decision:
        options: { drill: state_open, do not drill: tested_nothing }
    after_closed:
      decision:
        options: { drill: state_closed, do not drill: tested_nothing }
    state_none:
      chance:
        branches:
          - { p: "0.30/0.41", child: tested_dry }
          - { p: "0.09/0.41", child: tested_wet }
          - { p: "0.02/0.41", child: tested_soaking }
    state_open:
      chance:
        branches:
          - { p: "0.15/0.35", child: tested_dry }
          - { p: "0.12/0.35", child: tested_wet }
          - { p: "0.08/0.35", child: tested_soaking }
    state_closed:
      chance:
        branches:
          - { p: "0.05/0.24", child: tested_dry }
          - { p: "0.09/0.24", child: tested_wet }
          - { p: "0.10/0.24", child: tested_soaking }
    dry: { end: { payoff: -70 } }
    wet: { end: { payoff: 50 } }
    soaking: { end: { payoff: 200 } }
    nothing: { end: { payoff: 0 } }
    tested_dry: { end: { payoff: -80 } }
    tested_wet: { end: { payoff: 40 } }
    tested_soaking: { end: { payoff: 190 } }
    tested_nothing: { end: { payoff: -10 } }
"#;

#[test]
fn wildcatter_reproduces_the_textbook_solution() {
    let r = solve(WILDCATTER);
    // Drill now: −35 + 15 + 40 = 20. After the test (net of its cost): no structure −1660/41
    // (so do not drill, −10), open 11.5/.35 − 10 = 160/7, closed 21/.24 − 10 = 77.5;
    // EV(test) = .41·(−10) + .35·160/7 + .24·77.5 = 22.5.
    close(node(&r, "state").value, 20.0);
    close(node(&r, "state_none").value, -1660.0 / 41.0);
    close(node(&r, "after_open").value, 160.0 / 7.0);
    close(node(&r, "after_closed").value, 77.5);
    close(r.value, 22.5);
    assert_eq!(
        policy(&r),
        [
            ("decide".into(), "seismic test".into()),
            ("after_none".into(), "do not drill".into()),
            ("after_open".into(), "drill".into()),
            ("after_closed".into(), "drill".into()),
        ]
    );
    close(node(&r, "tested_nothing").probability, 0.41);
    close(node(&r, "tested_soaking").probability, 0.08 + 0.10);
}

/// Risk tolerance 1/ln 2 makes the exponential utility a power of 2:
/// CE = −log2 Σ p·2^(−x).
fn risk_tree(gamble: [(&str, f64); 2], sure: f64, criterion: &str) -> String {
    format!(
        "schema: 8ball/v0\nname: risk\ndecision_tree:\n  root: d\n  criterion: {criterion}\n  nodes:\n    d:\n      decision:\n        options: {{ gamble: g, sure: s }}\n    g:\n      chance:\n        branches:\n          - {{ p: \"{}\", child: a }}\n          - {{ p: \"{}\", child: b }}\n    a: {{ end: {{ payoff: {} }} }}\n    b: {{ end: {{ payoff: {} }} }}\n    s: {{ end: {{ payoff: {sure} }} }}\n",
        gamble[0].0, gamble[1].0, gamble[0].1, gamble[1].1
    )
}

#[test]
fn certainty_equivalent_uses_exponential_utility() {
    let ce = format!(
        "{{ certainty_equivalent: {{ risk_tolerance: {} }} }}",
        1.0 / std::f64::consts::LN_2
    );
    // 1/3·2 + 2/3·1/2 = 1, so the gamble's CE is 0 (its EV is 1/3): take the sure 0.25.
    let r = solve(&risk_tree([("1/3", -1.0), ("2/3", 1.0)], 0.25, &ce));
    close(node(&r, "g").value, 0.0);
    close(node(&r, "g").expected_value, 1.0 / 3.0);
    assert_eq!(r.policy[0].option, "sure");
    close(r.value, 0.25);
    let ev = solve(&risk_tree(
        [("1/3", -1.0), ("2/3", 1.0)],
        0.25,
        "expected_value",
    ));
    assert_eq!(ev.policy[0].option, "gamble");
    // 1/2·2^-1 + 1/2·2^-3 = 5/16: CE = log2(16/5) = 4 − log2 5 ≈ 1.678.
    let r = solve(&risk_tree([("1/2", 1.0), ("1/2", 3.0)], 1.6, &ce));
    close(r.value, 4.0 - 5f64.log2());
    assert_eq!(r.policy[0].option, "gamble");
    let r = solve(&risk_tree([("1/2", 1.0), ("1/2", 3.0)], 1.7, &ce));
    assert_eq!(r.policy[0].option, "sure");
}

const CVAR: &str = r#"
schema: 8ball/v0
name: cvar
decision_tree:
  root: d
  criterion: { cvar: { alpha: ALPHA } }
  nodes:
    d:
      decision:
        options: { risky: r, safe: s }
    r:
      chance:
        branches:
          - { p: 0.1, child: loss }
          - { p: 0.3, child: flat }
          - { p: 0.6, child: gain }
    loss: { end: { payoff: -100 } }
    flat: { end: { payoff: 0 } }
    gain: { end: { payoff: 100 } }
    s: { end: { payoff: 10 } }
"#;

#[test]
fn cvar_is_the_mean_of_the_worst_alpha_share() {
    // Worst 20%: 0.1 at −100 and 0.1 of the 0.3 at 0 → −50. Safe 10 wins.
    let r = solve(&CVAR.replace("ALPHA", "0.2"));
    close(node(&r, "r").value, -50.0);
    close(node(&r, "r").expected_value, 50.0);
    assert_eq!(r.policy[0].option, "safe");
    close(r.value, 10.0);
    close(r.expected_value, 10.0);
    // alpha = 1 is the mean: risky (50).
    let r = solve(&CVAR.replace("ALPHA", "1"));
    close(r.value, 50.0);
    assert_eq!(r.policy[0].option, "risky");
}

#[test]
fn bad_trees_are_rejected_with_codes() {
    let codes = |yaml: &str| -> Vec<&'static str> {
        match decision_tree(&io::from_yaml_str(yaml).unwrap(), &RunOptions::default()) {
            Err(SimError::Invalid(d)) => d.into_iter().map(|d| d.code).collect(),
            other => panic!("expected diagnostics, got {:?}", other.map(|r| r.value)),
        }
    };
    // Probabilities from expressions are checked once simulated.
    assert_eq!(
        codes(&LAUNCH.replace("\"8/11\"", "\"9/11\"")),
        ["E018"],
        "sum"
    );
    assert_eq!(codes(&LAUNCH.replace("0.56", "0.5")), ["E018"]);
    assert_eq!(codes(&LAUNCH.replace("\"1/7\"", "\"1/x\"")), ["E021"]);
    // Both decisions loop back to the root, and test_stop is no longer reachable.
    assert_eq!(
        codes(&LAUNCH.replace("abandon: test_stop }", "abandon: start }")),
        ["E017", "E017", "E017"]
    );
    assert!(
        decision_tree(
            &io::from_yaml_str("schema: 8ball/v0\nname: x\n").unwrap(),
            &RunOptions::default()
        )
        .is_err()
    );
}

/// Profit = 5·demand − 300 with demand ~ N(100, 20), so profit ~ N(200, 100²). Launch is a
/// coin flip between that profit and a −100 write-off; abandon pays 0.
fn simulated(criterion: &str) -> String {
    format!(
        r#"
schema: 8ball/v0
name: simulated
settings: {{ trials: 20000, seed: 11 }}
assumptions:
  demand: {{ dist: {{ type: normal, mean: 100, sd: 20 }} }}
  share: {{ dist: {{ type: uniform, min: 0.4, max: 0.6 }} }}
formulas:
  profit: 5 * demand - 300
outputs:
  profit: {{}}
decision_tree:
  root: d
  criterion: {criterion}
  nodes:
    d:
      decision:
        options: {{ launch: market, sure thing: sure, abandon: none }}
    market:
      chance:
        branches:
          - {{ p: P, child: hit }}
          - {{ p: Q, child: miss }}
    sure: {{ end: {{ payoff: profit }} }}
    hit: {{ end: {{ payoff: profit }} }}
    miss: {{ end: {{ payoff: -100 }} }}
    none: {{ end: {{ payoff: 0 }} }}
"#
    )
}

fn sim_solve(yaml: &str) -> TreeResult {
    decision_tree(&io::from_yaml_str(yaml).unwrap(), &RunOptions::default()).unwrap()
}

#[test]
fn simulated_payoffs_match_the_simulation_means() {
    let yaml = simulated("expected_value")
        .replace("p: P", "p: 0.5")
        .replace("p: Q", "p: 0.5");
    let r = sim_solve(&yaml);
    // The run of the model itself (same seed) gives the same profit trials.
    let run =
        eightball_sim::run(&io::from_yaml_str(&yaml).unwrap(), &RunOptions::default()).unwrap();
    let mean = run.output("profit").unwrap().summary.as_ref().unwrap().mean;
    let sim = r.simulation.as_ref().unwrap();
    assert_eq!((sim.trials, sim.seed), (20000, 11));
    assert!((sim.expressions[0].mean - mean).abs() < 1e-9);
    assert_eq!(r.policy[0].option, "sure thing");
    assert!((r.value - mean).abs() < 1e-9);
    assert!((node(&r, "market").value - (0.5 * mean - 50.0)).abs() < 1e-9);
    // Exact answer 200; standard error 100/√20000 ≈ 0.707.
    let se = r.std_error.unwrap();
    assert!((se / (100.0 / 20000f64.sqrt()) - 1.0).abs() < 0.05, "{se}");
    assert!((r.value - 200.0).abs() < 4.0 * se, "{} ± {se}", r.value);
}

#[test]
fn certainty_equivalent_and_cvar_use_the_simulated_distribution() {
    let base = |c: &str| {
        simulated(c)
            .replace("p: P", "p: 0.5")
            .replace("p: Q", "p: 0.5")
    };
    // Normal payoff, exponential utility: CE = μ − σ²/(2R) = 200 − 10000/2000 = 195.
    // Coin flip with −100: CE = −R ln(½·exp(−μ/R + σ²/2R²) + ½·exp(100/R)).
    let r = sim_solve(&base("{ certainty_equivalent: { risk_tolerance: 1000 } }"));
    let se = r.std_error.unwrap();
    assert!((r.value - 195.0).abs() < 4.0 * se, "{} ± {se}", r.value);
    let flip = -1000.0 * (0.5 * (-0.2f64 + 0.005).exp() + 0.5 * 0.1f64.exp()).ln();
    let market = node(&r, "market").value;
    assert!((market - flip).abs() < 3.0, "{market} vs {flip}");
    // CVaR at 10% of N(200, 100²): 200 − 100·φ(z0.1)/0.1 = 200 − 175.4983 = 24.50.
    let r = sim_solve(&base("{ cvar: { alpha: 0.1 } }"));
    let se = r.std_error.unwrap();
    assert!(se > 0.5 && se < 3.0, "{se}");
    assert_eq!(r.policy[0].option, "sure thing");
    assert!((r.value - 24.5017).abs() < 4.0 * se, "{} ± {se}", r.value);
    // The coin flip's worst 10% are the −100 write-off and the few profits below it (~0.07%).
    let v = node(&r, "market").value;
    assert!(v < -100.0 && v > -100.5, "{v}");
}

#[test]
fn simulated_probabilities_enter_at_their_mean() {
    let r = sim_solve(
        &simulated("expected_value")
            .replace("p: P", "p: share")
            .replace("p: Q", "p: 1 - share"),
    );
    let p = node(&r, "market").branches[0].p;
    let e = &r.simulation.as_ref().unwrap().expressions;
    assert_eq!(e[0].path, "decision_tree.nodes.market.chance.branches.0.p");
    assert_eq!(e[0].expression, "share");
    assert!((e[0].mean - p).abs() < 1e-12);
    // U(0.4, 0.6): mean 0.5, standard error 0.0577/√20000 ≈ 0.0004.
    assert!((p - 0.5).abs() < 4.0 * e[0].std_error && e[0].std_error < 5e-4);
    assert!((node(&r, "market").branches[1].p - (1.0 - p)).abs() < 1e-12);
    // Deterministic trees report no simulation.
    assert!(solve(LAUNCH).simulation.is_none() && solve(LAUNCH).std_error.is_none());
}

fn evpi(r: &TreeResult, node: &str) -> f64 {
    r.evpi.nodes.iter().find(|e| e.node == node).unwrap().evpi
}

#[test]
fn launch_evpi_per_chance_node_and_overall() {
    let r = solve(LAUNCH);
    // Knowing the launch-now market first: success → launch now 1000, failure → test 210:
    // 0.4·1000 + 0.6·210 = 526.
    close(evpi(&r, "market_now"), 526.0 - 210.0);
    // Test reading first: favourable → 5950/11 (test), unfavourable → launch now 100:
    // 0.44·5950/11 + 0.56·100 = 294.
    close(evpi(&r, "test"), 294.0 - 210.0);
    // Market after a favourable test: success → test 390, failure → launch now 100.
    close(evpi(&r, "market_fav"), 3420.0 / 11.0 - 210.0);
    // After an unfavourable test: success → test 770, failure → test 210.
    close(evpi(&r, "market_unfav"), 290.0 - 210.0);
    // All four revealed (independent): launch-now success → 1000; otherwise the test path
    // pays 950 with probability 0.44·8/11 + 0.56·1/7 = 0.4, else abandon (0):
    // 0.4·1000 + 0.6·0.4·950 = 628.
    close(r.evpi.overall.unwrap(), 628.0 - 210.0);
    close(r.evpi.value_with_information.unwrap(), 628.0);
}

#[test]
fn wildcatter_evpi_without_and_with_the_test() {
    // Drill or not only: perfect information on the state gives 0.3·50 + 0.2·200 = 55 against
    // 20, so EVPI = 35 (more than the test's 10 cost, and its EVSI of 32.5 − 20 = 12.5).
    let no_test = r#"
schema: 8ball/v0
name: wildcatter, no test
decision_tree:
  root: decide
  nodes:
    decide:
      decision:
        options: { drill: state, do not drill: nothing }
    state:
      chance:
        branches:
          - { p: 0.5, child: dry }
          - { p: 0.3, child: wet }
          - { p: 0.2, child: soaking }
    dry: { end: { payoff: -70 } }
    wet: { end: { payoff: 50 } }
    soaking: { end: { payoff: 200 } }
    nothing: { end: { payoff: 0 } }
"#;
    let r = solve(no_test);
    close(r.value, 20.0);
    close(evpi(&r, "state"), 35.0);
    close(r.evpi.overall.unwrap(), 35.0);
    // With the test available, revealing the drill-now state still leaves the test when dry:
    // 0.5·22.5 + 0.3·50 + 0.2·200 = 66.25.
    let r = solve(WILDCATTER);
    close(evpi(&r, "state"), 66.25 - 22.5);
}

fn sweep<'a>(
    r: &'a TreeResult,
    node: &str,
    branch: usize,
) -> &'a eightball_opt::tree::ProbabilitySensitivity {
    r.sensitivity
        .iter()
        .find(|s| s.node == node && s.branch == branch)
        .unwrap()
}

#[test]
fn launch_break_even_probabilities() {
    let r = solve(LAUNCH);
    // Two-branch nodes report their first branch only.
    assert_eq!(r.sensitivity.len(), 4);
    // Launch now beats the test (210) when 1500p − 500 > 210: p > 71/150.
    let s = sweep(&r, "market_now", 0);
    assert_eq!(s.break_even.len(), 1);
    close(s.break_even[0].p, 71.0 / 150.0);
    close(s.break_even[0].value, 210.0);
    close(s.stable_from, 0.0);
    close(s.stable_to, 71.0 / 150.0);
    let c = &s.break_even[0].changes;
    assert_eq!(c[0].node, "start");
    assert_eq!(
        (c[0].from.as_deref(), c[0].to.as_deref()),
        (Some("test market"), Some("launch now"))
    );
    // The test's decisions are no longer reached.
    assert_eq!(
        (c[1].node.as_str(), c[1].to.as_deref()),
        ("after_fav", None)
    );
    // The test beats launch now (100) when 6500/11·p − 50 > 100: p > 33/130.
    let s = sweep(&r, "test", 0);
    assert_eq!(s.break_even.len(), 1);
    close(s.break_even[0].p, 33.0 / 130.0);
    close(s.stable_from, 33.0 / 130.0);
    close(s.stable_to, 1.0);
    // P(success | favourable): the test stops paying below 37/66 (launch now instead); the
    // launch / abandon switch at 1/3 happens off the optimal path and is not a change.
    let s = sweep(&r, "market_fav", 0);
    assert_eq!(s.break_even.len(), 1);
    close(s.break_even[0].p, 37.0 / 66.0);
    // P(success | unfavourable) above 1/3 makes launching after a bad test worth it.
    let s = sweep(&r, "market_unfav", 0);
    assert_eq!(s.break_even.len(), 1);
    close(s.break_even[0].p, 1.0 / 3.0);
    let c = &s.break_even[0].changes;
    assert_eq!(c.len(), 1);
    assert_eq!(
        (c[0].node.as_str(), c[0].from.as_deref(), c[0].to.as_deref()),
        ("after_unfav", Some("abandon"), Some("launch"))
    );
}

#[test]
fn wildcatter_break_even_with_three_branches() {
    let r = solve(WILDCATTER);
    // Every branch of the five three-branch nodes.
    assert_eq!(r.sensitivity.len(), 15);
    // P(dry) = x, wet and soaking rescaled to 0.6 and 0.4 of the rest: drilling now pays
    // 110 − 180x, which beats the test (22.5) below x = 35/72.
    let s = sweep(&r, "state", 0);
    assert_eq!(s.break_even.len(), 1);
    close(s.break_even[0].p, 35.0 / 72.0);
    close(s.stable_from, 35.0 / 72.0);
    assert_eq!(
        s.break_even[0].changes[0].to.as_deref(),
        Some("seismic test")
    );
}
