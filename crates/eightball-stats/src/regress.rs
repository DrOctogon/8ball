//! Regression with inference on observed data: ordinary least squares, matching statsmodels
//! `OLS` (oracles/gen_stats2.py). Categorical predictors are treatment (dummy) coded against a
//! reference level, named `column[T.level]` as patsy does.

// Index loops mirror the matrix algebra.
#![allow(clippy::needless_range_loop)]

use serde::Serialize;
use statrs::distribution::{ContinuousCDF, StudentsT};

use crate::inference::{
    ALPHA, Check, TestError, chi2_sf, f_sf, fmt_p, invalid, mean, shapiro_wilk, t_two_sided,
    too_small,
};

/// Coefficients, residual sum of squares and (XᵀX)⁻¹ of a least-squares fit.
pub type LeastSquares = (Vec<f64>, f64, Vec<Vec<f64>>);

/// Least squares of `y` on the columns `x` by Householder QR. `Err(j)` when column j is
/// (numerically) a linear combination of the columns before it, or `Err(x.len())` when there
/// are no more rows than columns.
pub fn least_squares(x: &[Vec<f64>], y: &[f64]) -> Result<LeastSquares, usize> {
    let n = y.len();
    let k = x.len();
    if k == 0 {
        return Ok((vec![], y.iter().map(|v| v * v).sum(), vec![]));
    }
    if n <= k {
        return Err(k);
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
            return Err(j);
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
    Ok((beta, rss, cov))
}

/// A predictor column, aligned with the outcome.
#[derive(Debug, Clone, PartialEq)]
pub enum Predictor {
    Numeric {
        name: String,
        values: Vec<f64>,
    },
    /// Treatment coded: one 0/1 column per level other than `reference` (default: the first
    /// level in sorted order).
    Categorical {
        name: String,
        values: Vec<String>,
        reference: Option<String>,
    },
}

/// The reference level a categorical predictor's coefficients are measured against.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reference {
    pub predictor: String,
    pub level: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Coefficient {
    /// `Intercept`, a numeric column, or `column[T.level]` for a level of a category.
    pub term: String,
    pub estimate: f64,
    pub std_error: f64,
    /// t (linear) or z (logistic).
    pub statistic: f64,
    pub p_value: f64,
    /// 95% confidence interval.
    pub ci_low: f64,
    pub ci_high: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LinearFit {
    /// `linear`.
    pub model: &'static str,
    pub outcome: String,
    pub n: usize,
    /// Rows dropped for a missing or non-numeric value (set by the data layer).
    pub missing: usize,
    pub coefficients: Vec<Coefficient>,
    pub references: Vec<Reference>,
    pub r2: f64,
    pub adj_r2: f64,
    /// Overall F test of every term but the intercept.
    pub f: f64,
    pub f_p_value: f64,
    pub df_model: f64,
    pub df_resid: f64,
    /// Residual standard error.
    pub sigma: f64,
    /// Residual checks (information only): Shapiro-Wilk normality, Breusch-Pagan constant
    /// variance.
    pub checks: Vec<Check>,
    /// Plain-language reading at the 5% level.
    pub interpretation: String,
}

struct Design {
    names: Vec<String>,
    cols: Vec<Vec<f64>>,
    references: Vec<Reference>,
}

fn design(n: usize, predictors: &[Predictor]) -> Result<Design, TestError> {
    if predictors.is_empty() {
        return Err(invalid("give at least one predictor"));
    }
    let mut d = Design {
        names: vec!["Intercept".into()],
        cols: vec![vec![1.0; n]],
        references: Vec::new(),
    };
    for p in predictors {
        match p {
            Predictor::Numeric { name, values } => {
                d.names.push(name.clone());
                d.cols.push(values.clone());
            }
            Predictor::Categorical {
                name,
                values,
                reference,
            } => {
                let mut levels: Vec<&String> = values.iter().collect();
                levels.sort();
                levels.dedup();
                if levels.len() < 2 {
                    return Err(invalid(format!(
                        "'{name}' has a single level ({}); a categorical predictor needs at least 2",
                        levels.first().map_or("none".into(), |l| format!("'{l}'"))
                    )));
                }
                let reference = match reference {
                    Some(r) if !levels.contains(&r) => {
                        return Err(invalid(format!(
                            "reference level '{r}' is not a value of '{name}' (levels: {})",
                            levels
                                .iter()
                                .map(|l| l.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        )));
                    }
                    Some(r) => r,
                    None => levels[0],
                };
                for level in levels.iter().filter(|l| **l != reference) {
                    d.names.push(format!("{name}[T.{level}]"));
                    d.cols.push(
                        values
                            .iter()
                            .map(|v| f64::from(u8::from(v == *level)))
                            .collect(),
                    );
                }
                d.references.push(Reference {
                    predictor: name.clone(),
                    level: reference.clone(),
                });
            }
        }
    }
    if let Some(bad) = d.cols.iter().position(|c| c.len() != n) {
        return Err(invalid(format!(
            "'{}' has {} values but the outcome has {n}",
            d.names[bad],
            d.cols[bad].len()
        )));
    }
    if n <= d.cols.len() {
        return Err(too_small(format!(
            "{n} complete row(s) for {} coefficients; regression needs more rows than coefficients",
            d.cols.len()
        )));
    }
    Ok(d)
}

fn singular(names: &[String], j: usize) -> TestError {
    invalid(format!(
        "the design is singular: '{}' is a linear combination of the terms before it (a duplicated or constant column, or a category that coincides with another); remove it",
        names[j]
    ))
}

fn significant_terms(coefs: &[Coefficient], describe: impl Fn(&Coefficient) -> String) -> String {
    let terms: Vec<String> = coefs
        .iter()
        .filter(|c| c.term != "Intercept" && c.p_value < ALPHA)
        .map(|c| format!("{} ({}, p = {})", c.term, describe(c), fmt_p(c.p_value)))
        .collect();
    if terms.is_empty() {
        "No term is significant at the 5% level.".into()
    } else {
        format!("Significant at the 5% level: {}.", terms.join(", "))
    }
}

/// Ordinary least squares of `y` on an intercept and the predictors.
pub fn linear(outcome: &str, y: &[f64], predictors: &[Predictor]) -> Result<LinearFit, TestError> {
    let n = y.len();
    let d = design(n, predictors)?;
    let k = d.cols.len();
    let ybar = mean(y);
    let tss: f64 = y.iter().map(|v| (v - ybar) * (v - ybar)).sum();
    if tss == 0.0 {
        return Err(invalid(format!(
            "'{outcome}' is constant; there is nothing to explain"
        )));
    }
    let (beta, rss, cov) = least_squares(&d.cols, y).map_err(|j| singular(&d.names, j))?;
    let df_resid = (n - k) as f64;
    let df_model = (k - 1) as f64;
    let s2 = rss / df_resid;
    if !(s2 > 0.0) {
        return Err(invalid(
            "the model fits every row exactly; standard errors are undefined",
        ));
    }
    let tq = StudentsT::new(0.0, 1.0, df_resid)
        .expect("df > 0")
        .inverse_cdf(1.0 - ALPHA / 2.0);
    let coefficients: Vec<Coefficient> = (0..k)
        .map(|j| {
            let se = (s2 * cov[j][j]).sqrt();
            let t = beta[j] / se;
            Coefficient {
                term: d.names[j].clone(),
                estimate: beta[j],
                std_error: se,
                statistic: t,
                p_value: t_two_sided(t, df_resid),
                ci_low: beta[j] - tq * se,
                ci_high: beta[j] + tq * se,
            }
        })
        .collect();
    let resid: Vec<f64> = (0..n)
        .map(|i| y[i] - (0..k).map(|j| beta[j] * d.cols[j][i]).sum::<f64>())
        .collect();
    let r2 = 1.0 - rss / tss;
    let adj_r2 = 1.0 - (1.0 - r2) * (n as f64 - 1.0) / df_resid;
    let f = ((tss - rss) / df_model) / s2;
    let f_p_value = f_sf(f, df_model, df_resid);
    let mut checks: Vec<Check> = residual_normality(&resid).into_iter().collect();
    checks.extend(breusch_pagan(&d.cols, &resid));
    let verdict = if f_p_value < ALPHA {
        "statistically significant"
    } else {
        "not statistically significant"
    };
    let interpretation = format!(
        "The model explains {:.1}% of the variance in '{outcome}' (adjusted R² = {adj_r2:.3}); the F test is {verdict} at the 5% level (p = {}). {}",
        100.0 * r2,
        fmt_p(f_p_value),
        significant_terms(&coefficients, |c| format!("estimate {:+.4}", c.estimate))
    );
    Ok(LinearFit {
        model: "linear",
        outcome: outcome.into(),
        n,
        missing: 0,
        coefficients,
        references: d.references,
        r2,
        adj_r2,
        f,
        f_p_value,
        df_model,
        df_resid,
        sigma: s2.sqrt(),
        checks,
        interpretation,
    })
}

fn residual_normality(resid: &[f64]) -> Option<Check> {
    // shortcut: skipped above 5000 rows, as for the tests (scipy's p is unreliable there).
    if resid.len() > 5000 {
        return None;
    }
    let (w, p) = shapiro_wilk(resid).ok()?;
    let passed = p >= ALPHA;
    Some(Check {
        check: "normality",
        method: "Shapiro-Wilk",
        sample: Some("residuals".into()),
        statistic: w,
        p_value: Some(p),
        passed,
        message: if passed {
            format!(
                "the residuals are consistent with a normal distribution (p = {})",
                fmt_p(p)
            )
        } else {
            format!(
                "the residuals depart from normality (p = {}); p-values and intervals are approximate in small samples",
                fmt_p(p)
            )
        },
    })
}

/// Koenker's (studentized) Breusch–Pagan test: n·R² of the squared residuals on the design.
fn breusch_pagan(cols: &[Vec<f64>], resid: &[f64]) -> Option<Check> {
    let e2: Vec<f64> = resid.iter().map(|e| e * e).collect();
    let m = mean(&e2);
    let tss: f64 = e2.iter().map(|v| (v - m) * (v - m)).sum();
    let (_, rss, _) = least_squares(cols, &e2).ok()?;
    if !(tss > 0.0) {
        return None;
    }
    let lm = resid.len() as f64 * (1.0 - rss / tss);
    let p = chi2_sf(lm, (cols.len() - 1) as f64);
    let passed = p >= ALPHA;
    Some(Check {
        check: "constant_variance",
        method: "Breusch-Pagan (Koenker)",
        sample: None,
        statistic: lm,
        p_value: Some(p),
        passed,
        message: if passed {
            format!(
                "the residual spread does not depend on the predictors (p = {})",
                fmt_p(p)
            )
        } else {
            format!(
                "the residual spread changes with the predictors (p = {}); standard errors may be off",
                fmt_p(p)
            )
        },
    })
}
