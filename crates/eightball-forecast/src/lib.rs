//! # eightball-forecast
//!
//! Time-series forecasting with Crystal Ball Predictor parity: data screening, seasonality
//! detection, the classic smoothing methods, method ranking by error measure, validation
//! (in-sample, holdout, simple/weighted lead, rolling origin), and simulation-based
//! prediction intervals / stochastic paths for use as simulation assumptions.

pub mod arima;
pub mod backtest;
pub mod calibrate;
pub mod classify;
pub mod ensemble;
pub mod events;
pub mod garch;
pub mod hierarchy;
mod holdout;
pub mod intermittent;
pub mod methods;
pub mod panel;
pub mod prep;
pub mod quality;
pub mod reconcile;
pub mod regression;

use serde::Serialize;

pub use eightball_tsfm::ChronosModel;
pub use methods::{Method, Metrics, Params, Spec};
pub use prep::{OutlierRule, Seasonality};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ErrorMeasure {
    #[default]
    Rmse,
    Mad,
    Mape,
    Mase,
    Crps,
    Wape,
    Smape,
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
    /// Legacy one-step validation: fit parameters once before the last `size` points, then
    /// update state across those points. Use `RollingWindows` for fold-local refitting.
    RollingOrigin(usize),
    /// Expanding-window refits over the last `backtest_length` periods, with origins separated
    /// by `stride`. Uses `Options::horizon`; final windows are truncated to observed history.
    RollingWindows {
        backtest_length: usize,
        stride: usize,
    },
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
    /// How automatic ARIMA selection refits its CSS-best candidates (ignored with fixed orders).
    pub arima_search: arima::Search,
    /// Independent series for multiple linear regression (same rows as the dependent series).
    pub regressors: Vec<RegressorInput>,
    pub regression: regression::Settings,
    /// Known events; their periods are excluded from fitting and their effects re-applied.
    pub events: Vec<events::Event>,
    /// Foundation model run for `Method::ChronosBolt` (default Chronos-Bolt Tiny). Chronos-2
    /// takes the regressors as known-future covariates.
    pub chronos_model: eightball_tsfm::ChronosModel,
    /// As-published training values per backtest window: `(origin, values)` makes the
    /// rolling-window fold (or holdout split) at `origin` fit on `values` (length `origin`)
    /// instead of `values[..origin]`. Scoring still uses today's values.
    pub vintages: Vintages,
}

/// `(origin, as-published training values)` per backtest window; see [`Options::vintages`].
pub type Vintages = Vec<(usize, Vec<Option<f64>>)>;

impl Options {
    /// Training values of the window that holds out from `origin` on.
    pub(crate) fn training<'a>(
        &'a self,
        values: &'a [Option<f64>],
        origin: usize,
    ) -> &'a [Option<f64>] {
        self.vintages
            .iter()
            .find(|(o, v)| *o == origin && v.len() == origin)
            .map_or(&values[..origin], |(_, v)| v)
    }
}

/// An independent variable for regression, forecast with its own best method. For Chronos-2 it
/// is a known-future covariate whose future values are the rows after the last target value.
#[derive(Debug, Clone, Serialize)]
pub struct RegressorInput {
    pub name: String,
    /// Same rows as the dependent series (including rows after its last value).
    pub values: Vec<Option<f64>>,
    /// Periods by which the regressor leads the dependent series.
    pub lag: usize,
}

/// How a regressor was forecast to drive the regression's forecast.
#[derive(Debug, Clone, Serialize)]
pub struct InputForecast {
    pub name: String,
    pub lag: usize,
    pub method: String,
    pub forecast: Vec<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RegressionResult {
    pub fit: regression::Fit,
    pub inputs: Vec<InputForecast>,
}

/// A fitted regression with ARIMA errors (`Method::RegressionArima`).
#[derive(Debug, Clone, Serialize)]
pub struct RegressionArimaResult {
    /// The model of the errors; its `loglik` and `aicc` are the full model's.
    pub arima: arima::Arima,
    /// One per regressor term; `t` is the z statistic and `p` its two-sided normal p-value, as
    /// statsmodels reports them.
    pub coefficients: Vec<regression::Coefficient>,
    pub inputs: Vec<InputForecast>,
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
            arima_search: arima::Search::Exact,
            regressors: vec![],
            regression: regression::Settings::default(),
            events: vec![],
            chronos_model: eightball_tsfm::ChronosModel::default(),
            vintages: vec![],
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
    /// Fold predictions and pooled/per-lead errors for expanding-window validation only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backtest: Option<backtest::Backtest>,
    pub best: MethodResult,
    pub fitted: Vec<f64>,
    pub forecast: Vec<f64>,
    pub lower: Vec<f64>,
    pub upper: Vec<f64>,
    pub interval: f64,
    /// Regression details when regressors were given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regression: Option<RegressionResult>,
    /// Regression with ARIMA errors details when that method was requested with regressors.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regression_arima: Option<RegressionArimaResult>,
    /// Estimated event effects (when events were given).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<events::EventEffect>,
    /// Informational messages (e.g. a large share of periods marked as events).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Syntetos–Boylan demand class for non-negative series.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub demand: Option<intermittent::DemandProfile>,
    /// Backtest interval coverage and the interval source (rolling windows only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calibration: Option<calibrate::Calibration>,
    /// Backtest coverage of the sum and mean over each window (holdout and rolling windows).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aggregate_coverage: Option<calibrate::AggregateCoverage>,
    /// Learned-ensemble attempt (kept or dropped, with weights and scores).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ensemble: Option<ensemble::LearnedEnsemble>,
    /// Pre-fit data-quality findings.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub quality: Vec<quality::Issue>,
    /// GARCH forecasts: conditional standard deviation per lead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volatility: Option<Vec<f64>>,
    /// Simulated future paths of the best method (`opts.paths` of them).
    #[serde(skip)]
    pub paths: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ForecastError {
    #[error("need at least 4 observations (got {0})")]
    TooShort(usize),
    #[error("no method can be fitted to this series: {0}")]
    NoMethod(String),
    #[error("events: {0}")]
    Events(String),
    #[error("regressor '{0}': {1}")]
    Regressor(String, String),
    #[error("time-series foundation model: {0}")]
    Tsfm(String),
    #[error("validation: {0}")]
    Validation(String),
}

/// In-sample MAD of the seasonal naive forecast (yₜ ≈ yₜ₋ₘ), the MASE denominator.
fn naive_scale(y: &[f64], m: usize) -> f64 {
    let m = m.max(1);
    if y.len() <= m {
        return f64::NAN;
    }
    (m..y.len()).map(|t| (y[t] - y[t - m]).abs()).sum::<f64>() / (y.len() - m) as f64
}

fn scaled(mut x: Metrics, scale: f64) -> Metrics {
    x.mase = if scale.is_finite() && scale > 0.0 {
        x.mad / scale
    } else {
        f64::NAN
    };
    x
}

fn score(m: &Metrics, measure: ErrorMeasure) -> f64 {
    let v = match measure {
        ErrorMeasure::Rmse => m.rmse,
        ErrorMeasure::Mad => m.mad,
        ErrorMeasure::Mape => m.mape,
        ErrorMeasure::Mase => m.mase,
        ErrorMeasure::Crps => m.crps,
        ErrorMeasure::Wape => m.wape,
        ErrorMeasure::Smape => m.smape,
    };
    if v.is_finite() { v } else { f64::INFINITY }
}

/// k-step-ahead in-sample errors: for each t, forecast y_t from data up to t−k.
fn lead_metrics(spec: &Spec, y: &[f64], k: usize) -> Metrics {
    let start = spec
        .method
        .min_obs(spec.period)
        .saturating_add(k.saturating_sub(1));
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
        // Raw-prefix holdout and rolling windows are handled before full-history preprocessing.
        Validation::InSample | Validation::Holdout(_) | Validation::RollingWindows { .. } => None,
        Validation::RollingOrigin(size) => {
            let n = y.len();
            if size == 0 || n <= size || n - size < method.min_obs(m) {
                return Some(Metrics::undefined());
            }
            let train = &y[..n - size];
            // Refit on the training part; ARIMA keeps the selected orders (no search).
            let order = order.or_else(|| spec.params.arima.as_ref().map(|a| a.order));
            let tspec = match &spec.params.reg_arima {
                // Same order; one-step predictions use the observed regressor values (ex post).
                Some(r) => Spec {
                    params: Params {
                        reg_arima: r.refit(train).map(Box::new),
                        ..Params::default()
                    },
                    ..spec.clone()
                },
                None => methods::fit_with(method, train, m, order, arima::Search::Exact),
            };
            let pred: Vec<f64> = (n - size..n)
                .map(|t| methods::run(&tspec, &y[..t], 1).1[0])
                .collect();
            let prev: Vec<f64> = (n - size..n).map(|t| y[t - 1]).collect();
            Some(methods::metrics(&y[n - size..], &pred, &prev))
        }
        Validation::SimpleLead(k) => Some(lead_metrics(spec, y, k.max(1))),
        Validation::WeightedLead(k) => {
            if k.max(1) > y.len().saturating_sub(method.min_obs(m)) {
                return Some(Metrics::undefined());
            }
            let all: Vec<Metrics> = (1..=k.max(1)).map(|j| lead_metrics(spec, y, j)).collect();
            let avg = |f: fn(&Metrics) -> f64| all.iter().map(f).sum::<f64>() / all.len() as f64;
            Some(Metrics {
                rmse: avg(|m| m.rmse),
                mad: avg(|m| m.mad),
                mape: avg(|m| m.mape),
                theils_u: avg(|m| m.theils_u),
                durbin_watson: avg(|m| m.durbin_watson),
                mase: avg(|m| m.mase),
                crps: avg(|m| m.crps),
                wape: avg(|m| m.wape),
                smape: avg(|m| m.smape),
                n: all.iter().map(|m| m.n).sum(),
                abs_actual: all.iter().map(|m| m.abs_actual).sum(),
                abs_error: all.iter().map(|m| m.abs_error).sum(),
                smape_sum: all.iter().map(|m| m.smape_sum).sum(),
                smape_n: all.iter().map(|m| m.smape_n).sum(),
            })
        }
    }
}

/// Screen, detect seasonality, fit and rank methods, and forecast with the best one. Event
/// periods are replaced by a baseline before fitting, and event effects are added back to the
/// forecast wherever the events recur.
pub fn forecast(values: &[Option<f64>], opts: &Options) -> Result<Forecast, ForecastError> {
    // Chronos-2 covariates: rows after the last target value hold the regressors' known future
    // values, so the target ends there and the regressors keep those rows.
    let values = if chronos_covariates_requested(opts) {
        let n = values
            .iter()
            .rposition(|v| v.is_some_and(f64::is_finite))
            .map_or(0, |i| i + 1);
        &values[..n]
    } else {
        values
    };
    let issues = quality::check(values, opts);
    let mut f = if let Validation::Holdout(size) = opts.validation {
        let validation = holdout::validation(values, opts, size);
        let plain = Options {
            validation: Validation::InSample,
            ..opts.clone()
        };
        let mut f = forecast_with_validation(values, &plain, Some(&validation))?;
        f.aggregate_coverage =
            holdout::aggregate_coverage(values, opts, size, f.best.method, f.interval);
        f
    } else {
        forecast_with_validation(values, opts, None)?
    };
    if !f.best.score.is_finite() {
        return Err(ForecastError::NoMethod("no finite validation score".into()));
    }
    f.quality = issues;
    Ok(f)
}

fn forecast_with_validation(
    values: &[Option<f64>],
    opts: &Options,
    validation: Option<&[(Method, Metrics)]>,
) -> Result<Forecast, ForecastError> {
    if let Validation::RollingWindows {
        backtest_length,
        stride,
    } = opts.validation
    {
        let backtest = backtest::run(values, opts, backtest_length, stride)?;
        let plain = Options {
            validation: Validation::InSample,
            ..opts.clone()
        };
        return forecast_core_with_validation(values, &plain, Some(backtest), None);
    }
    if opts.events.is_empty() {
        return forecast_core_with_validation(values, opts, None, validation);
    }
    let n = values.len();
    let h = opts.horizon;
    let lay = events::layout(&opts.events, n + h).map_err(ForecastError::Events)?;
    let (hist, fut) = lay.split_at(n);
    let n_ev = hist.iter().filter(|s| s.is_some()).count();
    if n_ev == 0 && fut.iter().all(Option::is_none) {
        return forecast_core_with_validation(values, opts, None, validation);
    }
    if n - n_ev < 4 {
        return Err(ForecastError::Events(
            "too few periods outside events".into(),
        ));
    }
    let plain = Options {
        events: vec![],
        ..opts.clone()
    };
    // Pass 1: event periods as missing values, to find a baseline model.
    let masked: Vec<Option<f64>> = values
        .iter()
        .zip(hist)
        .map(|(v, s)| if s.is_some() { None } else { *v })
        .collect();
    let first = forecast_core(&masked, &plain)?;
    // Baseline at event periods: the baseline model's one-step prediction (or the interpolation).
    let baseline: Vec<f64> = (0..n)
        .map(|t| match (hist[t], first.fitted.get(t)) {
            (Some(_), Some(f)) if f.is_finite() => *f,
            _ => first.history[t],
        })
        .collect();
    let (actual, _) = prep::fill_missing(values);
    // Pass 2: fit on the series with event periods replaced by the baseline.
    let cleaned: Vec<Option<f64>> = (0..n)
        .map(|t| {
            if hist[t].is_some() {
                Some(baseline[t])
            } else {
                values[t]
            }
        })
        .collect();
    let mut f = forecast_core_with_validation(&cleaned, &plain, None, validation)?;
    let eff = events::effects(
        &opts.events,
        &hist.to_vec(),
        &actual,
        &baseline,
        &fut.to_vec(),
    );
    let delta = |slot: &Option<(usize, usize)>| slot.map_or(0.0, |(e, k)| eff[e].effect[k]);
    for (k, slot) in fut.iter().enumerate() {
        let d = delta(slot);
        if d != 0.0 {
            f.forecast[k] += d;
            f.lower[k] += d;
            f.upper[k] += d;
            for p in &mut f.paths {
                p[k] += d;
            }
        }
    }
    for (t, slot) in hist.iter().enumerate() {
        f.fitted[t] += delta(slot);
    }
    if n_ev * 10 > n {
        f.notes.push(format!(
            "{n_ev} of {n} periods are events (more than 10%); forecasts may be less accurate"
        ));
    }
    f.history = actual;
    f.events = eff;
    Ok(f)
}

fn chronos_covariates_requested(opts: &Options) -> bool {
    opts.chronos_model.covariates()
        && !opts.regressors.is_empty()
        && opts
            .methods
            .as_ref()
            .is_some_and(|methods| methods.contains(&Method::ChronosBolt))
}

/// The regressors as Chronos-2 covariates over `len` rows, shifted by their lag; NaN when
/// missing.
fn chronos_covariates(opts: &Options, len: usize) -> Vec<Vec<f64>> {
    opts.regressors
        .iter()
        .map(|r| {
            (0..len)
                .map(|t| {
                    t.checked_sub(r.lag)
                        .and_then(|i| r.values.get(i).copied().flatten())
                        .unwrap_or(f64::NAN)
                })
                .collect()
        })
        .collect()
}

fn forecast_core(values: &[Option<f64>], opts: &Options) -> Result<Forecast, ForecastError> {
    forecast_core_with_validation(values, opts, None, None)
}

fn forecast_core_with_validation(
    values: &[Option<f64>],
    opts: &Options,
    backtest: Option<backtest::Backtest>,
    validation_scores: Option<&[(Method, Metrics)]>,
) -> Result<Forecast, ForecastError> {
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
    let mase_scale = naive_scale(&y, period.unwrap_or(1));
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
            if intermittent::is_intermittent(&y) {
                c.extend(Method::INTERMITTENT);
            }
            c
        }
    };
    let demand = intermittent::classify(&y);
    let nonnegative = y.iter().all(|&v| v >= 0.0);
    // Regressors are forecast once, with their own best methods, for both regression methods.
    let want_reg = opts
        .methods
        .as_ref()
        .is_none_or(|l| l.contains(&Method::Regression));
    let want_reg_arima = opts
        .methods
        .as_ref()
        .is_some_and(|l| l.contains(&Method::RegressionArima));
    let inputs = if !opts.regressors.is_empty() && (want_reg || want_reg_arima) {
        prepare_inputs(y.len(), opts)?
    } else {
        vec![]
    };
    let mut fit_notes = vec![];
    let reg_arima = if !inputs.is_empty() && want_reg_arima {
        let others = opts.methods.as_ref().is_some_and(|l| {
            l.iter()
                .any(|m| !matches!(m, Method::RegressionArima | Method::LearnedEnsemble))
        });
        match regression_arima_fit(&y, m, opts, arima_order, &inputs) {
            Ok(r) => Some(r),
            // Other methods can still forecast; only a lone regression_arima fails.
            Err(e) if others => {
                fit_notes.push(format!("regression with ARIMA errors left out: {e}"));
                None
            }
            Err(e) => return Err(e),
        }
    } else {
        None
    };
    let mut ranking: Vec<MethodResult> = candidates
        .into_iter()
        .filter(|meth| y.len() >= meth.min_obs(m) && (!meth.is_seasonal() || period.is_some()))
        .filter(|meth| positive || !meth.is_multiplicative())
        .filter(|meth| nonnegative || !meth.is_intermittent())
        .filter(|meth| *meth != Method::Arima || y.len() >= 10)
        .filter(|meth| {
            !matches!(
                meth,
                Method::Regression
                    | Method::ChronosBolt
                    | Method::Ensemble
                    | Method::LearnedEnsemble
            )
        })
        .filter_map(|meth| {
            let spec = if meth == Method::RegressionArima {
                reg_arima.as_ref()?.0.clone()
            } else {
                methods::fit_with(meth, &y, m, arima_order, opts.arima_search)
            };
            // A failed ARIMA or GARCH fit must not masquerade as a successful forecast.
            if (meth == Method::Arima && spec.params.arima.is_none())
                || (meth == Method::Garch && spec.params.garch.is_none())
            {
                return None;
            }
            let (fit, _) = methods::fit_metrics(&spec, &y);
            let val = validate(meth, &spec, &y, m, opts.validation, arima_order).unwrap_or(fit);
            let (fit, mut val) = (scaled(fit, mase_scale), scaled(val, mase_scale));
            if let Some(validation) = validation_scores {
                val = validation
                    .iter()
                    .find(|(method, _)| *method == meth)
                    .map_or_else(Metrics::undefined, |(_, metrics)| *metrics);
            }
            let mut ranking_score = score(&val, opts.measure);
            if let Some(bt) = &backtest {
                let result = bt.methods.iter().find(|r| r.method == meth);
                val = result.map_or_else(Metrics::undefined, |r| r.aggregate);
                ranking_score = result.map_or(f64::INFINITY, |r| r.score);
            }
            Some(MethodResult {
                method: meth,
                label: spec.label(),
                spec,
                fit,
                validation: val,
                score: ranking_score,
            })
        })
        .collect();
    // Regression: fit on the regressors, forecast each regressor with its own best method.
    let mut reg_out: Option<RegOutcome> = None;
    let reg_scale = mase_scale;
    if !opts.regressors.is_empty() && want_reg {
        let mut r = regression_candidate(&y, m, opts, &inputs)?;
        r.result.fit = scaled(r.result.fit, reg_scale);
        r.result.validation = validation_scores.map_or_else(
            || scaled(r.result.validation, reg_scale),
            |validation| {
                validation
                    .iter()
                    .find(|(method, _)| *method == Method::Regression)
                    .map_or_else(Metrics::undefined, |(_, metrics)| *metrics)
            },
        );
        r.result.score = score(&r.result.validation, opts.measure);
        ranking.push(r.result.clone());
        reg_out = Some(r);
    }
    // TSFMs are opt-in because first use downloads model weights. Rank Chronos on a genuine
    // tail holdout, then retain its full-history forecast if it wins.
    let mut tsfm_out = None;
    let mut ensemble_out = None;
    if opts
        .methods
        .as_ref()
        .is_some_and(|methods| methods.contains(&Method::ChronosBolt))
    {
        if y.len() < Method::ChronosBolt.min_obs(m) {
            return Err(ForecastError::Tsfm(format!(
                "{} needs at least 8 observations",
                opts.chronos_model.label()
            )));
        }
        let covariates = if opts.chronos_model.covariates() {
            chronos_covariates(opts, y.len() + opts.horizon)
        } else {
            vec![]
        };
        for (r, c) in opts.regressors.iter().zip(&covariates) {
            let known = c[y.len()..].iter().filter(|v| v.is_finite()).count();
            if known < opts.horizon {
                return Err(ForecastError::Regressor(
                    r.name.clone(),
                    format!(
                        "{} needs its known future values for all {} forecast periods in the rows after the last target value (found {known})",
                        opts.chronos_model.label(),
                        opts.horizon
                    ),
                ));
            }
        }
        // The full forecast first: it refuses horizons the model cannot reach.
        let full = eightball_tsfm::forecast(
            opts.chronos_model,
            &y,
            &covariates,
            opts.horizon,
            opts.paths.max(10),
            opts.seed,
        )
        .map_err(|e| ForecastError::Tsfm(e.to_string()))?;
        let validation_size = tsfm_validation_size(y.len(), opts.validation);
        let split = y.len() - validation_size;
        let history_covariates: Vec<Vec<f64>> =
            covariates.iter().map(|c| c[..y.len()].to_vec()).collect();
        let validation = eightball_tsfm::forecast(
            opts.chronos_model,
            &y[..split],
            &history_covariates,
            validation_size,
            10,
            opts.seed,
        )
        .map_err(|e| ForecastError::Tsfm(e.to_string()))?;
        let prev = &y[split - 1..y.len() - 1];
        let metrics = scaled(
            methods::metrics(&y[split..], &validation.median, prev),
            mase_scale,
        );
        let validation_metrics = validation_scores.map_or(metrics, |scores| {
            scores
                .iter()
                .find(|(method, _)| *method == Method::ChronosBolt)
                .map_or_else(Metrics::undefined, |(_, metrics)| *metrics)
        });
        let result = MethodResult {
            method: Method::ChronosBolt,
            label: opts.chronos_model.label().into(),
            spec: Spec {
                method: Method::ChronosBolt,
                params: Params::default(),
                period: m,
            },
            fit: metrics,
            validation: validation_metrics,
            score: score(&validation_metrics, opts.measure),
        };
        let mut fitted = vec![f64::NAN; y.len()];
        fitted[split..].copy_from_slice(&validation.median);
        ranking.push(result.clone());

        // If the caller also requested classical methods, test an equal-weight ensemble on the
        // same holdout. This is deliberately simple and auditable; it is kept only if it wins.
        let classic = ranking
            .iter()
            .filter(|candidate| {
                !matches!(
                    candidate.method,
                    Method::ChronosBolt
                        | Method::Regression
                        | Method::Ensemble
                        | Method::RegressionArima
                )
            })
            .min_by(|a, b| a.score.total_cmp(&b.score))
            .cloned();
        if let Some(classic) = classic {
            let validation_spec = methods::fit_with(
                classic.method,
                &y[..split],
                m,
                arima_order,
                opts.arima_search,
            );
            let (_, classic_validation) =
                methods::run(&validation_spec, &y[..split], validation_size);
            let ensemble_validation: Vec<f64> = classic_validation
                .iter()
                .zip(&validation.median)
                .map(|(a, b)| (a + b) / 2.0)
                .collect();
            let ensemble_metrics = scaled(
                methods::metrics(&y[split..], &ensemble_validation, prev),
                mase_scale,
            );
            let ensemble_validation_metrics =
                validation_scores.map_or(ensemble_metrics, |scores| {
                    scores
                        .iter()
                        .find(|(method, _)| *method == Method::Ensemble)
                        .map_or_else(Metrics::undefined, |(_, metrics)| *metrics)
                });
            let ensemble_result = MethodResult {
                method: Method::Ensemble,
                label: format!("Chronos + {} ensemble", classic.label),
                spec: Spec {
                    method: Method::Ensemble,
                    params: Params::default(),
                    period: m,
                },
                fit: ensemble_metrics,
                validation: ensemble_validation_metrics,
                score: score(&ensemble_validation_metrics, opts.measure),
            };
            let (_, classic_forecast) = methods::run(&classic.spec, &y, opts.horizon);
            let classic_paths = methods::paths(
                &classic.spec,
                &y,
                opts.horizon,
                opts.paths.max(10),
                opts.seed,
            );
            let forecast: Vec<f64> = classic_forecast
                .iter()
                .zip(&full.median)
                .map(|(a, b)| (a + b) / 2.0)
                .collect();
            let paths = classic_paths
                .into_iter()
                .zip(&full.paths)
                .map(|(classic, tsfm)| {
                    classic
                        .into_iter()
                        .zip(tsfm)
                        .map(|(a, b)| (a + b) / 2.0)
                        .collect()
                })
                .collect();
            let mut ensemble_fitted = vec![f64::NAN; y.len()];
            ensemble_fitted[split..].copy_from_slice(&ensemble_validation);
            ranking.push(ensemble_result);
            ensemble_out = Some(EnsembleOutcome {
                fitted: ensemble_fitted,
                forecast,
                paths,
                classical: classic.label,
            });
        }
        tsfm_out = Some(TsfmOutcome { fitted, full });
    }
    ranking.sort_by(|a, b| a.score.total_cmp(&b.score));
    // Learned ensemble: judged on later folds only, and placed first only if it wins there.
    let learned = backtest
        .as_ref()
        .filter(|_| {
            opts.methods
                .as_ref()
                .is_none_or(|l| l.contains(&Method::LearnedEnsemble))
        })
        .and_then(|bt| ensemble::learn(values, bt, opts.measure));
    let mut learned_out = None;
    if let Some(l) = learned.as_ref().filter(|l| l.kept) {
        let members: Vec<Spec> = l
            .members
            .iter()
            .filter_map(|m| {
                ranking
                    .iter()
                    .find(|r| r.method == *m)
                    .map(|r| r.spec.clone())
            })
            .collect();
        if members.len() == l.members.len() {
            let runs: Vec<(Vec<f64>, Vec<f64>)> = members
                .iter()
                .map(|s| methods::run(s, &y, opts.horizon))
                .collect();
            let member_paths: Vec<Vec<Vec<f64>>> = members
                .iter()
                .map(|s| methods::paths(s, &y, opts.horizon, opts.paths.max(10), opts.seed))
                .collect();
            let combine = |k: usize, f: &dyn Fn(usize) -> f64| -> f64 {
                l.weights[k].iter().enumerate().map(|(i, w)| w * f(i)).sum()
            };
            let forecast: Vec<f64> = (0..opts.horizon)
                .map(|k| combine(k, &|i| runs[i].1[k]))
                .collect();
            let fitted: Vec<f64> = (0..y.len())
                .map(|t| combine(0, &|i| runs[i].0[t]))
                .collect();
            let paths: Vec<Vec<f64>> = (0..opts.paths.max(10))
                .map(|p| {
                    (0..opts.horizon)
                        .map(|k| combine(k, &|i| member_paths[i][p][k]))
                        .collect()
                })
                .collect();
            let label = format!(
                "Learned ensemble ({})",
                l.members
                    .iter()
                    .zip(&l.weights[0])
                    .map(|(m, w)| format!("{} {w:.2}", m.label()))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            ranking.insert(
                0,
                MethodResult {
                    method: Method::LearnedEnsemble,
                    label,
                    spec: Spec {
                        method: Method::LearnedEnsemble,
                        params: Params::default(),
                        period: m,
                    },
                    fit: Metrics::undefined(),
                    validation: l.test_metrics,
                    score: l.score,
                },
            );
            learned_out = Some((fitted, forecast, paths));
        }
    }
    let best = ranking.first().cloned().ok_or_else(|| {
        ForecastError::NoMethod(format!("{} observations, period {:?}", y.len(), period))
    })?;
    let n_paths = opts.paths.max(10);
    let (fitted, fc, mut sims, regression, model_bounds, mut notes) = match ensemble_out {
        Some(e) if best.method == Method::Ensemble => (
            e.fitted,
            e.forecast,
            e.paths,
            reg_out.map(|r| r.detail),
            None,
            vec![format!(
                "equal-weight local ensemble: {} @ {} + {}",
                opts.chronos_model.model_id(),
                opts.chronos_model.revision(),
                e.classical
            )],
        ),
        _ => match tsfm_out {
            Some(t) if best.method == Method::ChronosBolt => (
                t.fitted,
                t.full.median,
                t.full.paths,
                reg_out.map(|r| r.detail),
                Some((t.full.p10, t.full.p90)),
                vec![format!(
                    "{} @ {} ran locally{}; interval is the model's P10–P90 band",
                    t.full.model,
                    t.full.revision,
                    if opts.chronos_model.covariates() && !opts.regressors.is_empty() {
                        let names: Vec<&str> =
                            opts.regressors.iter().map(|r| r.name.as_str()).collect();
                        format!(" with known-future covariates {}", names.join(", "))
                    } else {
                        String::new()
                    }
                )],
            ),
            _ => match reg_out {
                Some(r) if best.method == Method::Regression => {
                    (r.fitted, r.forecast, r.paths, Some(r.detail), None, vec![])
                }
                other => match learned_out {
                    Some((fitted, fc, sims)) if best.method == Method::LearnedEnsemble => (
                        fitted,
                        fc,
                        sims,
                        other.map(|r| r.detail),
                        None,
                        vec![
                            "learned ensemble: weights fit on earlier backtest folds and scored on later folds; other ranking scores use all folds".to_string(),
                        ],
                    ),
                    _ => {
                        let (fitted, fc) = methods::run(&best.spec, &y, opts.horizon);
                        let sims = methods::paths(&best.spec, &y, opts.horizon, n_paths, opts.seed);
                        (fitted, fc, sims, other.map(|r| r.detail), None, vec![])
                    }
                },
            },
        },
    };
    notes.extend(fit_notes);
    let ranked = |m: Method| ranking.iter().any(|r| r.method == m);
    if matches!(opts.validation, Validation::RollingOrigin(_))
        && ranked(Method::Regression)
        && ranked(Method::RegressionArima)
    {
        notes.push("rolling-origin scores of regression and regression with ARIMA errors are not comparable: the first uses forecast regressor values, the second the observed ones".into());
    }
    if let Some(bt) = &backtest {
        notes.extend(bt.notes.iter().cloned());
    }
    let (lo_p, hi_p) = (
        (1.0 - opts.interval) / 2.0,
        1.0 - (1.0 - opts.interval) / 2.0,
    );
    let (mut lower, mut upper) = (
        Vec::with_capacity(opts.horizon),
        Vec::with_capacity(opts.horizon),
    );
    if let Some((lo, hi)) = model_bounds {
        lower = lo;
        upper = hi;
    } else {
        for k in 0..opts.horizon {
            let mut col: Vec<f64> = sims.iter().map(|p| p[k]).collect();
            col.sort_by(f64::total_cmp);
            lower.push(eightball_stats::percentile(&col, lo_p));
            upper.push(eightball_stats::percentile(&col, hi_p));
        }
    }
    let mut calibration = None;
    let mut aggregate_coverage = None;
    if let Some(bt) = &backtest {
        let learned_best = best.method == Method::LearnedEnsemble;
        // Per fold: the chosen method's forecast, and its simulated paths (for model coverage).
        type FoldEvidence = (Vec<Option<Vec<f64>>>, Vec<Vec<Vec<f64>>>);
        let (predictions, fold_paths): FoldEvidence = bt
            .folds
            .iter()
            .map(|fold| {
                if learned_best {
                    let l = learned.as_ref().expect("learned ensemble won");
                    let pred = (0..fold.horizon)
                        .map(|k| {
                            l.members
                                .iter()
                                .zip(&l.weights[k])
                                .map(|(mm, w)| {
                                    fold.methods
                                        .iter()
                                        .find(|f| f.method == *mm)
                                        .map_or(f64::NAN, |f| w * f.forecast[k])
                                })
                                .sum()
                        })
                        .collect();
                    (Some(pred), vec![])
                } else {
                    match fold.methods.iter().find(|f| f.method == best.method) {
                        Some(f) => (
                            Some(f.forecast.clone()),
                            methods::paths(&f.spec, &fold.history, fold.horizon, 100, opts.seed),
                        ),
                        None => (None, vec![]),
                    }
                }
            })
            .unzip();
        let outcome = calibrate::assess(
            values,
            bt,
            &predictions,
            &fold_paths,
            opts.interval,
            !learned_best,
        );
        let conformal = outcome.half_width.is_some();
        let windows: Vec<(Vec<f64>, Vec<Vec<f64>>)> = bt
            .folds
            .iter()
            .enumerate()
            .filter_map(|(j, fold)| {
                let actual = calibrate::observed_window(values, fold.origin, fold.horizon)?;
                if !conformal {
                    return Some((actual, fold_paths.get(j).filter(|p| !p.is_empty())?.clone()));
                }
                // Online, like per-period conformal coverage: only errors observed before the window.
                let earlier: Vec<Vec<f64>> = bt
                    .folds
                    .iter()
                    .zip(&outcome.errors)
                    .map(|(f, e)| {
                        e.iter()
                            .enumerate()
                            .map(|(k, &x)| {
                                if f.origin + k < fold.origin {
                                    x
                                } else {
                                    f64::NAN
                                }
                            })
                            .collect::<Vec<f64>>()
                    })
                    .filter(|e| e.iter().any(|x| x.is_finite()))
                    .collect();
                if earlier.len() < calibrate::MIN_ONLINE {
                    return None;
                }
                let mut paths =
                    calibrate::paths(predictions[j].as_ref()?, &earlier, 100, opts.seed);
                if nonnegative {
                    paths.iter_mut().flatten().for_each(|v| *v = v.max(0.0));
                }
                Some((actual, paths))
            })
            .collect();
        aggregate_coverage = Some(calibrate::aggregate_coverage(
            &windows,
            opts.interval,
            if conformal { "conformal" } else { "model" },
        ));
        if let Some(q) = &outcome.half_width {
            lower = fc.iter().zip(q).map(|(f, q)| f - q).collect();
            upper = fc.iter().zip(q).map(|(f, q)| f + q).collect();
            sims = calibrate::paths(&fc, &outcome.errors, n_paths, opts.seed);
            // Symmetric errors must not invent negative values for a non-negative history.
            if nonnegative {
                lower.iter_mut().for_each(|v| *v = v.max(0.0));
                sims.iter_mut().flatten().for_each(|v| *v = v.max(0.0));
            }
            notes.push(format!(
                "split-conformal {:.0}% interval from rolling-window errors at each lead",
                100.0 * opts.interval
            ));
        }
        calibration = Some(outcome.calibration);
    }
    if let Some(d) = demand.as_ref().filter(|d| {
        matches!(
            d.class,
            intermittent::DemandClass::Intermittent | intermittent::DemandClass::Lumpy
        )
    }) {
        notes.push(format!(
            "{:?} demand (ADI {:.2}, CV² {:.2}): Croston, SBA and TSB are candidates",
            d.class, d.adi, d.cv2
        ));
    }
    let volatility = best.spec.params.garch.map(|g| {
        let v = garch::variance_forecast(&g, &y, opts.horizon);
        notes.push(format!(
            "GARCH(1,1): ω {:.4}, α {:.3}, β {:.3}; next-period volatility {:.4}, long-run volatility {:.4} (persistence α + β = {:.3})",
            g.omega,
            g.alpha,
            g.beta,
            v.first().map_or(f64::NAN, |x| x.sqrt()),
            g.long_run_variance().sqrt(),
            g.alpha + g.beta
        ));
        v.iter().map(|x| x.sqrt()).collect()
    });
    let interval = if best.method == Method::ChronosBolt {
        0.8
    } else {
        opts.interval
    };
    Ok(Forecast {
        seasonality,
        period,
        filled,
        adjusted,
        history: y,
        ranking,
        backtest,
        best,
        fitted,
        forecast: fc,
        lower,
        upper,
        interval,
        regression,
        regression_arima: reg_arima.map(|(_, detail)| detail),
        events: vec![],
        notes: std::mem::take(&mut notes),
        demand,
        calibration,
        aggregate_coverage,
        ensemble: learned,
        quality: vec![],
        volatility,
        paths: sims,
    })
}

fn tsfm_validation_size(n: usize, validation: Validation) -> usize {
    let requested = match validation {
        Validation::InSample => (n / 5).max(1),
        Validation::Holdout(size)
        | Validation::SimpleLead(size)
        | Validation::WeightedLead(size)
        | Validation::RollingOrigin(size) => size,
        Validation::RollingWindows {
            backtest_length, ..
        } => backtest_length,
    };
    requested.clamp(1, 64).min(n.saturating_sub(4))
}

struct TsfmOutcome {
    fitted: Vec<f64>,
    full: eightball_tsfm::Forecast,
}

struct EnsembleOutcome {
    fitted: Vec<f64>,
    forecast: Vec<f64>,
    paths: Vec<Vec<f64>>,
    classical: String,
}

struct RegOutcome {
    result: MethodResult,
    detail: RegressionResult,
    fitted: Vec<f64>,
    forecast: Vec<f64>,
    paths: Vec<Vec<f64>>,
}

/// A regressor after cleaning and forecasting with its own best method.
struct PreparedInput {
    reg: regression::Regressor,
    best: Spec,
    label: String,
    forecast: Vec<f64>,
    paths: Vec<Vec<f64>>,
}

fn prepare_inputs(n: usize, opts: &Options) -> Result<Vec<PreparedInput>, ForecastError> {
    opts.regressors
        .iter()
        .enumerate()
        .map(|(i, r)| {
            // Chronos-2 runs keep the regressors' known future rows; regression uses the history.
            let longer = r.values.len() > n && opts.chronos_model.covariates();
            if r.values.len() != n && !longer {
                return Err(ForecastError::Regressor(
                    r.name.clone(),
                    format!(
                        "has {} values, the dependent series has {n}",
                        r.values.len()
                    ),
                ));
            }
            let xo = Options {
                regressors: vec![],
                methods: None,
                arima: None,
                screen_outliers: None,
                seed: eightball_stats::rng::mix64(
                    opts.seed ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15),
                ),
                ..opts.clone()
            };
            let f = forecast(&r.values[..n], &xo)
                .map_err(|e| ForecastError::Regressor(r.name.clone(), e.to_string()))?;
            Ok(PreparedInput {
                reg: regression::Regressor {
                    name: r.name.clone(),
                    values: f.history.clone(),
                    lag: r.lag,
                },
                label: f.best.label.clone(),
                best: f.best.spec.clone(),
                forecast: f.forecast.clone(),
                paths: f.paths,
            })
        })
        .collect()
}

/// Regression predictions for rows `from..to` of y, with regressor values `xs` (index-aligned
/// with y, extended by forecasts where needed).
fn reg_predict(
    fit: &regression::Fit,
    regs: &[regression::Regressor],
    xs: &[Vec<f64>],
    from: usize,
    to: usize,
) -> Vec<f64> {
    let refs: Vec<&[f64]> = xs.iter().map(Vec::as_slice).collect();
    (from..to)
        .map(|t| regression::predict_at(fit, regs, &refs, t))
        .collect()
}

fn input_forecasts(inputs: &[PreparedInput]) -> Vec<InputForecast> {
    inputs
        .iter()
        .map(|p| InputForecast {
            name: p.reg.name.clone(),
            lag: p.reg.lag,
            method: p.label.clone(),
            forecast: p.forecast.clone(),
        })
        .collect()
}

/// Regression with ARIMA errors on the lagged regressors (rows before the largest lag dropped):
/// the fixed ARIMA order if given, else the automatic search with regressors. The spec carries
/// the regressor columns over the horizon (history, then each regressor's forecast and paths).
fn regression_arima_fit(
    y: &[f64],
    m: usize,
    opts: &Options,
    order: Option<arima::Order>,
    inputs: &[PreparedInput],
) -> Result<(Spec, RegressionArimaResult), ForecastError> {
    let (n, h) = (y.len(), opts.horizon);
    let start = inputs.iter().map(|p| p.reg.lag).max().unwrap_or(0);
    // Value of a regressor's lag-shifted column at row t, from history then `future`.
    let shifted = |p: &PreparedInput, future: &[f64], t: usize| {
        t.checked_sub(p.reg.lag).map_or(f64::NAN, |s| {
            p.reg
                .values
                .get(s)
                .or_else(|| future.get(s - n))
                .copied()
                .unwrap_or(f64::NAN)
        })
    };
    let x: Vec<Vec<f64>> = inputs
        .iter()
        .map(|p| (0..n + h).map(|t| shifted(p, &p.forecast, t)).collect())
        .collect();
    // shortcut: backtest folds run with `paths: 0`, so each regressor brings 10 simulated paths,
    // reused in turn by the 100 fold paths; enough for coverage only, simulate more per fold if
    // coverage tests need it.
    let x_paths: Vec<Vec<Vec<f64>>> = (0..inputs.iter().map(|p| p.paths.len()).max().unwrap_or(0))
        .map(|i| {
            inputs
                .iter()
                .map(|p| {
                    let path = &p.paths[i % p.paths.len().max(1)];
                    (n..n + h).map(|t| shifted(p, path, t)).collect()
                })
                .collect()
        })
        .collect();
    let unfit = || {
        ForecastError::Regressor(
            "regression with ARIMA errors".into(),
            "cannot be fitted (too few rows, or collinear regressors after differencing)".into(),
        )
    };
    let (ys, xs) = (
        y.get(start..).ok_or_else(unfit)?,
        x.iter().map(|c| c[start..n].to_vec()).collect::<Vec<_>>(),
    );
    let model = match order {
        Some(o) => arima::fit_xreg(o, ys, &xs),
        None => arima::auto_xreg(ys, &xs, m, opts.arima_search),
    }
    .ok_or_else(unfit)?;
    let fit = arima::XregFit {
        model,
        start,
        n,
        x,
        x_paths,
    };
    // Guard: every forecast row needs each regressor's value (given or forecast).
    if let Err(e) = fit.forecast(y, h) {
        return Err(ForecastError::Regressor(
            inputs[e.regressor].reg.name.clone(),
            format!("no value for forecast period {}", e.period + 1),
        ));
    }
    let normal = statrs::distribution::Normal::standard();
    let coefficients = fit
        .model
        .beta
        .iter()
        .zip(&fit.model.beta_se)
        .enumerate()
        .map(|(i, (&value, &std_error))| {
            use statrs::distribution::ContinuousCDF;
            let z = value / std_error;
            regression::Coefficient {
                term: inputs[i].reg.term(),
                regressor: Some(i),
                value,
                std_error,
                t: z,
                p: 2.0 * normal.sf(z.abs()),
                vif: None,
            }
        })
        .collect();
    let detail = RegressionArimaResult {
        arima: fit.model.arima.clone(),
        coefficients,
        inputs: input_forecasts(inputs),
    };
    let spec = Spec {
        method: Method::RegressionArima,
        params: Params {
            reg_arima: Some(Box::new(fit)),
            ..Params::default()
        },
        period: m,
    };
    Ok((spec, detail))
}

fn regression_candidate(
    y: &[f64],
    m: usize,
    opts: &Options,
    inputs: &[PreparedInput],
) -> Result<RegOutcome, ForecastError> {
    let n = y.len();
    let regs: Vec<regression::Regressor> = inputs.iter().map(|p| p.reg.clone()).collect();
    let fit = regression::fit(y, &regs, &opts.regression).ok_or_else(|| {
        ForecastError::Regressor(
            "regression".into(),
            "cannot be fitted (too few rows, a constant series, or collinear regressors)".into(),
        )
    })?;
    let hist: Vec<Vec<f64>> = regs.iter().map(|r| r.values.clone()).collect();
    let fitted = reg_predict(&fit, &regs, &hist, 0, n);
    let prev: Vec<f64> = (0..n)
        .map(|t| if t == 0 { f64::NAN } else { y[t - 1] })
        .collect();
    let fit_m = methods::metrics(y, &fitted, &prev);
    // Legacy rolling validation; raw-prefix holdout is handled at the public entry point.
    let val = match opts.validation {
        Validation::RollingOrigin(size) if size > 0 && n.saturating_sub(size) > 8 => {
            let cut = n - size;
            let train_regs: Vec<regression::Regressor> = regs
                .iter()
                .map(|r| regression::Regressor {
                    values: r.values[..cut].to_vec(),
                    ..r.clone()
                })
                .collect();
            match regression::fit(&y[..cut], &train_regs, &opts.regression) {
                None => Metrics::undefined(),
                Some(tfit) => {
                    let pred: Vec<f64> = (cut..n)
                        .map(|t| {
                            let xs: Vec<Vec<f64>> = inputs
                                .iter()
                                .map(|p| {
                                    let mut v = p.reg.values[..t].to_vec();
                                    v.extend(methods::run(&p.best, &p.reg.values[..t], 1).1);
                                    v
                                })
                                .collect();
                            reg_predict(&tfit, &train_regs, &xs, t, t + 1)[0]
                        })
                        .collect();
                    methods::metrics(&y[cut..], &pred, &prev[cut..])
                }
            }
        }
        // Lead validations use the in-sample (ex-post) fit.
        _ => fit_m,
    };
    let h = opts.horizon;
    let full: Vec<Vec<f64>> = inputs
        .iter()
        .map(|p| {
            p.reg
                .values
                .iter()
                .copied()
                .chain(p.forecast.iter().copied())
                .collect()
        })
        .collect();
    let forecast = reg_predict(&fit, &regs, &full, n, n + h);
    // Paths: each regressor's simulated path drives the equation; residuals are bootstrapped.
    let resid = methods::centred(
        y.iter()
            .zip(&fitted)
            .filter(|(_, f)| f.is_finite())
            .map(|(a, f)| a - f)
            .collect(),
    );
    let stream = eightball_stats::rng::Stream::new(
        opts.seed,
        eightball_stats::rng::stream_id("forecast/regression"),
    );
    let n_paths = opts.paths.max(10);
    let paths = (0..n_paths)
        .map(|p| {
            let xs: Vec<Vec<f64>> = inputs
                .iter()
                .map(|inp| {
                    let path = &inp.paths[p % inp.paths.len().max(1)];
                    inp.reg
                        .values
                        .iter()
                        .copied()
                        .chain(path.iter().copied())
                        .collect()
                })
                .collect();
            reg_predict(&fit, &regs, &xs, n, n + h)
                .into_iter()
                .enumerate()
                .map(|(k, v)| {
                    let u = stream.uniform((p * h + k) as u64, 0);
                    v + resid[((u * resid.len() as f64) as usize).min(resid.len() - 1)]
                })
                .collect()
        })
        .collect();
    let label = opts.regression.selection.label().to_string();
    Ok(RegOutcome {
        result: MethodResult {
            method: Method::Regression,
            label,
            spec: Spec {
                method: Method::Regression,
                params: methods::Params::default(),
                period: m,
            },
            fit: fit_m,
            validation: val,
            score: score(&val, opts.measure),
        },
        detail: RegressionResult {
            inputs: input_forecasts(inputs),
            fit,
        },
        fitted,
        forecast,
        paths,
    })
}
