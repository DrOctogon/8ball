//! Distribution fitting with goodness-of-fit ranking (Crystal Ball "Fit Distribution").
//!
//! Each candidate family is fitted to the data (maximum likelihood where tractable, otherwise
//! moments or sample extremes), then scored with Anderson–Darling, Kolmogorov–Smirnov, AIC and
//! BIC. Results are returned in model syntax so the best fit can be pasted into a model.

use eightball_model::{Distribution, Param};
use serde::Serialize;
use statrs::function::gamma::digamma;

use crate::dist::Dist;

const EULER_GAMMA: f64 = 0.577_215_664_901_532_9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RankBy {
    /// Anderson–Darling (Crystal Ball's default; tail-sensitive).
    #[default]
    AndersonDarling,
    KolmogorovSmirnov,
    Aic,
    Bic,
}

#[derive(Debug, Clone, Serialize)]
pub struct FitResult {
    pub dist: Distribution,
    /// Number of fitted parameters.
    pub params: usize,
    pub log_likelihood: f64,
    pub aic: f64,
    pub bic: f64,
    pub ks: f64,
    /// Asymptotic KS p-value (approximate when parameters are estimated from the data).
    pub ks_p_value: f64,
    pub anderson_darling: f64,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FitError {
    #[error("need at least 5 finite values to fit (got {0})")]
    TooFewValues(usize),
    #[error("all values are identical; no distribution to fit")]
    Constant,
}

/// Candidate families considered by default for the data's shape.
pub fn default_candidates(data: &[f64]) -> Vec<&'static str> {
    let integer = data.iter().all(|x| x.fract() == 0.0);
    let positive = data.iter().all(|&x| x > 0.0);
    let nonneg = data.iter().all(|&x| x >= 0.0);
    let unit = data.iter().all(|&x| (0.0..=1.0).contains(&x));
    if integer && nonneg {
        let mut v = vec![
            "poisson",
            "negative_binomial",
            "uniform_discrete",
            "binomial",
        ];
        if data.iter().all(|&x| x == 0.0 || x == 1.0) {
            v.push("yes_no");
        }
        if data.iter().all(|&x| x >= 1.0) {
            v.push("geometric");
        }
        return v;
    }
    let mut v = vec![
        "normal",
        "logistic",
        "max_extreme",
        "min_extreme",
        "uniform",
        "triangular",
    ];
    if positive {
        v.extend(["lognormal", "gamma", "weibull", "exponential", "pareto"]);
    }
    if unit {
        v.push("beta");
    }
    v
}

fn num(x: f64) -> Param {
    Param::Number(x)
}

fn mean_var(x: &[f64]) -> (f64, f64) {
    let n = x.len() as f64;
    let m = x.iter().sum::<f64>() / n;
    (
        m,
        x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (n - 1.0),
    )
}

/// Bisection for a monotone function on a log-scaled bracket.
fn solve_log(lo: f64, hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    let (mut a, mut b) = (lo.ln(), hi.ln());
    let fa = f(lo);
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        if (f(m.exp()) > 0.0) == (fa > 0.0) {
            a = m
        } else {
            b = m
        }
    }
    (0.5 * (a + b)).exp()
}

/// Estimate parameters for one family. `sorted` is ascending and finite.
pub fn estimate(family: &str, sorted: &[f64]) -> Option<Distribution> {
    let n = sorted.len() as f64;
    let (mean, var) = mean_var(sorted);
    let sd = var.sqrt();
    let (min, max) = (sorted[0], sorted[sorted.len() - 1]);
    let positive = min > 0.0;
    let mean_ln = || sorted.iter().map(|x| x.ln()).sum::<f64>() / n;
    use Distribution as D;
    Some(match family {
        // MLE uses the biased variance; report the MLE.
        "normal" => D::Normal {
            mean: num(mean),
            sd: num((var * (n - 1.0) / n).sqrt()),
        },
        "lognormal" if positive => {
            let ml = mean_ln();
            let s2 = sorted.iter().map(|x| (x.ln() - ml).powi(2)).sum::<f64>() / n;
            // Report in 8ball's arithmetic parameterization.
            let m = (ml + s2 / 2.0).exp();
            D::Lognormal {
                mean: num(m),
                sd: num(m * s2.exp_m1().sqrt()),
            }
        }
        "exponential" if positive => D::Exponential {
            rate: num(1.0 / mean),
        },
        "gamma" if positive => {
            let s = mean.ln() - mean_ln();
            if !(s > 0.0) {
                return None;
            }
            let k = solve_log(1e-4, 1e7, |k| k.ln() - digamma(k) - s);
            D::Gamma {
                shape: num(k),
                scale: num(mean / k),
                location: num(0.0),
            }
        }
        "weibull" if positive => {
            let ml = mean_ln();
            let xs: Vec<f64> = sorted.iter().map(|x| x / max).collect(); // scale-free for stability
            let g = |k: f64| {
                let (mut a, mut b) = (0.0, 0.0);
                for &x in &xs {
                    let p = x.powf(k);
                    a += p * x.ln();
                    b += p;
                }
                a / b - 1.0 / k - (ml - max.ln())
            };
            let k = solve_log(1e-3, 1e4, g);
            let scale = max * (xs.iter().map(|x| x.powf(k)).sum::<f64>() / n).powf(1.0 / k);
            D::Weibull {
                shape: num(k),
                scale: num(scale),
                location: num(0.0),
            }
        }
        "pareto" if positive => {
            let s: f64 = sorted.iter().map(|x| (x / min).ln()).sum();
            if !(s > 0.0) {
                return None;
            }
            D::Pareto {
                location: num(min),
                shape: num(n / s),
            }
        }
        "logistic" => D::Logistic {
            mean: num(mean),
            scale: num(sd * 3f64.sqrt() / std::f64::consts::PI),
        },
        "max_extreme" | "min_extreme" => {
            let scale = sd * 6f64.sqrt() / std::f64::consts::PI;
            if family == "max_extreme" {
                D::MaxExtreme {
                    mode: num(mean - EULER_GAMMA * scale),
                    scale: num(scale),
                }
            } else {
                D::MinExtreme {
                    mode: num(mean + EULER_GAMMA * scale),
                    scale: num(scale),
                }
            }
        }
        "uniform" => {
            // Unbiased extremes: widen by one expected spacing.
            let pad = (max - min) / (n - 1.0);
            D::Uniform {
                min: num(min - pad),
                max: num(max + pad),
            }
        }
        "triangular" => {
            let pad = (max - min) / (n - 1.0);
            let (a, b) = (min - pad, max + pad);
            D::Triangular {
                min: num(a),
                mode: num((3.0 * mean - a - b).clamp(a, b)),
                max: num(b),
            }
        }
        "beta" => {
            if !(var > 0.0 && mean > 0.0 && mean < 1.0) {
                return None;
            }
            let c = mean * (1.0 - mean) / var - 1.0;
            if !(c > 0.0) {
                return None;
            }
            D::Beta {
                alpha: num(mean * c),
                beta: num((1.0 - mean) * c),
                min: num(0.0),
                max: num(1.0),
            }
        }
        "poisson" => D::Poisson { rate: num(mean) },
        "geometric" if min >= 1.0 => D::Geometric {
            p: num((1.0 / mean).min(1.0 - 1e-12)),
        },
        "negative_binomial" => {
            // Trials-until-r-successes convention: X = r + failures, failures have mean r(1-p)/p.
            let r = (min.max(1.0)).floor();
            let f_mean = mean - r;
            if !(f_mean > 0.0) {
                return None;
            }
            D::NegativeBinomial {
                p: num(r / (r + f_mean)),
                successes: num(r),
            }
        }
        "binomial" => {
            let trials = max.max(1.0);
            D::Binomial {
                p: num((mean / trials).clamp(0.0, 1.0)),
                trials: num(trials),
            }
        }
        "uniform_discrete" => D::UniformDiscrete {
            min: num(min),
            max: num(max),
        },
        "yes_no" => D::YesNo { p: num(mean) },
        _ => return None,
    })
}

fn n_params(d: &Distribution) -> usize {
    use Distribution as D;
    match d {
        D::Exponential { .. } | D::Poisson { .. } | D::Geometric { .. } | D::YesNo { .. } => 1,
        D::Triangular { .. } => 3,
        // location fixed at 0 / bounds fixed: 2 free parameters
        _ => 2,
    }
}

/// Kolmogorov asymptotic survival function with Stephens' small-sample correction.
fn ks_p_value(d: f64, n: f64) -> f64 {
    let sn = n.sqrt();
    let lambda = (sn + 0.12 + 0.11 / sn) * d;
    if lambda < 1e-3 {
        return 1.0;
    }
    if lambda < 1.18 {
        // Small-λ form of the Kolmogorov CDF (the alternating series converges poorly here).
        let pi2 = std::f64::consts::PI.powi(2);
        let s: f64 = (1..=50)
            .map(|k| (-(f64::from(2 * k - 1)).powi(2) * pi2 / (8.0 * lambda * lambda)).exp())
            .sum();
        return (1.0 - (2.0 * std::f64::consts::PI).sqrt() / lambda * s).clamp(0.0, 1.0);
    }
    let mut p = 0.0;
    for k in 1..=100 {
        let kf = f64::from(k);
        let term = 2.0 * (-1f64).powi(k - 1) * (-2.0 * kf * kf * lambda * lambda).exp();
        p += term;
        if term.abs() < 1e-12 {
            break;
        }
    }
    p.clamp(0.0, 1.0)
}

/// Score a distribution against sorted data.
pub fn score(dist: Distribution, sorted: &[f64]) -> Option<FitResult> {
    let d = Dist::from_model(&dist, None).ok()?;
    let n = sorted.len();
    let nf = n as f64;
    let mut ll = 0.0;
    for &x in sorted {
        let p = d.density(x)?;
        ll += if p > 0.0 { p.ln() } else { return None };
    }
    let (mut ks, mut ad) = (0.0f64, 0.0);
    for (i, &x) in sorted.iter().enumerate() {
        let f = d.cdf(x);
        let lo = if d.is_discrete() { d.cdf(x - 1.0) } else { f };
        ks = ks
            .max(((i + 1) as f64 / nf - f).abs())
            .max((lo - i as f64 / nf).abs());
        if !d.is_discrete() {
            let fi = f.clamp(1e-300, 1.0 - 1e-16);
            let fr = d.cdf(sorted[n - 1 - i]).clamp(1e-300, 1.0 - 1e-16);
            ad += (2.0 * i as f64 + 1.0) * (fi.ln() + (1.0 - fr).ln());
        }
    }
    let anderson_darling = if d.is_discrete() {
        f64::NAN
    } else {
        -nf - ad / nf
    };
    let k = n_params(&dist) as f64;
    Some(FitResult {
        params: k as usize,
        log_likelihood: ll,
        aic: 2.0 * k - 2.0 * ll,
        bic: k * nf.ln() - 2.0 * ll,
        ks,
        ks_p_value: ks_p_value(ks, nf),
        anderson_darling,
        dist,
    })
}

/// Fit `families` (or the default candidates) and rank them, best first.
/// Families that cannot be fitted to the data are skipped.
pub fn fit(
    data: &[f64],
    families: Option<&[&str]>,
    rank_by: RankBy,
) -> Result<Vec<FitResult>, FitError> {
    let mut sorted: Vec<f64> = data.iter().copied().filter(|x| x.is_finite()).collect();
    if sorted.len() < 5 {
        return Err(FitError::TooFewValues(sorted.len()));
    }
    sorted.sort_by(f64::total_cmp);
    if sorted[0] == sorted[sorted.len() - 1] {
        return Err(FitError::Constant);
    }
    let defaults = default_candidates(&sorted);
    let fams: Vec<&str> = families.map_or(defaults, <[&str]>::to_vec);
    let mut out: Vec<FitResult> = fams
        .iter()
        .filter_map(|f| estimate(f, &sorted))
        .filter_map(|d| score(d, &sorted))
        .collect();
    let key = |r: &FitResult| match rank_by {
        // Discrete fits have no AD statistic; fall back to KS so they still rank.
        RankBy::AndersonDarling if r.anderson_darling.is_nan() => r.ks * 1e6,
        RankBy::AndersonDarling => r.anderson_darling,
        RankBy::KolmogorovSmirnov => r.ks,
        RankBy::Aic => r.aic,
        RankBy::Bic => r.bic,
    };
    out.sort_by(|a, b| key(a).total_cmp(&key(b)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn ks_p_values_are_continuous_and_bounded() {
        assert_eq!(super::ks_p_value(0.0, 100.0), 1.0);
        // Kolmogorov: P(K > 1.36) ≈ 0.049 (the 5% critical value).
        let p = super::ks_p_value(1.36 / (100f64.sqrt() + 0.12 + 0.11 / 10.0), 100.0);
        assert!((p - 0.0494).abs() < 0.002, "{p}");
        // Both series agree where we switch between them (λ = 1.18).
        let c = 10.0 + 0.12 + 0.011;
        let below = super::ks_p_value(1.179_999 / c, 100.0);
        let above = super::ks_p_value(1.180_001 / c, 100.0);
        assert!((below - above).abs() < 1e-5, "{below} {above}");
    }
}
