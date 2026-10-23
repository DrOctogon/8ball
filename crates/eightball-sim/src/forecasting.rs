//! Forecast-backed assumptions (`from_forecast`): the model's `data` and `forecasts` sections
//! are evaluated with eightball-forecast, and each assumption samples from the empirical
//! distribution of simulated forecast paths (aggregated as requested). Sampling by inverse CDF
//! keeps Latin hypercube, Sobol and correlations working for these assumptions.

use std::collections::BTreeMap;
use std::path::Path;

use eightball_forecast::{ErrorMeasure, Method, Options, Validation};
use eightball_model::{
    ErrorMetric, ForecastAggregate, ForecastMethod, FromForecast, MethodSelection, Model,
    RegressionSelection, ValidationKind,
};
use eightball_stats::rng::{mix64, stream_id};

/// Simulated paths drawn per forecast. Assumptions sample from their aggregate's empirical
/// distribution, so this bounds the resolution of the tails (1 in 5,000).
pub const PATHS: usize = 5000;

pub struct ForecastRun {
    pub paths: Vec<Vec<f64>>,
    pub note: String,
}

fn method(m: ForecastMethod) -> Result<Method, String> {
    use ForecastMethod as F;
    Ok(match m {
        F::SingleMovingAverage => Method::SingleMovingAverage,
        F::DoubleMovingAverage => Method::DoubleMovingAverage,
        F::SingleExponentialSmoothing => Method::SingleExponentialSmoothing,
        F::DoubleExponentialSmoothing => Method::DoubleExponentialSmoothing,
        F::DampedTrend => Method::DampedTrend,
        F::SeasonalAdditive => Method::SeasonalAdditive,
        F::SeasonalMultiplicative => Method::SeasonalMultiplicative,
        F::HoltWintersAdditive => Method::HoltWintersAdditive,
        F::HoltWintersMultiplicative => Method::HoltWintersMultiplicative,
        F::DampedTrendAdditive => Method::DampedTrendAdditive,
        F::DampedTrendMultiplicative => Method::DampedTrendMultiplicative,
        F::Arima | F::Sarima => Method::Arima,
        F::MultipleLinearRegression => Method::Regression,
        other => return Err(format!("forecast method {other:?} is not available yet")),
    })
}

fn load_series(
    model: &Model,
    base_dir: Option<&Path>,
    name: &str,
) -> Result<eightball_data::Series, String> {
    let src = model
        .data
        .get(name)
        .ok_or_else(|| format!("unknown data source '{name}'"))?;
    let path = match base_dir {
        Some(d) => d.join(&src.source),
        None => Path::new(&src.source).to_path_buf(),
    };
    let table = eightball_data::load(&path, src.table.as_deref())
        .map_err(|e| format!("data '{name}': {e}"))?;
    eightball_data::series(&table, src.time.as_deref(), src.value.as_deref())
        .map_err(|e| format!("data '{name}': {e}"))
}

/// Run every forecast the model's assumptions use.
pub fn run_forecasts(
    model: &Model,
    base_dir: Option<&Path>,
    seed: u64,
) -> Result<BTreeMap<String, ForecastRun>, String> {
    let used: std::collections::BTreeSet<&String> = model
        .assumptions
        .values()
        .filter_map(|a| a.from_forecast.as_ref().map(|f| &f.forecast))
        .collect();
    let mut out = BTreeMap::new();
    for name in used {
        let spec = model
            .forecasts
            .get(name)
            .ok_or_else(|| format!("unknown forecast '{name}'"))?;
        let series = load_series(model, base_dir, &spec.series)?;
        let regressors = spec
            .regressors
            .iter()
            .map(|r| {
                load_series(model, base_dir, &r.series).map(|s| {
                    eightball_forecast::RegressorInput {
                        name: r.series.clone(),
                        values: s.values,
                        lag: r.lag as usize,
                    }
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let regression = spec.regression.as_ref().map_or_else(Default::default, |r| {
            eightball_forecast::regression::Settings {
                selection: match r.selection {
                    RegressionSelection::Standard => {
                        eightball_forecast::regression::Selection::Standard
                    }
                    RegressionSelection::Forward => {
                        eightball_forecast::regression::Selection::Forward
                    }
                    RegressionSelection::Iterative => {
                        eightball_forecast::regression::Selection::Iterative
                    }
                },
                constant: r.constant,
                ..Default::default()
            }
        });
        let methods = match &spec.methods {
            // Fixed ARIMA orders imply the ARIMA method.
            MethodSelection::Auto(_) if spec.arima.is_some() => Some(vec![Method::Arima]),
            MethodSelection::Auto(_) => None,
            MethodSelection::List(l) => Some(
                l.iter()
                    .map(|m| method(*m))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        };
        let measure = match spec.metric {
            ErrorMetric::Rmse => ErrorMeasure::Rmse,
            ErrorMetric::Mad => ErrorMeasure::Mad,
            ErrorMetric::Mape => ErrorMeasure::Mape,
            other => {
                return Err(format!(
                    "error metric {other:?} is not available yet (use rmse, mad or mape)"
                ));
            }
        };
        let validation = match &spec.validation {
            None => Validation::InSample,
            Some(v) => {
                let n = v.size as usize;
                match v.kind {
                    ValidationKind::Holdout => Validation::Holdout(n),
                    ValidationKind::SimpleLead => Validation::SimpleLead(n),
                    ValidationKind::WeightedLead => Validation::WeightedLead(n),
                    ValidationKind::RollingOrigin => Validation::RollingOrigin(n),
                }
            }
        };
        let fseed = mix64(seed ^ stream_id(&format!("forecast/{name}")));
        let opts = Options {
            horizon: spec.horizon as usize,
            methods: methods.clone(),
            measure,
            validation,
            period_hint: series.frequency.season(),
            interval: spec.interval.unwrap_or(0.95),
            paths: PATHS,
            seed: fseed,
            regressors,
            regression,
            arima: spec
                .arima
                .as_ref()
                .map(|a| eightball_forecast::arima::Order {
                    p: a.order[0] as usize,
                    d: a.order[1] as usize,
                    q: a.order[2] as usize,
                    sp: a.seasonal[0] as usize,
                    sd: a.seasonal[1] as usize,
                    sq: a.seasonal[2] as usize,
                    m: series.frequency.season().unwrap_or(0),
                    constant: a.constant,
                }),
            ..Options::default()
        };
        let f = eightball_forecast::forecast(&series.values, &opts)
            .map_err(|e| format!("forecast '{name}': {e}"))?;
        let paths = f.paths.clone();
        let note = format!(
            "forecast '{name}': {} on {} observations (RMSE {:.4}{})",
            f.best.label,
            f.history.len(),
            f.best.fit.rmse,
            f.period
                .map(|m| format!(", season {m}"))
                .unwrap_or_default()
        );
        out.insert(name.clone(), ForecastRun { paths, note });
    }
    Ok(out)
}

/// Sorted empirical sample of an assumption's aggregate over the forecast paths.
pub fn aggregate(run: &ForecastRun, ff: &FromForecast) -> Vec<f64> {
    let mut v: Vec<f64> = run
        .paths
        .iter()
        .map(|p| match ff.aggregate {
            ForecastAggregate::Sum => p.iter().sum(),
            ForecastAggregate::Mean => p.iter().sum::<f64>() / p.len() as f64,
            ForecastAggregate::Last => *p.last().unwrap_or(&f64::NAN),
            ForecastAggregate::Period => p[(ff.period.unwrap_or(1) as usize).clamp(1, p.len()) - 1],
        })
        .collect();
    v.sort_by(f64::total_cmp);
    v
}

/// Empirical quantile with linear interpolation.
pub fn quantile(sorted: &[f64], u: f64) -> f64 {
    let h = u.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let i = h.floor() as usize;
    if i + 1 >= sorted.len() {
        return sorted[sorted.len() - 1];
    }
    sorted[i] + (h - i as f64) * (sorted[i + 1] - sorted[i])
}
