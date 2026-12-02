//! Finance templates against closed-form references (finance pack, epic e05).

use eightball_model::{Distribution, io};
use eightball_sim::{RunOptions, SimResult, run};
use eightball_stats::Dist;

fn template(name: &str) -> eightball_model::Model {
    io::load(std::path::Path::new(&format!(
        "{}/../../templates/{name}.8ball.yaml",
        env!("CARGO_MANIFEST_DIR")
    )))
    .unwrap()
}

fn simulate(name: &str) -> (eightball_model::Model, SimResult) {
    let m = template(name);
    let r = run(&m, &RunOptions::default()).unwrap();
    (m, r)
}

fn phi(x: f64) -> f64 {
    let n = Dist::from_model(
        &Distribution::Normal {
            mean: 0.0.into(),
            sd: 1.0.into(),
        },
        None,
    )
    .unwrap();
    n.cdf(x)
}

/// Black–Scholes call price.
fn black_scholes_call(s: f64, k: f64, r: f64, sigma: f64, t: f64) -> f64 {
    let d1 = ((s / k).ln() + (r + sigma * sigma / 2.0) * t) / (sigma * t.sqrt());
    let d2 = d1 - sigma * t.sqrt();
    s * phi(d1) - k * (-r * t).exp() * phi(d2)
}

#[test]
fn option_template_matches_black_scholes_for_every_expiry() {
    let (_, r) = simulate("european-option");
    assert_eq!(r.receipt.trials_run, 20_000, "template settings");
    let out = r.output("call_value").unwrap();
    let s = out.summary.as_ref().unwrap();
    let want = black_scholes_call(100.0, 100.0, 0.05, 0.2, 1.0);
    assert!((want - 10.4506).abs() < 1e-3, "reference {want}");
    assert!(
        (s.mean - want).abs() < 3.0 * s.mean_std_error,
        "price {} vs {want} (se {})",
        s.mean,
        s.mean_std_error
    );
    // Each month's mean is the price of a call expiring that month.
    for (i, p) in out.periods.as_ref().unwrap().iter().enumerate() {
        let t = (i + 1) as f64 / 12.0;
        let want = black_scholes_call(100.0, 100.0, 0.05, 0.2, t);
        assert!(
            (p.mean - want).abs() < 0.2,
            "month {}: {} vs {want}",
            i + 1,
            p.mean
        );
    }
    // P(in the money) = N(d2) = 0.5596.
    let itm = r
        .output("in_the_money")
        .unwrap()
        .summary
        .as_ref()
        .unwrap()
        .mean;
    assert!((itm - 0.5596).abs() < 0.01, "{itm}");
}

#[test]
fn portfolio_template_is_close_to_delta_normal_var() {
    let (m, r) = simulate("portfolio-var");
    // Delta-normal: P&L ~ N(value · Σ wᵢ μᵢ T, value · √(T · w'Σw)), rank → Pearson correlation.
    let w = [0.5, 0.3, 0.2];
    let mu = [0.0003, 0.0001, 0.0002];
    let sd = [0.012, 0.004, 0.010];
    let names = ["equity", "bonds", "gold"];
    let rho = |a: usize, b: usize| -> f64 {
        if a == b {
            return 1.0;
        }
        let pairs = &m.correlations.as_ref().unwrap().pairs;
        let rs = pairs
            .iter()
            .find(|(x, y, _)| (x == names[a] && y == names[b]) || (x == names[b] && y == names[a]))
            .unwrap()
            .2;
        2.0 * (std::f64::consts::PI * rs / 6.0).sin()
    };
    let var_daily: f64 = (0..3)
        .flat_map(|i| (0..3).map(move |j| (i, j)))
        .map(|(i, j)| w[i] * w[j] * sd[i] * sd[j] * rho(i, j))
        .sum();
    let (value, days) = (1e6, 10.0);
    let mean = value * days * (0..3).map(|i| w[i] * mu[i]).sum::<f64>();
    let s = value * (days * var_daily).sqrt();
    let (z, density) = (2.326_347_9, 0.026_652_1);
    let (var_ref, cvar_ref) = (mean - z * s, mean - s * density / 0.01);
    let risk = r.output("pnl").unwrap().risk.as_ref().unwrap();
    for (what, got, want) in [("VaR", risk.var, var_ref), ("CVaR", risk.cvar, cvar_ref)] {
        assert!(
            (got / want - 1.0).abs() < 0.05,
            "{what} {got:.0} vs delta-normal {want:.0}"
        );
        // Lognormal prices have a thinner left tail than the normal approximation.
        assert!(got > want, "{what} {got:.0} should sit inside {want:.0}");
    }
    let dd = risk.max_drawdown.as_ref().unwrap();
    assert!(dd.p50 > 0.0 && dd.p99 > dd.p95 && dd.p95 > dd.p50, "{dd:?}");
}
