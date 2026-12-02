//! Descriptive statistics of a sample (forecast charts, statistics view, process capability).

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    pub count: usize,
    pub mean: f64,
    pub median: f64,
    pub std: f64,
    pub variance: f64,
    pub skewness: f64,
    /// Excess kurtosis is not used; this is regular kurtosis (normal = 3), as in Crystal Ball.
    pub kurtosis: f64,
    pub coeff_of_variation: f64,
    pub min: f64,
    pub max: f64,
    pub range: f64,
    /// Standard error of the mean.
    pub mean_std_error: f64,
}

/// Sort ascending, dropping NaNs. Returns the number of NaNs dropped.
pub fn sort_finite(values: &mut Vec<f64>) -> usize {
    let before = values.len();
    values.retain(|v| !v.is_nan());
    values.sort_unstable_by(f64::total_cmp);
    before - values.len()
}

/// Percentile with linear interpolation between order statistics (Excel PERCENTILE.INC / NumPy default).
/// `sorted` must be ascending and non-empty; `p` in [0, 1].
pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    let n = sorted.len();
    if n == 1 {
        return sorted[0];
    }
    let h = p.clamp(0.0, 1.0) * (n - 1) as f64;
    let i = h.floor() as usize;
    if i + 1 >= n {
        return sorted[n - 1];
    }
    sorted[i] + (h - i as f64) * (sorted[i + 1] - sorted[i])
}

/// Fraction of values in `[min, max]` (either side open when `None`): Crystal Ball "certainty".
pub fn certainty(sorted: &[f64], min: Option<f64>, max: Option<f64>) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let lo = min.map_or(0, |m| sorted.partition_point(|&v| v < m));
    let hi = max.map_or(sorted.len(), |m| sorted.partition_point(|&v| v <= m));
    hi.saturating_sub(lo) as f64 / sorted.len() as f64
}

/// Value at Risk and Conditional VaR (expected shortfall) of the bad tail, in the sample's own
/// units. Lower tail: VaR is the `1 - confidence` quantile and CVaR the mean of the worst
/// `floor((1 - confidence)(n - 1)) + 1` values (the rule empyrical uses). `upper` mirrors it.
/// `sorted` must be ascending and NaN-free; `(NaN, NaN)` when empty.
pub fn tail_risk(sorted: &[f64], confidence: f64, upper: bool) -> (f64, f64) {
    let n = sorted.len();
    if n == 0 {
        return (f64::NAN, f64::NAN);
    }
    let p = 1.0 - confidence;
    // 1e-9: `1 - 0.9` is just below 0.1, which would drop a boundary point from the tail.
    let k = ((p * (n - 1) as f64 + 1e-9).floor() as usize).min(n - 1) + 1;
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    if upper {
        (percentile(sorted, confidence), mean(&sorted[n - k..]))
    } else {
        (percentile(sorted, p), mean(&sorted[..k]))
    }
}

/// Largest decline from a running peak to a later value, in the path's own units (0 when the
/// path never falls). The first value is the first peak. NaN when the path is empty or
/// contains a NaN.
pub fn max_drawdown(path: &[f64]) -> f64 {
    if path.is_empty() || path.iter().any(|v| v.is_nan()) {
        return f64::NAN;
    }
    let mut peak = f64::NEG_INFINITY;
    let mut worst: f64 = 0.0;
    for &x in path {
        peak = peak.max(x);
        worst = worst.max(peak - x);
    }
    worst
}

impl Summary {
    /// Summary of an ascending, NaN-free sample. `None` when empty.
    pub fn from_sorted(sorted: &[f64]) -> Option<Summary> {
        let n = sorted.len();
        if n == 0 {
            return None;
        }
        let nf = n as f64;
        let mean = sorted.iter().sum::<f64>() / nf;
        let (mut m2, mut m3, mut m4) = (0.0, 0.0, 0.0);
        for &x in sorted {
            let d = x - mean;
            let d2 = d * d;
            m2 += d2;
            m3 += d2 * d;
            m4 += d2 * d2;
        }
        let variance = if n > 1 { m2 / (nf - 1.0) } else { 0.0 };
        let (pm2, pm3, pm4) = (m2 / nf, m3 / nf, m4 / nf);
        let skewness = if pm2 > 0.0 { pm3 / pm2.powf(1.5) } else { 0.0 };
        let kurtosis = if pm2 > 0.0 { pm4 / (pm2 * pm2) } else { 0.0 };
        let std = variance.sqrt();
        Some(Summary {
            count: n,
            mean,
            median: percentile(sorted, 0.5),
            std,
            variance,
            skewness,
            kurtosis,
            coeff_of_variation: if mean != 0.0 {
                std / mean.abs()
            } else {
                f64::NAN
            },
            min: sorted[0],
            max: sorted[n - 1],
            range: sorted[n - 1] - sorted[0],
            mean_std_error: std / nf.sqrt(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_stats() {
        let mut v = vec![4.0, 1.0, f64::NAN, 3.0, 2.0];
        assert_eq!(sort_finite(&mut v), 1);
        let s = Summary::from_sorted(&v).unwrap();
        assert_eq!(
            (s.count, s.mean, s.median, s.min, s.max),
            (4, 2.5, 2.5, 1.0, 4.0)
        );
        assert!((s.variance - 5.0 / 3.0).abs() < 1e-12);
        assert_eq!(percentile(&v, 0.25), 1.75);
        assert_eq!(certainty(&v, Some(2.0), None), 0.75);
        assert_eq!(certainty(&v, Some(2.0), Some(3.0)), 0.5);
        assert_eq!(certainty(&v, None, None), 1.0);
    }
}
