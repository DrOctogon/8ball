//! Expanding-window validation. Every origin starts from raw history, not full-series fits.

use serde::Serialize;

use crate::{ErrorMeasure, ForecastError, Method, Metrics, Options, Validation, methods, score};

#[derive(Debug, Clone, Serialize)]
pub struct Backtest {
    pub horizon: usize,
    pub backtest_length: usize,
    pub stride: usize,
    pub folds: Vec<Fold>,
    pub methods: Vec<MethodBacktest>,
    /// Methods left out at some origins, and why.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Fold {
    /// Zero-based first target index; training uses exactly `values[..origin]`.
    pub origin: usize,
    /// Available targets, including missing ones; final windows are truncated at history's end.
    pub horizon: usize,
    /// Number of finite observed targets in this window (never imputed or screened).
    pub observed: usize,
    pub period: Option<usize>,
    pub methods: Vec<FoldForecast>,
    /// Cleaned training prefix, for simulated-interval coverage.
    #[serde(skip)]
    pub(crate) history: Vec<f64>,
    /// Training-only MASE scale.
    #[serde(skip)]
    pub(crate) scale: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FoldForecast {
    pub method: Method,
    pub forecast: Vec<f64>,
    #[serde(skip)]
    pub(crate) spec: methods::Spec,
}

#[derive(Debug, Clone, Serialize)]
pub struct HorizonMetrics {
    /// One-based lead from the origin.
    pub horizon: usize,
    pub metrics: Metrics,
}

#[derive(Debug, Clone, Serialize)]
pub struct MethodBacktest {
    pub method: Method,
    /// False if unavailable at any origin or any observed target has a non-finite prediction.
    pub valid: bool,
    /// Pooled pairs, including repeated targets at different leads in overlapping windows.
    pub aggregate: Metrics,
    pub score: f64,
    pub per_horizon: Vec<HorizonMetrics>,
}

#[derive(Default)]
pub(crate) struct Pairs {
    actual: Vec<f64>,
    predicted: Vec<f64>,
    previous: Vec<f64>,
    scaled_error: Vec<f64>,
}

impl Pairs {
    pub(crate) fn push(&mut self, actual: f64, predicted: f64, previous: f64, scale: f64) {
        self.actual.push(actual);
        self.predicted.push(predicted);
        self.previous.push(previous);
        self.scaled_error.push(if scale.is_finite() && scale > 0.0 {
            (actual - predicted).abs() / scale
        } else {
            f64::NAN
        });
    }

    pub(crate) fn metrics(&self) -> Metrics {
        let mut m = methods::metrics(&self.actual, &self.predicted, &self.previous);
        // MASE uses each origin's training-only naive scale, not the full history's scale.
        m.mase = self.scaled_error.iter().sum::<f64>() / self.scaled_error.len() as f64;
        m
    }
}

pub(crate) fn run(
    values: &[Option<f64>],
    opts: &Options,
    backtest_length: usize,
    stride: usize,
) -> Result<Backtest, ForecastError> {
    let invalid = |s: &str| ForecastError::Validation(s.into());
    if opts.horizon == 0 || backtest_length == 0 || stride == 0 {
        return Err(invalid(
            "horizon, backtest_length and stride must be positive",
        ));
    }
    if backtest_length >= values.len() || values.len() - backtest_length < 4 {
        return Err(invalid(
            "backtest_length must leave at least 4 training periods",
        ));
    }
    // Regressors only for an explicit method list with regression with ARIMA errors (the
    // default list would add plain regression).
    let reg_arima = opts
        .methods
        .as_ref()
        .is_some_and(|ms| ms.contains(&Method::RegressionArima));
    if (!opts.regressors.is_empty() && !reg_arima) || !opts.events.is_empty() {
        return Err(invalid(
            "rolling windows do not support regressors or events",
        ));
    }
    if opts.methods.as_ref().is_some_and(|ms| {
        ms.iter().any(|m| {
            matches!(
                m,
                Method::Regression | Method::ChronosBolt | Method::Ensemble
            )
        })
    }) {
        return Err(invalid(
            "rolling windows do not support regression, Chronos-Bolt or ensemble methods",
        ));
    }
    let mut folds = Vec::new();
    let mut scales = Vec::new();
    for origin in (values.len() - backtest_length..values.len()).step_by(stride) {
        let training = opts.training(values, origin);
        if training.iter().flatten().filter(|v| v.is_finite()).count() < 4 {
            return Err(invalid(
                "each origin needs at least 4 finite observed training values",
            ));
        }
        let horizon = opts.horizon.min(values.len() - origin);
        let mut local = Options {
            horizon,
            validation: Validation::InSample,
            measure: ErrorMeasure::Rmse,
            paths: 0,
            ..opts.clone()
        };
        // As holdout: regressors end at the origin and are forecast over the window.
        for regressor in &mut local.regressors {
            if regressor.values.len() == values.len() {
                regressor.values.truncate(origin);
            }
        }
        let fit = crate::forecast_core(training, &local)
            .map_err(|e| invalid(&format!("cannot fit rolling origin {origin}: {e}")))?;
        let scale = crate::naive_scale(&fit.history, fit.period.unwrap_or(1));
        scales.push(scale);
        folds.push(Fold {
            origin,
            horizon,
            observed: values[origin..origin + horizon]
                .iter()
                .flatten()
                .filter(|v| v.is_finite())
                .count(),
            period: fit.period,
            methods: fit
                .ranking
                .iter()
                .map(|r| FoldForecast {
                    method: r.method,
                    forecast: methods::run(&r.spec, &fit.history, horizon).1,
                    spec: r.spec.clone(),
                })
                .collect(),
            history: fit.history,
            scale,
        });
    }
    // The first origin alone defines eligibility; future data cannot introduce candidates.
    let candidates: Vec<Method> = folds[0].methods.iter().map(|m| m.method).collect();
    let mut results = Vec::new();
    for method in candidates {
        let mut pooled = Pairs::default();
        let mut leads: Vec<Pairs> = (0..opts.horizon).map(|_| Pairs::default()).collect();
        let mut valid = true;
        for (fold, &scale) in folds.iter().zip(&scales) {
            let Some(pred) = fold.methods.iter().find(|m| m.method == method) else {
                valid = false;
                continue;
            };
            for (k, &p) in pred.forecast.iter().enumerate() {
                let t = fold.origin + k;
                if let Some(a) = values[t].filter(|v| v.is_finite()) {
                    if !p.is_finite() {
                        valid = false;
                        continue;
                    }
                    let previous = values[t - 1].unwrap_or(f64::NAN);
                    pooled.push(a, p, previous, scale);
                    leads[k].push(a, p, previous, scale);
                }
            }
        }
        let aggregate = pooled.metrics();
        results.push(MethodBacktest {
            method,
            valid,
            score: if valid {
                score(&aggregate, opts.measure)
            } else {
                f64::INFINITY
            },
            aggregate,
            per_horizon: leads
                .iter()
                .enumerate()
                .map(|(k, pairs)| HorizonMetrics {
                    horizon: k + 1,
                    metrics: pairs.metrics(),
                })
                .collect(),
        });
    }
    results.sort_by(|a, b| a.score.total_cmp(&b.score));
    if !results.iter().any(|m| m.score.is_finite()) {
        return Err(invalid(match opts.measure {
            ErrorMeasure::Wape => {
                "no finite rolling score (WAPE needs a nonzero observed actual denominator)"
            }
            ErrorMeasure::Mase => "no finite rolling score (MASE needs positive training scales)",
            _ => {
                "no finite rolling score (need observed targets and a method valid at every origin)"
            }
        }));
    }
    let unfit: Vec<String> = folds
        .iter()
        .filter(|f| {
            reg_arima
                && !opts.regressors.is_empty()
                && !f
                    .methods
                    .iter()
                    .any(|m| m.method == Method::RegressionArima)
        })
        .map(|f| f.origin.to_string())
        .collect();
    let notes = if unfit.is_empty() {
        vec![]
    } else {
        vec![format!(
            "regression with ARIMA errors could not be fitted at rolling origin {} (e.g. a regressor constant in the training prefix); it is not ranked",
            unfit.join(", ")
        )]
    };
    Ok(Backtest {
        horizon: opts.horizon,
        backtest_length,
        stride,
        folds,
        methods: results,
        notes,
    })
}
