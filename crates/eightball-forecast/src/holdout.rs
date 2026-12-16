//! Holdout validation starts from raw prefixes, including event and regressor preparation.

use crate::calibrate::{self, AggregateCoverage};
use crate::{
    ErrorMeasure, Method, Metrics, Options, Validation, forecast_with_validation, methods,
    naive_scale, scaled, score,
};

fn metrics(values: &[Option<f64>], split: usize, predicted: &[f64], scale: f64) -> Metrics {
    if predicted.len() != values.len() - split {
        return Metrics::undefined();
    }
    let (mut actual, mut pred, mut previous) = (Vec::new(), Vec::new(), Vec::new());
    for (k, &p) in predicted.iter().enumerate() {
        let t = split + k;
        if let Some(a) = values[t].filter(|v| v.is_finite()) {
            if !p.is_finite() {
                return Metrics::undefined();
            }
            actual.push(a);
            pred.push(p);
            previous.push(values[t - 1].unwrap_or(f64::NAN));
        }
    }
    scaled(methods::metrics(&actual, &pred, &previous), scale)
}

/// Options that fit `method` on the training split and forecast the `size` held-out periods.
fn local(
    values: &[Option<f64>],
    opts: &Options,
    size: usize,
    method: Method,
    paths: usize,
) -> Options {
    let split = values.len() - size;
    let mut local = Options {
        horizon: size,
        methods: Some(vec![method]),
        measure: ErrorMeasure::Rmse,
        validation: Validation::InSample,
        paths,
        ..opts.clone()
    };
    for regressor in &mut local.regressors {
        if regressor.values.len() == values.len() {
            regressor.values.truncate(split);
        }
    }
    local
}

/// Coverage of the sum and mean over the held-out periods by the chosen method's paths simulated
/// from the training split (100, as for rolling-window model coverage).
pub(crate) fn aggregate_coverage(
    values: &[Option<f64>],
    opts: &Options,
    size: usize,
    method: Method,
    level: f64,
) -> Option<AggregateCoverage> {
    let split = values.len().checked_sub(size)?;
    if size == 0 || split < 4 || matches!(method, Method::Ensemble | Method::LearnedEnsemble) {
        return None;
    }
    let windows = match calibrate::observed_window(values, split, size) {
        Some(actual) => {
            let local = local(values, opts, size, method, 100);
            let fit = forecast_with_validation(opts.training(values, split), &local, None).ok()?;
            vec![(actual, fit.paths)]
        }
        None => vec![],
    };
    Some(calibrate::aggregate_coverage(&windows, level, "model"))
}

pub(crate) fn validation(
    values: &[Option<f64>],
    opts: &Options,
    size: usize,
) -> Vec<(Method, Metrics)> {
    let candidates = opts.methods.clone().unwrap_or_else(|| {
        let mut methods = Method::NON_SEASONAL.to_vec();
        methods.extend(Method::SEASONAL);
        methods.push(Method::Arima);
        if !opts.regressors.is_empty() {
            methods.push(Method::Regression);
        }
        // Eligibility from the training prefix only.
        let train: Vec<f64> = values[..values.len().saturating_sub(size)]
            .iter()
            .flatten()
            .copied()
            .collect();
        if crate::intermittent::is_intermittent(&train) {
            methods.extend(Method::INTERMITTENT);
        }
        methods
    });
    let split = values.len().saturating_sub(size);
    let mut results = Vec::new();
    let mut predictions = Vec::new();
    for method in candidates
        .iter()
        .copied()
        .filter(|m| !matches!(m, Method::Ensemble | Method::LearnedEnsemble))
    {
        if size == 0 || split < 4 {
            results.push((method, Metrics::undefined()));
            continue;
        }
        // InSample prevents recursive holdout entry; even imputation and event effects are local.
        match forecast_with_validation(
            opts.training(values, split),
            &local(values, opts, size, method, 0),
            None,
        ) {
            Ok(fit) => {
                let scale = naive_scale(&fit.history, fit.period.unwrap_or(1));
                let validation = metrics(values, split, &fit.forecast, scale);
                results.push((method, validation));
                predictions.push((method, fit.forecast, scale));
            }
            Err(_) => results.push((method, Metrics::undefined())),
        }
    }
    // Preserve the existing opt-in ensemble: Chronos plus the best validated classical method.
    if candidates.contains(&Method::ChronosBolt) {
        let classic = results
            .iter()
            .filter(|(m, v)| {
                !matches!(
                    m,
                    Method::ChronosBolt
                        | Method::Regression
                        | Method::Ensemble
                        | Method::RegressionArima
                ) && score(v, opts.measure).is_finite()
            })
            .min_by(|(_, a), (_, b)| score(a, opts.measure).total_cmp(&score(b, opts.measure)));
        let chronos = predictions
            .iter()
            .find(|(m, _, _)| *m == Method::ChronosBolt);
        if let (Some((method, _)), Some((_, chronos, _))) = (classic, chronos)
            && let Some((_, classic, scale)) = predictions.iter().find(|(m, _, _)| m == method)
        {
            let ensemble: Vec<f64> = classic
                .iter()
                .zip(chronos)
                .map(|(a, b)| (a + b) / 2.0)
                .collect();
            results.push((Method::Ensemble, metrics(values, split, &ensemble, *scale)));
        }
    }
    results
}
