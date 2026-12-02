//! GARCH(1,1) volatility forecasting (finance pack, e04): constant mean, normal innovations.
//!
//! yₜ = μ + εₜ, εₜ = σₜ zₜ, σₜ² = ω + α εₜ₋₁² + β σₜ₋₁². The first variance uses the backcast of
//! the `arch` package so fitted parameters and likelihoods agree with it.

use serde::Serialize;
use statrs::distribution::{ContinuousCDF, Normal};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Garch {
    pub mu: f64,
    pub omega: f64,
    pub alpha: f64,
    pub beta: f64,
    /// Gaussian log-likelihood at the estimate.
    pub loglik: f64,
}

impl Garch {
    /// Long-run (unconditional) variance ω / (1 − α − β).
    pub fn long_run_variance(&self) -> f64 {
        self.omega / (1.0 - self.alpha - self.beta)
    }
}

/// Fewest observations a fit is attempted on.
pub const MIN_OBS: usize = 30;

fn mean(y: &[f64]) -> f64 {
    y.iter().sum::<f64>() / y.len() as f64
}

/// `arch`'s backcast: exponentially weighted (0.94) mean of the first ≤ 75 squared values of
/// `y − ȳ`.
fn backcast(y: &[f64]) -> f64 {
    let m = mean(y);
    let tau = y.len().min(75);
    let (mut num, mut den, mut w) = (0.0, 0.0, 1.0);
    for &v in &y[..tau] {
        num += w * (v - m).powi(2);
        den += w;
        w *= 0.94;
    }
    num / den
}

/// Log-likelihood and the conditional variance one step past the end of `y`.
fn filter(mu: f64, omega: f64, alpha: f64, beta: f64, y: &[f64], bc: f64) -> (f64, f64) {
    let ln2pi = (2.0 * std::f64::consts::PI).ln();
    let mut s2 = omega + (alpha + beta) * bc;
    let mut ll = 0.0;
    for &v in y {
        let e = v - mu;
        ll -= 0.5 * (ln2pi + s2.ln() + e * e / s2);
        s2 = omega + alpha * e * e + beta * s2;
    }
    (ll, s2)
}

/// Maximum-likelihood fit with ω > 0, α, β ≥ 0, α + β < 1. `None` for short or degenerate data.
pub fn fit(y: &[f64]) -> Option<Garch> {
    if y.len() < MIN_OBS || y.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let (m, bc) = (mean(y), backcast(y));
    let var = y.iter().map(|v| (v - m).powi(2)).sum::<f64>() / y.len() as f64;
    if !(var > 0.0) {
        return None;
    }
    // x = [μ, ln ω, logit(α + β), logit(α / (α + β))].
    let sig = |u: f64| 1.0 / (1.0 + (-u).exp());
    let logit = |p: f64| (p / (1.0 - p)).ln();
    let unpack = |x: &[f64]| {
        // Saturated logits round α + β to 1, where the long-run variance is undefined.
        let (p, s) = (sig(x[2]).min(1.0 - 1e-6), sig(x[3]));
        (x[0], x[1].exp(), p * s, p * (1.0 - s))
    };
    let nll = |x: &[f64]| {
        let (mu, omega, alpha, beta) = unpack(x);
        let ll = filter(mu, omega, alpha, beta, y, bc).0;
        if ll.is_finite() { -ll } else { f64::INFINITY }
    };
    let mut best: Option<(Vec<f64>, f64)> = None;
    for (a, b) in [(0.05, 0.9), (0.1, 0.8), (0.03, 0.95), (0.15, 0.6)] {
        let x0 = [
            m,
            (var * (1.0 - a - b)).ln(),
            logit(a + b),
            logit(a / (a + b)),
        ];
        let (x, v) = crate::arima::minimize(nll, &x0);
        if v.is_finite() && best.as_ref().is_none_or(|b| v < b.1) {
            best = Some((x, v));
        }
    }
    let (x, v) = best?;
    let (mu, omega, alpha, beta) = unpack(&x);
    Some(Garch {
        mu,
        omega,
        alpha,
        beta,
        loglik: -v,
    })
}

/// Conditional variance σ² of each of the next `h` periods after `y`.
pub fn variance_forecast(g: &Garch, y: &[f64], h: usize) -> Vec<f64> {
    let next = filter(g.mu, g.omega, g.alpha, g.beta, y, backcast(y)).1;
    let (lr, p) = (g.long_run_variance(), g.alpha + g.beta);
    (0..h)
        .map(|k| lr + p.powi(k as i32) * (next - lr))
        .collect()
}

/// Simulated futures: the variance recursion driven by standard normal shocks.
pub fn paths(g: &Garch, y: &[f64], h: usize, n_paths: usize, seed: u64) -> Vec<Vec<f64>> {
    let next = filter(g.mu, g.omega, g.alpha, g.beta, y, backcast(y)).1;
    let norm = Normal::standard();
    let stream =
        eightball_stats::rng::Stream::new(seed, eightball_stats::rng::stream_id("forecast/garch"));
    (0..n_paths)
        .map(|p| {
            let mut s2 = next;
            (0..h)
                .map(|k| {
                    let u = stream.uniform((p * h + k) as u64, 0);
                    let e = s2.sqrt() * norm.inverse_cdf(u.clamp(1e-16, 1.0 - 1e-16));
                    s2 = g.omega + g.alpha * e * e + g.beta * s2;
                    g.mu + e
                })
                .collect()
        })
        .collect()
}
