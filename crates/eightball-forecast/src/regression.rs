//! Multiple linear regression (Crystal Ball Predictor's "Multiple Linear Regression"):
//! standard, forward stepwise and iterative stepwise selection, lagged regressors, coefficient
//! statistics, and variance inflation factors.

// Index loops mirror the matrix algebra.
#![allow(clippy::needless_range_loop)]

use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, FisherSnedecor, StudentsT};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Selection {
    /// All regressors.
    #[default]
    Standard,
    /// Add the most significant regressor while it helps.
    Forward,
    /// Forward steps, each followed by removing regressors that became insignificant.
    Iterative,
}

impl Selection {
    pub fn label(self) -> &'static str {
        match self {
            Selection::Standard => "Standard regression",
            Selection::Forward => "Forward stepwise regression",
            Selection::Iterative => "Iterative stepwise regression",
        }
    }
}

/// Settings, with Crystal Ball Predictor's defaults.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub selection: Selection,
    pub constant: bool,
    /// Stop stepwise when R² (or adjusted R²) improves by less than this; `None` disables.
    pub r2_threshold: Option<f64>,
    pub adjusted_r2: bool,
    /// Stop stepwise when the entering regressor's partial-F p-value exceeds this; `None`
    /// disables (Predictor's default).
    pub p_add: Option<f64>,
    /// Iterative stepwise: remove regressors whose partial-F p-value exceeds this.
    pub p_remove: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            selection: Selection::Standard,
            constant: true,
            r2_threshold: Some(0.001),
            adjusted_r2: false,
            p_add: None,
            p_remove: 0.1,
        }
    }
}

/// A regressor: its values aligned with the dependent series, used `lag` periods later.
#[derive(Debug, Clone)]
pub struct Regressor {
    pub name: String,
    pub values: Vec<f64>,
    pub lag: usize,
}

impl Regressor {
    /// Label of the term, e.g. `permits (lag 1)`.
    pub fn term(&self) -> String {
        if self.lag == 0 {
            self.name.clone()
        } else {
            format!("{} (lag {})", self.name, self.lag)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Coefficient {
    /// `const` for the intercept.
    pub term: String,
    /// Index into the regressor list (`None` for the intercept).
    pub regressor: Option<usize>,
    pub value: f64,
    pub std_error: f64,
    pub t: f64,
    pub p: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vif: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fit {
    pub settings: Settings,
    pub coefficients: Vec<Coefficient>,
    pub r2: f64,
    pub adj_r2: f64,
    /// Residual standard error.
    pub sigma: f64,
    pub f: f64,
    pub f_p: f64,
    pub durbin_watson: f64,
    /// Observations used (rows with every lagged value available).
    pub n: usize,
    /// First row of y used (the largest lag).
    pub start: usize,
    /// Regressors considered but left out by stepwise selection.
    pub excluded: Vec<String>,
}

/// Least squares by Householder QR. Returns coefficients, residual sum of squares and
/// (XᵀX)⁻¹, or `None` when X is rank deficient.
fn ols(x: &[Vec<f64>], y: &[f64]) -> Option<(Vec<f64>, f64, Vec<Vec<f64>>)> {
    let n = y.len();
    let k = x.len();
    if k == 0 {
        return Some((vec![], y.iter().map(|v| v * v).sum(), vec![]));
    }
    if n <= k {
        return None;
    }
    // Column-major copy of X; R overwrites it.
    let mut a: Vec<Vec<f64>> = x.to_vec();
    let mut b = y.to_vec();
    let scale: f64 = a
        .iter()
        .flat_map(|c| c.iter())
        .fold(0.0f64, |m, v| m.max(v.abs()))
        .max(1e-300);
    for j in 0..k {
        let norm = (j..n).map(|i| a[j][i] * a[j][i]).sum::<f64>().sqrt();
        if norm <= 1e-11 * scale * (n as f64).sqrt() {
            return None;
        }
        let alpha = if a[j][j] > 0.0 { -norm } else { norm };
        let mut v: Vec<f64> = (j..n).map(|i| a[j][i]).collect();
        v[0] -= alpha;
        let vnorm2: f64 = v.iter().map(|x| x * x).sum();
        if vnorm2 > 0.0 {
            for c in j..k {
                let dot: f64 = (j..n).map(|i| v[i - j] * a[c][i]).sum::<f64>() * 2.0 / vnorm2;
                for i in j..n {
                    a[c][i] -= dot * v[i - j];
                }
            }
            let dot: f64 = (j..n).map(|i| v[i - j] * b[i]).sum::<f64>() * 2.0 / vnorm2;
            for i in j..n {
                b[i] -= dot * v[i - j];
            }
        }
    }
    // Back-substitute R β = Qᵀy.
    let mut beta = vec![0.0; k];
    for j in (0..k).rev() {
        let mut s = b[j];
        for c in j + 1..k {
            s -= a[c][j] * beta[c];
        }
        beta[j] = s / a[j][j];
    }
    let rss: f64 = b[k..].iter().map(|v| v * v).sum();
    // R⁻¹ (upper triangular), then (XᵀX)⁻¹ = R⁻¹ R⁻ᵀ.
    let mut rinv = vec![vec![0.0; k]; k];
    for j in 0..k {
        rinv[j][j] = 1.0 / a[j][j];
        for i in (0..j).rev() {
            let s: f64 = (i + 1..=j).map(|c| a[c][i] * rinv[c][j]).sum();
            rinv[i][j] = -s / a[i][i];
        }
    }
    let mut cov = vec![vec![0.0; k]; k];
    for i in 0..k {
        for j in 0..k {
            cov[i][j] = (i.max(j)..k).map(|c| rinv[i][c] * rinv[j][c]).sum();
        }
    }
    Some((beta, rss, cov))
}

struct Design {
    y: Vec<f64>,
    /// Lagged regressor columns over the used rows.
    cols: Vec<Vec<f64>>,
    start: usize,
}

fn design(y: &[f64], regs: &[Regressor]) -> Design {
    let start = regs.iter().map(|r| r.lag).max().unwrap_or(0);
    let n = y.len();
    let cols = regs
        .iter()
        .map(|r| {
            (start..n)
                .map(|t| r.values.get(t - r.lag).copied().unwrap_or(f64::NAN))
                .collect()
        })
        .collect();
    Design {
        y: y[start.min(n)..].to_vec(),
        cols,
        start,
    }
}

/// Residual sum of squares for a subset of regressors.
fn rss_of(d: &Design, subset: &[usize], constant: bool) -> Option<f64> {
    let mut x: Vec<Vec<f64>> = Vec::new();
    if constant {
        x.push(vec![1.0; d.y.len()]);
    }
    x.extend(subset.iter().map(|&i| d.cols[i].clone()));
    ols(&x, &d.y).map(|r| r.1)
}

fn r2_from(rss: f64, tss: f64, n: usize, k: usize, adjusted: bool) -> f64 {
    let r2 = 1.0 - rss / tss;
    if adjusted && n > k + 1 {
        1.0 - (1.0 - r2) * (n as f64 - 1.0) / (n - k) as f64
    } else {
        r2
    }
}

fn f_sf(f: f64, d1: f64, d2: f64) -> f64 {
    if !(f.is_finite()) || d1 <= 0.0 || d2 <= 0.0 {
        return f64::NAN;
    }
    FisherSnedecor::new(d1, d2)
        .map(|d| d.sf(f.max(0.0)))
        .unwrap_or(f64::NAN)
}

/// Fit y on the regressors (rows with missing lagged values are dropped).
pub fn fit(y: &[f64], regs: &[Regressor], settings: &Settings) -> Option<Fit> {
    let d = design(y, regs);
    let n = d.y.len();
    let c = usize::from(settings.constant);
    let tss = if settings.constant {
        let m = d.y.iter().sum::<f64>() / n.max(1) as f64;
        d.y.iter().map(|v| (v - m).powi(2)).sum::<f64>()
    } else {
        d.y.iter().map(|v| v * v).sum::<f64>()
    };
    if n < regs.len() + c + 2 || !(tss > 0.0) || d.cols.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    let all: Vec<usize> = (0..regs.len()).collect();
    let subset: Vec<usize> = match settings.selection {
        Selection::Standard => all.clone(),
        Selection::Forward | Selection::Iterative => {
            let mut chosen: Vec<usize> = Vec::new();
            let mut rss = rss_of(&d, &chosen, settings.constant)?;
            let mut removed_last: Option<usize> = None;
            for _ in 0..4 * regs.len() + 4 {
                // Best regressor to enter: the largest partial F.
                let cand = all
                    .iter()
                    .filter(|i| !chosen.contains(i) && Some(**i) != removed_last)
                    .filter_map(|&i| {
                        let mut s = chosen.clone();
                        s.push(i);
                        rss_of(&d, &s, settings.constant).map(|r| (i, r))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                let Some((i, new_rss)) = cand else { break };
                let k_new = chosen.len() + 1 + c;
                let df = n as f64 - k_new as f64;
                let f = (rss - new_rss) / (new_rss / df);
                let p = f_sf(f, 1.0, df);
                let gain = r2_from(new_rss, tss, n, k_new, settings.adjusted_r2)
                    - r2_from(rss, tss, n, k_new - 1, settings.adjusted_r2);
                let stop_r2 = settings.r2_threshold.is_some_and(|t| gain < t);
                let stop_f = settings.p_add.is_some_and(|pa| !(p <= pa));
                if stop_r2 || stop_f {
                    break;
                }
                chosen.push(i);
                rss = new_rss;
                removed_last = None;
                if settings.selection == Selection::Iterative && chosen.len() > 1 {
                    // Drop the least significant regressor if it no longer earns its place.
                    let df = n as f64 - (chosen.len() + c) as f64;
                    let worst = chosen
                        .iter()
                        .filter_map(|&j| {
                            let s: Vec<usize> =
                                chosen.iter().copied().filter(|&x| x != j).collect();
                            rss_of(&d, &s, settings.constant)
                                .map(|r| (j, f_sf((r - rss) / (rss / df), 1.0, df), r))
                        })
                        .max_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some((j, p, r)) = worst
                        && p > settings.p_remove
                        && j != i
                    {
                        chosen.retain(|&x| x != j);
                        rss = r;
                        removed_last = Some(j);
                    }
                }
            }
            chosen.sort_unstable();
            chosen
        }
    };
    let mut x: Vec<Vec<f64>> = Vec::new();
    if settings.constant {
        x.push(vec![1.0; n]);
    }
    x.extend(subset.iter().map(|&i| d.cols[i].clone()));
    let (beta, rss, cov) = ols(&x, &d.y)?;
    let k = beta.len();
    let df = (n - k) as f64;
    let s2 = rss / df;
    let tdist = StudentsT::new(0.0, 1.0, df).ok()?;
    let vif = |pos: usize| -> Option<f64> {
        // Regress this column on the other regressors (with the intercept, as statsmodels).
        let target = &x[pos];
        let others: Vec<Vec<f64>> = (0..k).filter(|&j| j != pos).map(|j| x[j].clone()).collect();
        let (_, r, _) = ols(&others, target)?;
        let m = target.iter().sum::<f64>() / n as f64;
        let t: f64 = if settings.constant {
            target.iter().map(|v| (v - m).powi(2)).sum()
        } else {
            target.iter().map(|v| v * v).sum()
        };
        Some(1.0 / (r / t))
    };
    let coefficients = (0..k)
        .map(|j| {
            let se = (s2 * cov[j][j]).sqrt();
            let t = beta[j] / se;
            let is_const = settings.constant && j == 0;
            let reg = if is_const { None } else { Some(subset[j - c]) };
            Coefficient {
                term: reg.map_or_else(|| "const".to_string(), |r| regs[r].term()),
                regressor: reg,
                value: beta[j],
                std_error: se,
                t,
                p: 2.0 * tdist.sf(t.abs()),
                vif: if is_const || k - c < 2 { None } else { vif(j) },
            }
        })
        .collect();
    let resid: Vec<f64> = (0..n)
        .map(|i| d.y[i] - (0..k).map(|j| beta[j] * x[j][i]).sum::<f64>())
        .collect();
    let dw = resid.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f64>() / rss;
    let r2 = 1.0 - rss / tss;
    let df_model = (k - c) as f64;
    let f = ((tss - rss) / df_model) / s2;
    Some(Fit {
        settings: *settings,
        coefficients,
        r2,
        adj_r2: 1.0 - (1.0 - r2) * (n as f64 - c as f64) / df,
        sigma: s2.sqrt(),
        f,
        f_p: f_sf(f, df_model, df),
        durbin_watson: dw,
        n,
        start: d.start,
        excluded: all
            .iter()
            .filter(|i| !subset.contains(i))
            .map(|&i| regs[i].term())
            .collect(),
    })
}

/// Value of the regression at row `t` of the dependent series, given each regressor's full
/// value series (history followed by forecasts); `NaN` when a lagged value is missing.
pub fn predict_at(fit: &Fit, regs: &[Regressor], values: &[&[f64]], t: usize) -> f64 {
    fit.coefficients
        .iter()
        .map(|c| match c.regressor {
            None => c.value,
            Some(i) => match t.checked_sub(regs[i].lag) {
                Some(s) => c.value * values[i].get(s).copied().unwrap_or(f64::NAN),
                None => f64::NAN,
            },
        })
        .sum()
}
