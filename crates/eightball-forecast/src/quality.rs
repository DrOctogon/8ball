//! Pre-fit data-quality gate: per-series reasons, found before any method is fitted.

use serde::Serialize;

use crate::{Options, Validation};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// The series is still forecast; the issue may affect accuracy.
    Warning,
    /// The series cannot be forecast with these options.
    Error,
}

#[derive(Debug, Clone, Serialize)]
pub struct Issue {
    pub code: &'static str,
    pub severity: Severity,
    pub message: String,
}

fn issue(code: &'static str, severity: Severity, message: String) -> Issue {
    Issue {
        code,
        severity,
        message,
    }
}

/// Check one series (and its regressors) against the options before fitting.
pub fn check(values: &[Option<f64>], opts: &Options) -> Vec<Issue> {
    use Severity::*;
    let mut out = Vec::new();
    let observed: Vec<f64> = values
        .iter()
        .flatten()
        .copied()
        .filter(|v| v.is_finite())
        .collect();
    let missing = values.len() - observed.len();
    if observed.len() < 4 {
        out.push(issue(
            "too_short",
            Error,
            format!("{} observed values; at least 4 are needed", observed.len()),
        ));
    }
    if let Validation::RollingWindows {
        backtest_length, ..
    } = opts.validation
        && values.len().saturating_sub(backtest_length) < 4
    {
        out.push(issue(
            "backtest_too_long",
            Error,
            format!(
                "{} periods leave fewer than 4 training periods before a {backtest_length}-period backtest",
                values.len()
            ),
        ));
    }
    if let Validation::Holdout(size) = opts.validation
        && values.len().saturating_sub(size) < 4
    {
        out.push(issue(
            "holdout_too_long",
            Error,
            format!("a {size}-period holdout leaves fewer than 4 training periods"),
        ));
    }
    if missing > 0 {
        out.push(issue(
            "missing",
            Warning,
            format!(
                "{missing} of {} periods missing; they are interpolated",
                values.len()
            ),
        ));
    }
    if values
        .last()
        .is_some_and(|v| !v.is_some_and(f64::is_finite))
    {
        out.push(issue(
            "missing_last",
            Warning,
            "the latest period is missing; the forecast starts from an interpolated value".into(),
        ));
    }
    let negatives = observed.iter().filter(|v| **v < 0.0).count();
    if negatives > 0 {
        out.push(issue(
            "negative",
            Warning,
            format!(
                "{negatives} negative values; multiplicative and intermittent methods are skipped"
            ),
        ));
    }
    if observed.len() >= 2 && observed.iter().all(|v| *v == observed[0]) {
        out.push(issue(
            "constant",
            Warning,
            "all observed values are equal".into(),
        ));
    }
    if observed.len() >= 4 && observed.len() < 2 * opts.horizon {
        out.push(issue(
            "short_history",
            Warning,
            format!(
                "{} observations for a {}-period horizon (fewer than twice the horizon)",
                observed.len(),
                opts.horizon
            ),
        ));
    }
    if let Some(m) = opts.period.or(opts.period_hint).filter(|m| *m >= 2)
        && observed.len() >= 4
        && observed.len() < 2 * m + 2
    {
        out.push(issue(
            "few_cycles",
            Warning,
            format!("fewer than two full seasonal cycles of {m}; seasonal methods may be skipped"),
        ));
    }
    for r in &opts.regressors {
        // Chronos-2 covariates continue past the target with their known future values.
        let longer = r.values.len() > values.len() && opts.chronos_model.covariates();
        if r.values.len() != values.len() && !longer {
            out.push(issue(
                "regressor_length",
                Error,
                format!(
                    "regressor '{}' has {} values, the series has {}",
                    r.name,
                    r.values.len(),
                    values.len()
                ),
            ));
        } else {
            let gaps = r.values[..values.len()]
                .iter()
                .filter(|v| !v.is_some_and(f64::is_finite))
                .count();
            if gaps > 0 {
                out.push(issue(
                    "regressor_gaps",
                    Warning,
                    format!(
                        "regressor '{}' has {gaps} missing values; they are interpolated",
                        r.name
                    ),
                ));
            }
        }
    }
    out
}

/// Error messages that stop a series from being forecast.
pub fn blocking(issues: &[Issue]) -> Option<String> {
    let errors: Vec<&str> = issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.message.as_str())
        .collect();
    (!errors.is_empty()).then(|| format!("data quality: {}", errors.join("; ")))
}
