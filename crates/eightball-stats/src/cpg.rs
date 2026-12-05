//! Consumer-goods sales analytics on a sales history in time order: price elasticity by log-log
//! least squares, and promotion lift against a regression baseline fitted to the unpromoted
//! periods. Both rest on [`regress::linear`] and match statsmodels `OLS` (oracles/gen_cpg.py).

use serde::Serialize;
use statrs::distribution::{ContinuousCDF, StudentsT};

use crate::inference::{ALPHA, TestError, invalid, mean, too_small};
use crate::regress::{self, Coefficient, LinearFit, Predictor};

/// Term of ln(price) in the elasticity regression.
pub const LOG_PRICE: &str = "log_price";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ElasticityFit {
    /// The ln(price) coefficient: % change in units per 1% change in price.
    pub elasticity: Coefficient,
    pub n: usize,
    /// Rows dropped for a missing value (set by the data layer).
    pub missing: usize,
    /// The whole regression of `log_units` (every term, R², F test, residual checks).
    pub regression: LinearFit,
    pub interpretation: String,
}

/// OLS of ln(units) on an intercept, ln(price) and `controls` (promotion, seasonality,
/// holidays). `labels` name the rows in errors. Units and prices must be positive.
pub fn elasticity(
    labels: &[String],
    units: &[f64],
    price: &[f64],
    controls: Vec<Predictor>,
) -> Result<ElasticityFit, TestError> {
    for (what, v) in [("units", units), ("price", price)] {
        if let Some(i) = v.iter().position(|x| !(*x > 0.0)) {
            return Err(invalid(format!(
                "{what} must be > 0 for a log-log fit, but period {} has {}; drop those periods first (a prepare step such as `filter: {{expr: {what} > 0}}`)",
                labels[i], v[i]
            )));
        }
    }
    let y: Vec<f64> = units.iter().map(|u| u.ln()).collect();
    let mut predictors = vec![Predictor::Numeric {
        name: LOG_PRICE.into(),
        values: price.iter().map(|p| p.ln()).collect(),
    }];
    predictors.extend(controls);
    let regression = regress::linear("log_units", &y, &predictors)?;
    let e = regression.coefficients[1].clone();
    let kind = if e.ci_high < -1.0 {
        "elastic (a price cut grows revenue)"
    } else if e.ci_low > -1.0 {
        "inelastic (a price cut loses revenue)"
    } else {
        "not distinguishable from unit elasticity at the 95% level"
    };
    let interpretation = format!(
        "A 1% higher price changes units sold by {:+.2}% (95% CI {:+.2}% to {:+.2}%); demand is {kind}. The model explains {:.1}% of the variance in log units.",
        e.estimate,
        e.ci_low,
        e.ci_high,
        100.0 * regression.r2
    );
    Ok(ElasticityFit {
        elasticity: e,
        n: y.len(),
        missing: 0,
        regression,
        interpretation,
    })
}

/// A mean over promotions with its standard error and t interval.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Average {
    pub estimate: f64,
    pub std_error: f64,
    /// Degrees of freedom of the t interval (promotions − 1).
    pub df: f64,
    /// 95% confidence interval.
    pub ci_low: f64,
    pub ci_high: f64,
    /// Promotions averaged.
    pub n: usize,
}

fn average(v: &[f64]) -> Option<Average> {
    let n = v.len();
    if n < 2 {
        return None;
    }
    let m = mean(v);
    let sd = (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (n - 1) as f64).sqrt();
    let se = sd / (n as f64).sqrt();
    let df = (n - 1) as f64;
    let tq = StudentsT::new(0.0, 1.0, df)
        .expect("df > 0")
        .inverse_cdf(1.0 - ALPHA / 2.0);
    Some(Average {
        estimate: m,
        std_error: se,
        df,
        ci_low: m - tq * se,
        ci_high: m + tq * se,
        n,
    })
}

/// One promotion: a run of consecutive promoted periods.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Promotion {
    pub start: String,
    pub end: String,
    pub periods: usize,
    pub units: f64,
    pub baseline: f64,
    /// units / baseline − 1 over the promotion's periods.
    pub lift: f64,
    /// Periods after the promotion measured for the dip (up to `dip_periods`, stopping at the
    /// next promotion or the end of the data).
    pub dip_periods: usize,
    /// units / baseline − 1 over those periods (negative = pantry loading).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dip: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LiftFit {
    pub n: usize,
    /// Rows dropped for a missing value (set by the data layer).
    pub missing: usize,
    pub promotions: Vec<Promotion>,
    /// Mean of the promotions' lifts with a t interval over promotions.
    pub average_lift: Average,
    /// Mean post-promotion dip over the promotions that have one (at least 2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub average_dip: Option<Average>,
    pub dip_periods: usize,
    /// Periods the baseline is fitted to: not promoted and not within `dip_periods` after one.
    pub baseline_periods: usize,
    /// The baseline regression of `units` on those periods.
    pub baseline: LinearFit,
    pub interpretation: String,
}

/// Promotion lift: OLS of units on an intercept and `controls` (trend, seasonality, holidays;
/// full length) over the clean periods, predicted for every period; each run of promoted
/// periods is a promotion whose lift is units / baseline − 1, and the `dip_periods` after it
/// measure the post-promotion dip the same way.
pub fn lift(
    labels: &[String],
    units: &[f64],
    promoted: &[bool],
    controls: Vec<Predictor>,
    dip_periods: usize,
) -> Result<LiftFit, TestError> {
    if controls.is_empty() {
        return Err(invalid(
            "the baseline needs at least one term: keep the trend or add seasonality or holidays",
        ));
    }
    let n = units.len();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for i in (0..n).filter(|&i| promoted[i]) {
        match runs.last_mut() {
            Some((_, end)) if *end + 1 == i => *end = i,
            _ => runs.push((i, i)),
        }
    }
    if runs.len() < 2 {
        return Err(too_small(format!(
            "{} promotion(s) found; lift needs at least 2 runs of promoted periods for an average with a confidence interval",
            runs.len()
        )));
    }
    let mut clean: Vec<bool> = promoted.iter().map(|p| !p).collect();
    for &(_, end) in &runs {
        for c in clean.iter_mut().skip(end + 1).take(dip_periods) {
            *c = false;
        }
    }
    let keep = |v: &[f64]| -> Vec<f64> { (0..n).filter(|&i| clean[i]).map(|i| v[i]).collect() };
    let fit_predictors: Vec<Predictor> = controls
        .iter()
        .map(|p| match p {
            Predictor::Numeric { name, values } => Predictor::Numeric {
                name: name.clone(),
                values: keep(values),
            },
            Predictor::Categorical {
                name,
                values,
                reference,
            } => Predictor::Categorical {
                name: name.clone(),
                values: (0..n)
                    .filter(|&i| clean[i])
                    .map(|i| values[i].clone())
                    .collect(),
                reference: reference.clone(),
            },
        })
        .collect();
    let baseline = regress::linear("units", &keep(units), &fit_predictors)
        .map_err(|e| invalid(format!("baseline: {e}")))?;
    let coef = |term: &str| {
        baseline
            .coefficients
            .iter()
            .find(|c| c.term == term)
            .map(|c| c.estimate)
    };
    let mut predicted = vec![coef("Intercept").unwrap_or(0.0); n];
    for p in &controls {
        match p {
            Predictor::Numeric { name, values } => {
                let b = coef(name).unwrap_or(0.0);
                for (y, x) in predicted.iter_mut().zip(values) {
                    *y += b * x;
                }
            }
            Predictor::Categorical { name, values, .. } => {
                let reference = baseline
                    .references
                    .iter()
                    .find(|r| &r.predictor == name)
                    .map(|r| r.level.as_str());
                for (i, v) in values.iter().enumerate() {
                    if Some(v.as_str()) == reference {
                        continue;
                    }
                    let b = coef(&format!("{name}[T.{v}]")).ok_or_else(|| {
                        invalid(format!(
                            "baseline: {name} '{v}' (period {}) has no clean (unpromoted) periods to estimate it from; use coarser seasonality or fewer dip periods",
                            labels[i]
                        ))
                    })?;
                    predicted[i] += b;
                }
            }
        }
    }
    let ratio = |a: usize, b: usize| -> Result<(f64, f64), TestError> {
        let (u, base): (f64, f64) = (units[a..=b].iter().sum(), predicted[a..=b].iter().sum());
        if !(base > 0.0) {
            return Err(invalid(format!(
                "the baseline is not positive over periods {} to {} ({base:.4}); lift is undefined",
                labels[a], labels[b]
            )));
        }
        Ok((u, base))
    };
    let mut promotions = Vec::with_capacity(runs.len());
    for (k, &(start, end)) in runs.iter().enumerate() {
        let (u, base) = ratio(start, end)?;
        let next = runs.get(k + 1).map_or(n, |r| r.0);
        let post = dip_periods.min(next - end - 1);
        let dip = match post {
            0 => None,
            _ => {
                let (pu, pb) = ratio(end + 1, end + post)?;
                Some(pu / pb - 1.0)
            }
        };
        promotions.push(Promotion {
            start: labels[start].clone(),
            end: labels[end].clone(),
            periods: end - start + 1,
            units: u,
            baseline: base,
            lift: u / base - 1.0,
            dip_periods: post,
            dip,
        });
    }
    let lifts: Vec<f64> = promotions.iter().map(|p| p.lift).collect();
    let dips: Vec<f64> = promotions.iter().filter_map(|p| p.dip).collect();
    let average_lift = average(&lifts).expect("at least 2 promotions");
    let average_dip = average(&dips);
    let pct = |a: &Average| {
        format!(
            "{:+.1}% (95% CI {:+.1}% to {:+.1}%)",
            100.0 * a.estimate,
            100.0 * a.ci_low,
            100.0 * a.ci_high
        )
    };
    let mut interpretation = format!(
        "Across {} promotions, units averaged {} versus the baseline fitted to {} unpromoted periods (R² = {:.3}).",
        promotions.len(),
        pct(&average_lift),
        baseline.n,
        baseline.r2
    );
    if let Some(d) = &average_dip {
        interpretation += &format!(
            " In the {dip_periods} period(s) after a promotion units ran {} versus the baseline{}.",
            pct(d),
            if d.ci_high < 0.0 {
                ": a post-promotion dip (pantry loading)"
            } else {
                ""
            }
        );
    }
    Ok(LiftFit {
        n,
        missing: 0,
        promotions,
        average_lift,
        average_dip,
        dip_periods,
        baseline_periods: baseline.n,
        baseline,
        interpretation,
    })
}
