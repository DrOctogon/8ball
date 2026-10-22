//! Post-run analysis: rank correlation sensitivity, process capability, precision checks.

use eightball_model::{PrecisionStat, PrecisionTarget, SpecLimits};
use eightball_stats::{Summary, percentile};
use serde::Serialize;

/// Ranks (1-based) with ties given their average rank.
pub fn ranks(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_unstable_by(|&a, &b| x[a].total_cmp(&x[b]));
    let mut r = vec![0.0; n];
    let mut i = 0;
    while i < n {
        let mut j = i;
        while j + 1 < n && x[idx[j + 1]] == x[idx[i]] {
            j += 1;
        }
        let avg = (i + j) as f64 / 2.0 + 1.0;
        for &k in &idx[i..=j] {
            r[k] = avg;
        }
        i = j + 1;
    }
    r
}

pub fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        let (dx, dy) = (x - ma, y - mb);
        sab += dx * dy;
        saa += dx * dx;
        sbb += dy * dy;
    }
    if saa == 0.0 || sbb == 0.0 {
        0.0
    } else {
        sab / (saa * sbb).sqrt()
    }
}

/// Spearman rank correlation; NaN pairs are dropped.
pub fn spearman(a: &[f64], b: &[f64]) -> f64 {
    let (fa, fb): (Vec<f64>, Vec<f64>) = a
        .iter()
        .zip(b)
        .filter(|(x, y)| !x.is_nan() && !y.is_nan())
        .map(|(x, y)| (*x, *y))
        .unzip();
    if fa.len() < 3 {
        return 0.0;
    }
    pearson(&ranks(&fa), &ranks(&fb))
}

#[derive(Debug, Clone, Serialize)]
pub struct Sensitivity {
    pub assumption: String,
    /// Spearman rank correlation between the assumption and the output.
    pub rank_correlation: f64,
    /// Crystal Ball "contribution to variance": ρ² / Σρ², signed by ρ.
    pub contribution_to_variance: f64,
}

/// Precomputed ranks for sensitivity analysis. Series containing NaN are ranked lazily
/// per pair (NaN pairs dropped); clean series are ranked once.
pub struct Ranked<'a> {
    pub name: String,
    values: &'a [f64],
    ranks: Option<Vec<f64>>,
}

impl<'a> Ranked<'a> {
    pub fn new(name: String, values: &'a [f64]) -> Self {
        let ranks = values.iter().all(|v| !v.is_nan()).then(|| ranks(values));
        Ranked {
            name,
            values,
            ranks,
        }
    }

    fn rho(&self, other: &Ranked) -> f64 {
        match (&self.ranks, &other.ranks) {
            (Some(a), Some(b)) if a.len() >= 3 => pearson(a, b),
            _ => spearman(self.values, other.values),
        }
    }
}

/// Sensitivity of `output` to each assumption, sorted by absolute contribution.
pub fn sensitivity(output: &Ranked, assumptions: &[Ranked]) -> Vec<Sensitivity> {
    let rhos: Vec<f64> = assumptions.iter().map(|a| a.rho(output)).collect();
    let total: f64 = rhos.iter().map(|r| r * r).sum();
    let mut out: Vec<Sensitivity> = assumptions
        .iter()
        .zip(&rhos)
        .map(|(a, &r)| Sensitivity {
            assumption: a.name.clone(),
            rank_correlation: r,
            contribution_to_variance: if total > 0.0 {
                r.signum() * r * r / total
            } else {
                0.0
            },
        })
        .collect();
    out.sort_by(|a, b| {
        b.contribution_to_variance
            .abs()
            .total_cmp(&a.contribution_to_variance.abs())
    });
    out
}

/// Process capability metrics (Crystal Ball / Six Sigma conventions; long-term, so Cp ≡ Pp).
#[derive(Debug, Clone, Serialize, Default)]
pub struct Capability {
    pub lsl: Option<f64>,
    pub usl: Option<f64>,
    pub target: Option<f64>,
    pub cp: Option<f64>,
    pub cpk_lower: Option<f64>,
    pub cpk_upper: Option<f64>,
    pub cpk: Option<f64>,
    pub cpm: Option<f64>,
    pub z_lsl: Option<f64>,
    pub z_usl: Option<f64>,
    /// Fraction of trials below LSL / above USL (observed).
    pub p_below: Option<f64>,
    pub p_above: Option<f64>,
    pub p_total: f64,
    pub ppm_below: Option<f64>,
    pub ppm_above: Option<f64>,
    pub ppm_total: f64,
}

pub fn capability(sorted: &[f64], s: &Summary, spec: &SpecLimits) -> Capability {
    let (mu, sd) = (s.mean, s.std);
    let n = sorted.len() as f64;
    let p_below = spec
        .lsl
        .map(|l| sorted.partition_point(|&v| v < l) as f64 / n);
    let p_above = spec
        .usl
        .map(|u| (sorted.len() - sorted.partition_point(|&v| v <= u)) as f64 / n);
    let cpk_lower = spec.lsl.map(|l| (mu - l) / (3.0 * sd));
    let cpk_upper = spec.usl.map(|u| (u - mu) / (3.0 * sd));
    let p_total = p_below.unwrap_or(0.0) + p_above.unwrap_or(0.0);
    Capability {
        lsl: spec.lsl,
        usl: spec.usl,
        target: spec.target,
        cp: spec.lsl.zip(spec.usl).map(|(l, u)| (u - l) / (6.0 * sd)),
        cpk_lower,
        cpk_upper,
        cpk: match (cpk_lower, cpk_upper) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        },
        cpm: match (spec.lsl, spec.usl, spec.target) {
            (Some(l), Some(u), Some(t)) => {
                Some((u - l) / (6.0 * (sd * sd + (mu - t).powi(2)).sqrt()))
            }
            _ => None,
        },
        z_lsl: spec.lsl.map(|l| (mu - l) / sd),
        z_usl: spec.usl.map(|u| (u - mu) / sd),
        p_below,
        p_above,
        p_total,
        ppm_below: p_below.map(|p| p * 1e6),
        ppm_above: p_above.map(|p| p * 1e6),
        ppm_total: p_total * 1e6,
    }
}

/// Two-sided normal quantile for a confidence level.
pub fn z_for(confidence: f64) -> f64 {
    use eightball_model::Distribution;
    let n = eightball_stats::Dist::from_model(
        &Distribution::Normal {
            mean: 0.0.into(),
            sd: 1.0.into(),
        },
        None,
    )
    .expect("normal");
    n.ppf(0.5 + confidence / 2.0)
}

/// Confidence-interval half width for a statistic of a sorted sample.
pub fn half_width(sorted: &[f64], s: &Summary, target: &PrecisionTarget, z: f64) -> f64 {
    let n = sorted.len() as f64;
    match target.stat {
        PrecisionStat::Mean => z * s.std / n.sqrt(),
        // Normal-theory approximation; adequate for a stopping rule.
        PrecisionStat::Std => z * s.std / (2.0 * (n - 1.0)).sqrt(),
        PrecisionStat::Percentile => {
            // Distribution-free order-statistic interval.
            let p = target.p.unwrap_or(0.5);
            let d = z * (n * p * (1.0 - p)).sqrt() / n;
            (percentile(sorted, (p + d).min(1.0)) - percentile(sorted, (p - d).max(0.0))) / 2.0
        }
    }
}

/// Whether a target's precision requirement is met.
pub fn precision_met(sorted: &[f64], s: &Summary, target: &PrecisionTarget, z: f64) -> bool {
    let hw = half_width(sorted, s, target, z);
    let value = match target.stat {
        PrecisionStat::Mean => s.mean,
        PrecisionStat::Std => s.std,
        PrecisionStat::Percentile => percentile(sorted, target.p.unwrap_or(0.5)),
    };
    let abs_ok = target.absolute_half_width.is_none_or(|a| hw <= a);
    let rel_ok = target
        .relative_half_width
        .is_none_or(|r| hw <= r * value.abs());
    hw.is_finite() && abs_ok && rel_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_average_ties() {
        assert_eq!(ranks(&[10.0, 20.0, 10.0, 30.0]), vec![1.5, 3.0, 1.5, 4.0]);
    }

    #[test]
    fn spearman_is_rank_based() {
        let a: Vec<f64> = (1..=50).map(f64::from).collect();
        let b: Vec<f64> = a.iter().map(|x| x.powi(3)).collect();
        assert!((spearman(&a, &b) - 1.0).abs() < 1e-12);
        let c: Vec<f64> = a.iter().map(|x| -x.exp()).collect();
        assert!((spearman(&a, &c) + 1.0).abs() < 1e-12);
    }

    #[test]
    fn capability_one_sided() {
        let v: Vec<f64> = (0..1000).map(|i| f64::from(i) / 10.0).collect();
        let s = Summary::from_sorted(&v).unwrap();
        let c = capability(
            &v,
            &s,
            &SpecLimits {
                lsl: None,
                usl: Some(96.0),
                target: None,
            },
        );
        assert!(c.cp.is_none() && c.cpk == c.cpk_upper);
        assert!((c.p_above.unwrap() - 0.039).abs() < 1e-12);
    }
}
