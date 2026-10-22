//! Data screening: fill missing values, detect and adjust outliers, detect seasonality.

use serde::Serialize;

/// Fill gaps by linear interpolation (flat extrapolation at the ends).
/// Returns the filled series and the indices that were filled.
pub fn fill_missing(values: &[Option<f64>]) -> (Vec<f64>, Vec<usize>) {
    let known: Vec<(usize, f64)> = values
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.filter(|x| x.is_finite()).map(|x| (i, x)))
        .collect();
    let mut filled = Vec::with_capacity(values.len());
    let mut idx = Vec::new();
    for (i, v) in values.iter().enumerate() {
        match v.filter(|x| x.is_finite()) {
            Some(x) => filled.push(x),
            None => {
                idx.push(i);
                let before = known.iter().rev().find(|(j, _)| *j < i);
                let after = known.iter().find(|(j, _)| *j > i);
                filled.push(match (before, after) {
                    (Some(&(a, ya)), Some(&(b, yb))) => {
                        ya + (yb - ya) * (i - a) as f64 / (b - a) as f64
                    }
                    (Some(&(_, y)), None) | (None, Some(&(_, y))) => y,
                    (None, None) => f64::NAN,
                });
            }
        }
    }
    (filled, idx)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OutlierRule {
    /// Mean ± k standard deviations.
    MeanSd,
    /// Median ± k · 1.4826 · median absolute deviation (robust; default).
    #[default]
    MedianMad,
    /// Median ± k · interquartile range / 1.349.
    MedianIqd,
}

/// Values outside the rule's band are clipped to the band. Returns the adjusted series and the
/// indices that were adjusted. Applied to residuals from a centered moving average so trend and
/// seasonality are not mistaken for outliers.
pub fn screen_outliers(
    y: &[f64],
    rule: OutlierRule,
    k: f64,
    season: Option<usize>,
) -> (Vec<f64>, Vec<usize>) {
    let n = y.len();
    if n < 5 {
        return (y.to_vec(), vec![]);
    }
    // Robust local expectation for each point: a Theil–Sen line through its neighbours (the
    // point itself excluded), on a window shifted to stay inside the series so trends are
    // handled at the edges and a spike cannot pull its own expectation.
    let w = season.unwrap_or(5).clamp(5, 13).min(n - 1);
    let med = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        let k = v.len();
        if k % 2 == 1 {
            v[k / 2]
        } else {
            (v[k / 2 - 1] + v[k / 2]) / 2.0
        }
    };
    let smooth: Vec<f64> = (0..n)
        .map(|i| {
            let start = i.saturating_sub(w / 2).min(n - w - 1);
            let idx: Vec<usize> = (start..=start + w).filter(|&j| j != i).collect();
            let mut slopes = Vec::new();
            for (p, &j) in idx.iter().enumerate() {
                for &k in &idx[p + 1..] {
                    slopes.push((y[k] - y[j]) / (k as f64 - j as f64));
                }
            }
            let slope = med(slopes);
            med(idx
                .iter()
                .map(|&j| y[j] - slope * (j as f64 - i as f64))
                .collect())
        })
        .collect();
    let resid: Vec<f64> = y.iter().zip(&smooth).map(|(a, b)| a - b).collect();
    let mut sorted = resid.clone();
    sorted.sort_by(f64::total_cmp);
    let q = |p: f64| sorted[((n - 1) as f64 * p).round() as usize];
    let (center, scale) = match rule {
        OutlierRule::MeanSd => {
            let m = resid.iter().sum::<f64>() / n as f64;
            (
                m,
                (resid.iter().map(|r| (r - m).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt(),
            )
        }
        OutlierRule::MedianMad => {
            let med = q(0.5);
            let mut dev: Vec<f64> = resid.iter().map(|r| (r - med).abs()).collect();
            dev.sort_by(f64::total_cmp);
            (med, 1.4826 * dev[n / 2])
        }
        OutlierRule::MedianIqd => (q(0.5), (q(0.75) - q(0.25)) / 1.349),
    };
    if !(scale > 0.0) {
        return (y.to_vec(), vec![]);
    }
    let mut out = y.to_vec();
    let mut idx = Vec::new();
    for i in 0..n {
        let z = (resid[i] - center) / scale;
        if z.abs() > k {
            idx.push(i);
            out[i] = smooth[i] + center + k.copysign(z) * scale;
        }
    }
    (out, idx)
}

/// Sample autocorrelation at lags 0..=max_lag.
pub fn acf(y: &[f64], max_lag: usize) -> Vec<f64> {
    let n = y.len();
    let m = y.iter().sum::<f64>() / n as f64;
    let c0: f64 = y.iter().map(|v| (v - m).powi(2)).sum();
    (0..=max_lag.min(n.saturating_sub(1)))
        .map(|k| {
            if c0 == 0.0 {
                0.0
            } else {
                (k..n).map(|t| (y[t] - m) * (y[t - k] - m)).sum::<f64>() / c0
            }
        })
        .collect()
}

/// Ljung–Box Q statistic over lags 1..=h.
pub fn ljung_box(resid: &[f64], h: usize) -> f64 {
    let n = resid.len() as f64;
    let r = acf(resid, h);
    n * (n + 2.0)
        * (1..r.len())
            .map(|k| r[k] * r[k] / (n - k as f64))
            .sum::<f64>()
}

#[derive(Debug, Clone, Serialize)]
pub struct Seasonality {
    /// Detected cycle length, if any.
    pub period: Option<usize>,
    /// Autocorrelation (of the differenced series) at that lag.
    pub strength: f64,
    /// The three strongest lags `(lag, autocorrelation)`.
    pub top_lags: Vec<(usize, f64)>,
}

/// Detect a seasonal cycle from autocorrelations of the first-differenced series (detrended).
/// A `hint` (e.g. 12 for monthly data) is preferred when its autocorrelation is significant.
pub fn detect_seasonality(y: &[f64], hint: Option<usize>) -> Seasonality {
    let n = y.len();
    let d: Vec<f64> = y.windows(2).map(|w| w[1] - w[0]).collect();
    let max_lag = (n / 2).min(60);
    let r = acf(&d, max_lag);
    let sig = 1.96 / (d.len() as f64).sqrt();
    let mut lags: Vec<(usize, f64)> = (2..r.len()).map(|k| (k, r[k])).collect();
    lags.sort_by(|a, b| b.1.total_cmp(&a.1));
    let top_lags: Vec<(usize, f64)> = lags.iter().take(3).copied().collect();
    let ok = |m: usize| m >= 2 && n >= 2 * m && r.get(m).is_some_and(|&v| v > sig);
    let period = match hint {
        Some(m) if ok(m) => Some(m),
        _ => lags
            .first()
            .filter(|(m, v)| *v > sig && ok(*m))
            .map(|(m, _)| *m),
    };
    Seasonality {
        period,
        strength: period.and_then(|m| r.get(m).copied()).unwrap_or(0.0),
        top_lags,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_gaps_linearly() {
        let (f, idx) = fill_missing(&[None, Some(1.0), None, None, Some(4.0), None]);
        assert_eq!(f, vec![1.0, 1.0, 2.0, 3.0, 4.0, 4.0]);
        assert_eq!(idx, vec![0, 2, 3, 5]);
    }

    #[test]
    fn clips_a_spike_but_not_the_trend() {
        let mut y: Vec<f64> = (0..40)
            .map(|i| f64::from(i) * 2.0 + (f64::from(i) * 1.3).sin())
            .collect();
        y[20] += 60.0;
        let (out, idx) = screen_outliers(&y, OutlierRule::MedianMad, 3.0, None);
        assert_eq!(idx, vec![20]);
        assert!(out[20] < y[20] - 40.0);
    }

    #[test]
    fn finds_a_monthly_cycle() {
        let y: Vec<f64> = (0..72)
            .map(|t| {
                100.0 + f64::from(t) + 20.0 * (std::f64::consts::TAU * f64::from(t) / 12.0).sin()
            })
            .collect();
        assert_eq!(detect_seasonality(&y, None).period, Some(12));
        assert_eq!(detect_seasonality(&y, Some(12)).period, Some(12));
        let flat: Vec<f64> = (0..72).map(|t| f64::from(t) * 0.5).collect();
        assert_eq!(detect_seasonality(&flat, Some(12)).period, None);
    }
}
