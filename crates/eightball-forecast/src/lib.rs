//! # eightball-forecast
//!
//! Time-series forecasting with Crystal Ball Predictor parity: data screening, seasonality
//! detection, the classic smoothing methods, method ranking by error measure, validation
//! (in-sample, holdout, simple/weighted lead, rolling origin), and simulation-based
//! prediction intervals / stochastic paths for use as simulation assumptions.

pub mod arima;
pub mod methods;
pub mod prep;

use serde::Serialize;

pub use methods::{Method, Metrics, Params, Spec};
pub use prep::{OutlierRule, Seasonality};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ErrorMeasure {
    #[default]
    Rmse,
    Mad,
    Mape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize, Default)]
#[serde(tag = "kind", content = "size", rename_all = "snake_case")]
pub enum Validation {
    /// Rank on in-sample one-step errors (Predictor's "standard forecasting").
    #[default]
    InSample,
    /// Fit on all but the last `size` points; rank on forecasts of those points.
    Holdout(usize),
    /// Rank on in-sample `size`-step-ahead errors.
    SimpleLead(usize),
    /// Rank on the average of in-sample 1..=`size`-step-ahead errors.
    WeightedLead(usize),
    /// Fit on data before the last `size` points, then score one-step forecasts across them
    /// (each from its own origin, no peeking).
    RollingOrigin(usize),
}

#[derive(Debug, Clone, Serialize)]
pub struct Options {
    pub horizon: usize,
    /// Methods to try (default: all that suit the data).
    pub methods: Option<Vec<Method>>,
    pub measure: ErrorMeasure,
    pub validation: Validation,
    /// Seasonal period; `None` = auto-detect (using `period_hint`).
    pub period: Option<usize>,
    pub period_hint: Option<usize>,
    pub screen_outliers: Option<(OutlierRule, f64)>,
    /// Prediction interval coverage, e.g. 0.95.
    pub interval: f64,
    pub paths: usize,
    pub seed: u64,
    /// Fixed ARIMA orders (default: automatic selection).
    pub arima: Option<arima::Order>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            horizon: 12,
            methods: None,
            measure: ErrorMeasure::Rmse,
            validation: Validation::InSample,
            period: None,
            period_hint: None,
            screen_outliers: None,
            interval: 0.95,
            paths: 1000,
            seed: 1,
            arima: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct MethodResult {
    pub method: Method,
    pub label: String,
    pub spec: Spec,
    /// In-sample one-step metrics.
    pub fit: Metrics,
    /// Metrics under the chosen validation (equals `fit` for in-sample).
    pub validation: Metrics,
    /// Ranking score (the chosen error measure under the chosen validation).
    pub score: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Forecast {
    pub seasonality: Seasonality,
    pub period: Option<usize>,
    pub filled: Vec<usize>,
    pub adjusted: Vec<usize>,
    /// Cleaned history used for fitting.
    pub history: Vec<f64>,
    /// All methods tried, best first.
    pub ranking: Vec<MethodResult>,
    pub best: MethodResult,
    pub fitted: Vec<f64>,
    pub forecast: Vec<f64>,
    pub lower: Vec<f64>,
    pub upper: Vec<f64>,
    pub interval: f64,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ForecastError {
    #[error("need at least 4 observations (got {0})")]
    TooShort(usize),
    #[error("no method can be fitted to this series: {0}")]
    NoMethod(String),
}

fn score(m: &Metrics, measure: ErrorMeasure) -> f64 {
    let v = match measure {
        ErrorMeasure::Rmse => m.rmse,
        ErrorMeasure::Mad => m.mad,
        ErrorMeasure::Mape => m.mape,
    };
    if v.is_finite() { v } else { f64::INFINITY }
}

/// k-step-ahead in-sample errors: for each t, forecast y_t from data up to t−k.
fn lead_metrics(spec: &Spec, y: &[f64], k: usize) -> Metrics {
    let start = spec.method.min_obs(spec.period).max(k);
    let (mut act, mut pred, mut prev) = (vec![], vec![], vec![]);
    for t in start..y.len() {
        let fc = methods::run(spec, &y[..t + 1 - k], k).1;
        act.push(y[t]);
        pred.push(*fc.last().unwrap_or(&f64::NAN));
        prev.push(y[t - k]);
    }
    methods::metrics(&act, &pred, &prev)
}

fn validate(
    method: Method,
    spec: &Spec,
    y: &[f64],
    m: usize,
    v: Validation,
    order: Option<arima::Order>,
) -> Option<Metrics> {
    match v {
        Validation::InSample => None,
        Validation::Holdout(size) | Validation::RollingOrigin(size) => {
            let n = y.len();
            if size == 0 || n <= size || n - size < method.min_obs(m) {
                return Some(Metrics {
                    rmse: f64::NAN,
                    ..Metrics::default()
                });
            }
            let train = &y[..n - size];
            // Refit on the training part; ARIMA keeps the selected orders.
            let order = order.or_else(|| spec.params.arima.as_ref().map(|a| a.order));
            let tspec = methods::fit_with(method, train, m, order);
            let (pred, prev): (Vec<f64>, Vec<f64>) = if matches!(v, Validation::Holdout(_)) {
                let fc = methods::run(&tspec, train, size).1;
                (fc, (0..size).map(|i| y[n - size + i - 1]).collect())
            } else {
                (
                    (n - size..n)
                        .map(|t| methods::run(&tspec, &y[..t], 1).1[0])
                        .collect(),
                    (n - size..n).map(|t| y[t - 1]).collect(),
                )
            };
            Some(methods::metrics(&y[n - size..], &pred, &prev))
        }
        Validation::SimpleLead(k) => Some(lead_metrics(spec, y, k.max(1))),
        Validation::WeightedLead(k) => {
            let all: Vec<Metrics> = (1..=k.max(1)).map(|j| lead_metrics(spec, y, j)).collect();
            let avg = |f: fn(&Metrics) -> f64| all.iter().map(f).sum::<f64>() / all.len() as f64;
            Some(Metrics {
                rmse: avg(|m| m.rmse),
                mad: avg(|m| m.mad),
                mape: avg(|m| m.mape),
                theils_u: avg(|m| m.theils_u),
                durbin_watson: avg(|m| m.durbin_watson),
                n: all.iter().map(|m| m.n).sum(),
            })
        }
    }
}

/// Screen, detect seasonality, fit and rank methods, and forecast with the best one.
pub fn forecast(values: &[Option<f64>], opts: &Options) -> Result<Forecast, ForecastError> {
    let (filled_y, filled) = prep::fill_missing(values);
    if filled_y.iter().filter(|v| v.is_finite()).count() < 4 {
        return Err(ForecastError::TooShort(filled_y.len()));
    }
    let seasonality = prep::detect_seasonality(&filled_y, opts.period.or(opts.period_hint));
    let period = opts.period.or(seasonality.period).filter(|&m| m >= 2);
    let (y, adjusted) = match opts.screen_outliers {
        Some((rule, k)) => prep::screen_outliers(&filled_y, rule, k, period),
        None => (filled_y.clone(), vec![]),
    };
    let positive = y.iter().all(|&v| v > 0.0);
    // Fixed seasonal ARIMA orders take the detected (or given) period unless one is set.
    let arima_order = opts.arima.map(|mut o| {
        if o.m == 0 {
            o.m = period.unwrap_or(0);
        }
        o
    });
    let m = period.unwrap_or(1);
    let candidates: Vec<Method> = match &opts.methods {
        Some(list) => list.clone(),
        None => {
            let mut c = Method::NON_SEASONAL.to_vec();
            if period.is_some() {
                c.extend(Method::SEASONAL);
            }
            c.push(Method::Arima);
            c
        }
    };
    let mut ranking: Vec<MethodResult> = candidates
        .into_iter()
        .filter(|meth| y.len() >= meth.min_obs(m) && (!meth.is_seasonal() || period.is_some()))
        .filter(|meth| positive || !meth.is_multiplicative())
        .filter(|meth| *meth != Method::Arima || y.len() >= 10)
        .map(|meth| {
            let spec = methods::fit_with(meth, &y, m, arima_order);
            let (fit, _) = methods::fit_metrics(&spec, &y);
            let val = validate(meth, &spec, &y, m, opts.validation, arima_order).unwrap_or(fit);
            MethodResult {
                method: meth,
                label: spec.label(),
                spec,
                fit,
                validation: val,
                score: score(&val, opts.measure),
            }
        })
        .collect();
    ranking.sort_by(|a, b| a.score.total_cmp(&b.score));
    let best = ranking.first().cloned().ok_or_else(|| {
        ForecastError::NoMethod(format!("{} observations, period {:?}", y.len(), period))
    })?;
    let (fitted, fc) = methods::run(&best.spec, &y, opts.horizon);
    let sims = methods::paths(&best.spec, &y, opts.horizon, opts.paths.max(10), opts.seed);
    let (lo_p, hi_p) = (
        (1.0 - opts.interval) / 2.0,
        1.0 - (1.0 - opts.interval) / 2.0,
    );
    let (mut lower, mut upper) = (
        Vec::with_capacity(opts.horizon),
        Vec::with_capacity(opts.horizon),
    );
    for k in 0..opts.horizon {
        let mut col: Vec<f64> = sims.iter().map(|p| p[k]).collect();
        col.sort_by(f64::total_cmp);
        lower.push(eightball_stats::percentile(&col, lo_p));
        upper.push(eightball_stats::percentile(&col, hi_p));
    }
    Ok(Forecast {
        seasonality,
        period,
        filled,
        adjusted,
        history: y,
        ranking,
        best,
        fitted,
        forecast: fc,
        lower,
        upper,
        interval: opts.interval,
    })
}
