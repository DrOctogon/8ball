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
    pub summary: ForecastSummary,
}

/// What a model forecast chose and how well its intervals held up, for results and reports.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ForecastSummary {
    pub name: String,
    /// Chosen method, or the reconciliation behind a hierarchy node.
    pub method: String,
    /// Observations the forecast was fitted on (absent for hierarchy nodes).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observations: Option<usize>,
    /// Nominal interval level of the forecast paths.
    pub interval: f64,
    /// Backtest coverage of 80%/95% intervals and the interval source; only with
    /// `validation: { kind: rolling_windows }`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calibration: Option<eightball_forecast::calibrate::Calibration>,
    /// Backtest coverage of the sum and mean over each window at `interval`; with
    /// `validation: { kind: holdout | rolling_windows }`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aggregate_coverage: Option<eightball_forecast::calibrate::AggregateCoverage>,
    /// With `validation`: whether the backtest fitted on as-published vintages (`true`) or on
    /// today's revised values (`false`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backtest_vintages: Option<bool>,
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
        F::RegressionArima => Method::RegressionArima,
        F::ChronosBolt => Method::ChronosBolt,
        F::Croston => Method::Croston,
        F::Sba => Method::Sba,
        F::Tsb => Method::Tsb,
        F::Garch => Method::Garch,
    })
}

fn load_series(
    model: &Model,
    base_dir: Option<&Path>,
    name: &str,
) -> Result<eightball_data::Series, String> {
    let (table, _) = load_data_entry(model, base_dir, name)?;
    let src = &model.data[name];
    let s = eightball_data::series(&table, src.time.as_deref(), src.value.as_deref())
        .map_err(|e| format!("data '{name}': {e}"))?;
    match &src.resample {
        Some(r) => resample(&s, r).map_err(|e| format!("data '{name}': {e}")),
        None => Ok(s),
    }
}

/// A data entry's table: its file (or fetch snapshot) with its `prepare:` steps applied, and
/// the rows in → out of each step.
pub fn load_data_entry(
    model: &Model,
    base_dir: Option<&Path>,
    name: &str,
) -> Result<(eightball_data::Table, Vec<eightball_data::StepRows>), String> {
    let src = model
        .data
        .get(name)
        .ok_or_else(|| format!("unknown data source '{name}'"))?;
    let table = eightball_data::load(&snapshot_path(base_dir, &src.source), src.table.as_deref())
        .map_err(|e| format!("data '{name}': {e}"))?;
    eightball_data::prepare(table, &src.prepare).map_err(|e| format!("data '{name}': {e}"))
}

/// A distribution with every kernel density's (also inside mixtures) `data:` replaced by the entry's finite values
/// (after its `resample`), plus a warning for each one large enough to make sampling slow.
pub fn resolve_kde_data(
    model: &Model,
    base_dir: Option<&Path>,
    d: &eightball_model::Distribution,
    warnings: &mut Vec<String>,
) -> Result<eightball_model::Distribution, String> {
    use eightball_model::Distribution as D;
    Ok(match d {
        D::Kde {
            data: Some(name),
            bandwidth,
            ..
        } => {
            let values: Vec<f64> = load_series(model, base_dir, name)?
                .values
                .into_iter()
                .flatten()
                .filter(|v| v.is_finite())
                .collect();
            if values.len() > eightball_model::dist::KDE_LARGE {
                warnings.push(format!(
                    "kernel density over data '{name}' has {} values: sampling evaluates every value per draw and may be slow",
                    values.len()
                ));
            }
            D::Kde {
                data: None,
                values,
                bandwidth: *bandwidth,
            }
        }
        D::Mixture { components } => D::Mixture {
            components: components
                .iter()
                .map(|c| {
                    Ok(eightball_model::MixtureComponent {
                        weight: c.weight,
                        dist: resolve_kde_data(model, base_dir, &c.dist, warnings)?,
                    })
                })
                .collect::<Result<_, String>>()?,
        },
        other => other.clone(),
    })
}

/// Downsample a series as a data entry's `resample:` says.
pub fn resample(
    series: &eightball_data::Series,
    r: &eightball_model::Resample,
) -> Result<eightball_data::Series, String> {
    use eightball_data::{Aggregation as A, Frequency as F};
    use eightball_model::{ResampleFrequency as To, ResampleHow as How};
    let to = match r.to {
        To::Daily => F::Daily,
        To::Weekly => F::Weekly,
        To::Monthly => F::Monthly,
        To::Quarterly => F::Quarterly,
        To::Yearly => F::Yearly,
    };
    let how = match r.how {
        How::Sum => A::Sum,
        How::Mean => A::Mean,
        How::Last => A::Last,
        How::First => A::First,
        How::Max => A::Max,
        How::Min => A::Min,
    };
    // Weekday enum order is Monday = 0 … Sunday = 6.
    let week_end = r.week_end.map_or(6, |d| d as u32);
    eightball_data::resample(series, to, how, week_end).map_err(|e| e.to_string())
}

/// Regressors that keep the pre-v3 row-by-row pairing: the same labels, labels that start with
/// the series' (known-future rows after it), or the same number of rows (differing dates then
/// warn W012 instead of silently shifting existing models).
fn pairs_row_by_row(series: &eightball_data::Series, regressor: &eightball_data::Series) -> bool {
    regressor.labels.starts_with(&series.labels) || regressor.values.len() == series.values.len()
}

/// A regressor's values on the dependent series' rows. Rows paired as before
/// ([`pairs_row_by_row`]), or rows without dates on either side: the values as they are. Otherwise an as-of join by
/// date (each period takes the latest regressor value on or before its date); with
/// `known_future` (Chronos-2 covariates) the join continues over up to `horizon` periods after
/// the series while the regressor has rows that late.
pub fn align_regressor(
    series: &eightball_data::Series,
    regressor: eightball_data::Series,
    known_future: bool,
    horizon: usize,
) -> Result<Vec<Option<f64>>, String> {
    use eightball_data::parse_date;
    let dated = |s: &eightball_data::Series| {
        s.time.is_some() && s.labels.iter().all(|l| parse_date(l).is_some())
    };
    if pairs_row_by_row(series, &regressor) || !dated(series) || !dated(&regressor) {
        return Ok(regressor.values);
    }
    let mut on = series.labels.clone();
    if known_future {
        let last = regressor.labels.iter().filter_map(|l| parse_date(l)).max();
        on.extend(
            eightball_data::future_labels(&series.labels, series.frequency, horizon)
                .into_iter()
                .take_while(|l| parse_date(l).is_some_and(|d| Some(d) <= last)),
        );
    }
    eightball_data::as_of(&regressor, &on).map_err(|e| e.to_string())
}

/// Warnings for forecasts whose regressors may not line up with the series: units or seasonal
/// adjustment that differ (W010; the data entry's fields, else its snapshot metadata) and a
/// regressor coarser than the series without `resample:`, which the as-of join forward-fills
/// (W011), and a dated regressor with as many rows as the series but other dates, which keeps
/// the row-by-row pairing (W012). Data that cannot be read is skipped (the run reports it).
pub fn alignment_warnings(
    model: &Model,
    base_dir: Option<&Path>,
) -> Vec<eightball_model::Diagnostic> {
    use eightball_data::Frequency as F;
    use eightball_model::{Adjustment, Diagnostic, Severity};
    let described = |name: &str| {
        let d = model.data.get(name)?;
        let meta = eightball_model::snapshot::read_meta(&snapshot_path(base_dir, &d.source));
        let units = d
            .units
            .clone()
            .or_else(|| meta.as_ref().and_then(|m| m.units.clone()));
        let adjustment = d
            .adjustment
            .filter(|a| *a != Adjustment::Unknown)
            .or(meta.map(|m| m.adjustment))
            .filter(|a| *a != Adjustment::Unknown);
        Some((units, adjustment))
    };
    let rank = |f: F| match f {
        F::Daily => Some(0),
        F::Weekly => Some(1),
        F::Monthly => Some(2),
        F::Quarterly => Some(3),
        F::Yearly => Some(4),
        F::Periods => None,
    };
    let mut out = vec![];
    for (name, f) in model
        .forecasts
        .iter()
        .filter(|(_, f)| f.hierarchy.is_none() && !f.regressors.is_empty())
    {
        let Some((units, adjustment)) = described(&f.series) else {
            continue;
        };
        let series = load_series(model, base_dir, &f.series).ok();
        for (i, r) in f.regressors.iter().enumerate() {
            let path = format!("forecasts.{name}.regressors[{i}].series");
            let mut warn = |code, message: String| {
                out.push(Diagnostic {
                    severity: Severity::Warning,
                    code,
                    path: path.clone(),
                    message,
                })
            };
            let Some((r_units, r_adjustment)) = described(&r.series) else {
                continue;
            };
            if let (Some(a), Some(b)) = (&units, &r_units)
                && a.trim() != b.trim()
            {
                warn(
                    "W010",
                    format!(
                        "'{}' is in {b:?} and '{}' in {a:?}: check the regression mixes these units on purpose",
                        r.series, f.series
                    ),
                );
            }
            if let (Some(a), Some(b)) = (adjustment, r_adjustment)
                && a != b
            {
                let word = |x: Adjustment| match x {
                    Adjustment::Sa => "seasonally adjusted",
                    _ => "not seasonally adjusted",
                };
                warn(
                    "W010",
                    format!(
                        "'{}' is {} but '{}' is {}: use the same seasonal adjustment for both",
                        r.series,
                        word(b),
                        f.series,
                        word(a)
                    ),
                );
            }
            if let (Some(s), Ok(x)) = (&series, load_series(model, base_dir, &r.series))
                && x.labels != s.labels
                && x.time.is_some()
                && s.time.is_some()
                && x.values.len() == s.values.len()
            {
                warn(
                    "W012",
                    format!(
                        "'{}' has as many rows as '{}' but different dates: rows are paired in order, not by date; give both the same dates (or resample both) to match by date",
                        r.series, f.series
                    ),
                );
            }
            let resampled = model
                .data
                .get(&r.series)
                .is_some_and(|d| d.resample.is_some());
            if let (Some(s), false, Ok(x)) =
                (&series, resampled, load_series(model, base_dir, &r.series))
                && x.labels != s.labels
                && x.time.is_some()
                && s.time.is_some()
                && rank(x.frequency) > rank(s.frequency)
                && rank(s.frequency).is_some()
            {
                let name = |f: F| format!("{f:?}").to_lowercase();
                warn(
                    "W011",
                    format!(
                        "'{}' is {} and '{}' {}: each value is repeated until the next one (as-of join); resample '{}' to {} or check this is intended",
                        r.series,
                        name(x.frequency),
                        f.series,
                        name(s.frequency),
                        f.series,
                        name(x.frequency)
                    ),
                );
            }
        }
    }
    out
}

/// Turn model events (labels or 1-based period numbers) into period indices.
pub fn resolve_events(
    events: &[eightball_model::EventSpec],
    series: &eightball_data::Series,
) -> Result<Vec<eightball_forecast::events::Event>, String> {
    use eightball_forecast::events::{Event, Repeat};
    use eightball_model::PeriodRef;
    let idx = |p: &PeriodRef, ev: &str| -> Result<usize, String> {
        match p {
            PeriodRef::Number(n) => {
                // A number that is also a label (yearly data: 2024) means that label.
                if let Some(i) =
                    eightball_data::period_index(&series.labels, series.frequency, &n.to_string())
                        .filter(|_| series.labels.iter().any(|l| l.parse::<u32>() == Ok(*n)))
                {
                    return Ok(i);
                }
                if *n >= 1 {
                    Ok(*n as usize - 1)
                } else {
                    Err(format!("event '{ev}': period numbers start at 1"))
                }
            }
            PeriodRef::Label(l) => {
                eightball_data::period_index(&series.labels, series.frequency, l)
                    .ok_or_else(|| format!("event '{ev}': no period matches '{l}'"))
            }
        }
    };
    events
        .iter()
        .map(|e| {
            Ok(Event {
                name: e.name.clone(),
                start: idx(&e.start, &e.name)?,
                duration: e.duration as usize,
                repeat: match (e.every, e.dates.is_empty()) {
                    (Some(k), _) => Repeat::Every {
                        interval: k as usize,
                    },
                    (None, false) => Repeat::Custom {
                        starts: e
                            .dates
                            .iter()
                            .map(|d| idx(d, &e.name))
                            .collect::<Result<_, _>>()?,
                    },
                    (None, true) => Repeat::Never,
                },
            })
        })
        .collect()
}

/// Dates of a table's dated rows: the `time` column (default: the first column of dates),
/// skipping rows whose `value` is 0.
pub fn event_dates(
    table: &eightball_data::Table,
    time: Option<&str>,
    value: Option<&str>,
) -> Result<Vec<String>, String> {
    use eightball_data::Cell;
    let time_col = match time {
        Some(t) => table.column(t).map_err(|e| e.to_string())?,
        None => table
            .columns
            .iter()
            .find(|c| {
                let mut cells = c.cells.iter().filter(|x| **x != Cell::Empty).peekable();
                cells.peek().is_some()
                    && cells.all(|x| eightball_data::parse_date(&x.text()).is_some())
            })
            .ok_or("no column of dates found")?,
    };
    let zero: Vec<bool> = match value {
        Some(v) => table
            .column(v)
            .map_err(|e| e.to_string())?
            .numbers()
            .iter()
            .map(|n| *n == Some(0.0))
            .collect(),
        None => vec![false; time_col.cells.len()],
    };
    Ok(time_col
        .cells
        .iter()
        .zip(zero)
        .filter(|(c, zero)| !zero && **c != Cell::Empty)
        .map(|(c, _)| c.text())
        .collect())
}

/// One event (duration 1) occurring in every period of `series` or its `horizon` that contains
/// one of `dates` (daily data: the period of that exact date). Other dates are ignored; none
/// left means no event.
pub fn date_event(
    name: &str,
    dates: &[String],
    series: &eightball_data::Series,
    horizon: usize,
) -> Result<Option<eightball_forecast::events::Event>, String> {
    use eightball_data::{Frequency, future_labels, parse_date};
    use eightball_forecast::events::{Event, Repeat};
    let starts: Vec<i64> = series
        .labels
        .iter()
        .chain(&future_labels(&series.labels, series.frequency, horizon))
        .map(|l| parse_date(l))
        .collect::<Option<_>>()
        .filter(|_| series.frequency != Frequency::Periods)
        .ok_or_else(|| format!("events_from '{name}': the series has no dates to place events"))?;
    let span = match series.frequency {
        Frequency::Weekly => 7,
        Frequency::Monthly => 31,
        Frequency::Quarterly => 92,
        _ => 366,
    };
    let mut periods: Vec<usize> = dates
        .iter()
        .filter_map(|d| parse_date(d))
        .filter_map(|t| {
            let i = starts.iter().rposition(|&s| s <= t)?;
            let inside = match series.frequency {
                Frequency::Daily => starts[i] == t,
                _ => t < starts.get(i + 1).copied().unwrap_or(starts[i] + span),
            };
            inside.then_some(i)
        })
        .collect();
    periods.sort_unstable();
    periods.dedup();
    Ok(periods.split_first().map(|(&start, rest)| Event {
        name: name.to_string(),
        start,
        duration: 1,
        repeat: if rest.is_empty() {
            Repeat::Never
        } else {
            Repeat::Custom {
                starts: rest.to_vec(),
            }
        },
    }))
}

/// As-published training values per backtest window, from `<source>.vintages.csv`
/// (`cutoff,date,value`): the window holding out from period `o` fits on the vintage of
/// `labels[o]`, by date; periods it lacks (published later) are missing.
pub fn backtest_vintages(
    model: &Model,
    base_dir: Option<&Path>,
    spec: &eightball_model::ForecastSpec,
    series: &eightball_data::Series,
) -> Result<eightball_forecast::Vintages, String> {
    let Some(v) = spec.validation.as_ref().filter(|v| v.vintages) else {
        return Ok(vec![]);
    };
    let name = &spec.series;
    let src = model
        .data
        .get(name)
        .ok_or_else(|| format!("unknown data source '{name}'"))?;
    let file = eightball_model::snapshot::vintages_path(&snapshot_path(base_dir, &src.source));
    let refresh = format!("run `8ball data refresh MODEL {name}`");
    let table = eightball_data::load(&file, None).map_err(|e| {
        format!(
            "data '{name}': vintages {}: {e} ({refresh})",
            file.display()
        )
    })?;
    let col = |c: &str| {
        table
            .column(c)
            .map_err(|e| format!("{}: {e}", file.display()))
    };
    let (cutoffs, dates, values) = (col("cutoff")?, col("date")?, col("value")?.numbers());
    let mut by_cutoff: BTreeMap<String, BTreeMap<String, Option<f64>>> = BTreeMap::new();
    for ((c, d), v) in cutoffs.cells.iter().zip(&dates.cells).zip(values) {
        by_cutoff.entry(c.text()).or_default().insert(d.text(), v);
    }
    v.origins(series.labels.len())
        .into_iter()
        .map(|origin| {
            let cutoff = &series.labels[origin];
            let vintage = by_cutoff.get(cutoff).ok_or_else(|| {
                format!("data '{name}': no vintage for backtest cut-off {cutoff} ({refresh})")
            })?;
            let training = series.labels[..origin]
                .iter()
                .map(|l| vintage.get(l).copied().flatten())
                .collect();
            Ok((origin, training))
        })
        .collect()
}

/// Explicit `events` plus one event per `events_from` data entry.
fn spec_events(
    model: &Model,
    base_dir: Option<&Path>,
    spec: &eightball_model::ForecastSpec,
    series: &eightball_data::Series,
) -> Result<Vec<eightball_forecast::events::Event>, String> {
    let mut events = resolve_events(&spec.events, series)?;
    for name in spec.events_from.as_ref().map_or(&[][..], |e| e.names()) {
        let (table, _) = load_data_entry(model, base_dir, name)?;
        let src = &model.data[name];
        let dates = event_dates(&table, src.time.as_deref(), src.value.as_deref())
            .map_err(|e| format!("data '{name}': {e}"))?;
        events.extend(date_event(name, &dates, series, spec.horizon as usize)?);
    }
    Ok(events)
}

fn snapshot_path(base_dir: Option<&Path>, source: &str) -> std::path::PathBuf {
    match base_dir {
        Some(d) => d.join(source),
        None => Path::new(source).to_path_buf(),
    }
}

fn arima_search(spec: &eightball_model::ForecastSpec) -> eightball_forecast::arima::Search {
    match spec.arima.as_ref().map(|a| a.search) {
        Some(eightball_model::ArimaSearch::Fast) => eightball_forecast::arima::Search::Fast,
        _ => eightball_forecast::arima::Search::Exact,
    }
}

/// Methods, ranking measure and validation of a forecast definition.
fn selection(
    spec: &eightball_model::ForecastSpec,
) -> Result<(Option<Vec<Method>>, ErrorMeasure, Validation), String> {
    let methods = match &spec.methods {
        // Fixed ARIMA orders imply the ARIMA method.
        MethodSelection::Auto(_) if spec.arima.as_ref().is_some_and(|a| a.order.is_some()) => {
            Some(vec![Method::Arima])
        }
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
        ErrorMetric::Mase => ErrorMeasure::Mase,
        ErrorMetric::Crps => ErrorMeasure::Crps,
        ErrorMetric::Wape => ErrorMeasure::Wape,
        ErrorMetric::Smape => ErrorMeasure::Smape,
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
                ValidationKind::RollingWindows => Validation::RollingWindows {
                    backtest_length: n,
                    stride: v.stride.unwrap_or(1) as usize,
                },
            }
        }
    };
    Ok((methods, measure, validation))
}

/// A hierarchy node's reconciled joint paths (every level forecast from the leaf data).
fn hierarchy_run(
    model: &Model,
    base_dir: Option<&Path>,
    name: &str,
    spec: &eightball_model::ForecastSpec,
    h: &eightball_model::HierarchySpec,
    seed: u64,
) -> Result<ForecastRun, String> {
    use eightball_forecast::hierarchy::{Request, Structure, forecast};
    use eightball_forecast::panel::PanelInput;
    use eightball_forecast::reconcile::{Edge, Method as Rm};
    let src = model
        .data
        .get(&spec.series)
        .ok_or_else(|| format!("unknown data source '{}'", spec.series))?;
    let resolve = |p: &str| base_dir.map_or_else(|| Path::new(p).to_path_buf(), |d| d.join(p));
    let (table, _) = load_data_entry(model, base_dir, &spec.series)?;
    let (time, value) = (src.time.as_deref(), src.value.as_deref());
    let (series, structure) = match (&h.id, &h.edges, h.keys.is_empty()) {
        (Some(id), Some(edges), true) => {
            let edges = match edges {
                eightball_model::HierarchyEdges::File(f) => {
                    eightball_forecast::reconcile::read_edges(&resolve(f))?
                }
                eightball_model::HierarchyEdges::Inline(list) => list
                    .iter()
                    .map(|e| Edge {
                        parent: e.parent.clone(),
                        child: e.child.clone(),
                    })
                    .collect(),
            };
            let p = eightball_data::panel(&table, id, time, value)
                .map_err(|e| format!("data '{}': {e}", spec.series))?;
            (p, Structure::Tree(edges))
        }
        (None, None, false) => {
            let (p, maps) = eightball_data::panel_by_keys(&table, &h.keys, time, value)
                .map_err(|e| format!("data '{}': {e}", spec.series))?;
            let values = p.iter().map(|s| s.name.clone()).zip(maps).collect();
            (
                p,
                Structure::Keys {
                    keys: h.keys.clone(),
                    values,
                    crossed: h.crossed,
                },
            )
        }
        _ => {
            return Err(format!(
                "forecast '{name}': hierarchy needs `id` with `edges`, or `keys`"
            ));
        }
    };
    let first = series
        .first()
        .ok_or_else(|| format!("data '{}' has no rows", spec.series))?;
    let (methods, measure, validation) = selection(spec)?;
    let horizon = spec.horizon as usize;
    let hint = first.frequency.season();
    let method = match h.method {
        eightball_model::ReconcileMethod::BottomUp => Rm::BottomUp,
        eightball_model::ReconcileMethod::TopDown => Rm::TopDown,
        eightball_model::ReconcileMethod::MiddleOut => Rm::MiddleOut,
        eightball_model::ReconcileMethod::Ols => Rm::Ols,
        eightball_model::ReconcileMethod::WlsStruct => Rm::WlsStruct,
        eightball_model::ReconcileMethod::WlsVar => Rm::WlsVar,
        eightball_model::ReconcileMethod::MintShrink => Rm::MintShrink,
    };
    let r = forecast(&Request {
        leaves: series
            .iter()
            .map(|s| PanelInput {
                id: &s.name,
                values: &s.values,
                period_hint: hint,
            })
            .collect(),
        structure,
        labels: eightball_data::future_labels(&first.labels, first.frequency, horizon),
        method,
        level: h.level.map(|l| l as usize),
        options: Options {
            horizon,
            methods,
            measure,
            validation,
            interval: spec.interval.unwrap_or(0.95),
            seed: mix64(seed ^ stream_id(&format!("forecast/{name}"))),
            arima_search: arima_search(spec),
            ..Options::default()
        },
        paths: PATHS,
        non_negative: h.non_negative,
    })
    .map_err(|e| format!("forecast '{name}': {e}"))?;
    let node = r
        .reconciliation
        .series
        .iter()
        .find(|s| s.id == h.node)
        .ok_or_else(|| {
            let ids: Vec<&str> = r
                .reconciliation
                .series
                .iter()
                .map(|s| s.id.as_str())
                .collect();
            format!(
                "forecast '{name}': no hierarchy node '{}' (nodes: {})",
                h.node,
                ids.join(", ")
            )
        })?;
    Ok(ForecastRun {
        paths: node.paths.clone(),
        note: format!(
            "forecast '{name}': node '{}' of a {}-node hierarchy, {} reconciliation of joint paths",
            h.node,
            r.reconciliation.series.len(),
            r.reconciliation.method
        ),
        summary: ForecastSummary {
            name: name.to_string(),
            method: format!(
                "node '{}', {} reconciliation",
                h.node, r.reconciliation.method
            ),
            observations: None,
            interval: spec.interval.unwrap_or(0.95),
            calibration: None,
            aggregate_coverage: None,
            backtest_vintages: vintage_status(model, spec),
        },
    })
}

/// Whether a validated forecast was backtested on as-published vintages: `Some(true)` with
/// `vintages`, `Some(false)` for a FRED-backed series without them (the only source with
/// vintages, so the only case the user can act on), `None` otherwise.
fn vintage_status(model: &Model, spec: &eightball_model::ForecastSpec) -> Option<bool> {
    let v = spec.validation.as_ref()?;
    let fred = model
        .data
        .get(&spec.series)
        .and_then(|d| d.fetch.as_ref())
        .is_some_and(|f| f["source"] == "fred");
    (v.vintages || fred).then_some(v.vintages)
}

pub type ForecastRuns = BTreeMap<String, ForecastRun>;

/// Forecast fits shared by runs of one model and data folder that differ only in decisions
/// (optimizer candidates, decision-table cells): fits read `data` and `forecasts`, never model
/// nodes, so they depend only on the seed. Filled by the first run with this seed (after it
/// validates the model); a run with another seed fits its own.
pub struct ForecastCache {
    seed: u64,
    runs: std::sync::OnceLock<Result<ForecastRuns, String>>,
}

impl ForecastCache {
    pub fn new(seed: u64) -> ForecastCache {
        ForecastCache {
            seed,
            runs: std::sync::OnceLock::new(),
        }
    }

    pub(crate) fn get(
        &self,
        seed: u64,
        fit: impl FnOnce() -> Result<ForecastRuns, String>,
    ) -> Option<&Result<ForecastRuns, String>> {
        (seed == self.seed).then(|| self.runs.get_or_init(fit))
    }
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
        if let Some(h) = &spec.hierarchy {
            out.insert(
                name.clone(),
                hierarchy_run(model, base_dir, name, spec, h, seed)?,
            );
            continue;
        }
        let series = load_series(model, base_dir, &spec.series)?;
        let known_future = spec.chronos_model == Some(eightball_model::ChronosModel::Chronos2Small);
        let regressors = spec
            .regressors
            .iter()
            .map(|r| {
                let s = load_series(model, base_dir, &r.series)?;
                Ok(eightball_forecast::RegressorInput {
                    name: r.series.clone(),
                    values: align_regressor(&series, s, known_future, spec.horizon as usize)
                        .map_err(|e| format!("data '{}': {e}", r.series))?,
                    lag: r.lag as usize,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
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
        let (methods, measure, validation) = selection(spec)?;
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
            events: spec_events(model, base_dir, spec, &series)?,
            vintages: backtest_vintages(model, base_dir, spec, &series)?,
            chronos_model: match spec.chronos_model {
                Some(eightball_model::ChronosModel::ChronosBoltSmall) => {
                    eightball_forecast::ChronosModel::ChronosBoltSmall
                }
                Some(eightball_model::ChronosModel::Chronos2Small) => {
                    eightball_forecast::ChronosModel::Chronos2Small
                }
                Some(eightball_model::ChronosModel::ChronosBoltTiny) | None => {
                    eightball_forecast::ChronosModel::ChronosBoltTiny
                }
            },
            arima: spec.arima.as_ref().and_then(|a| {
                a.order.map(|order| eightball_forecast::arima::Order {
                    p: order[0] as usize,
                    d: order[1] as usize,
                    q: order[2] as usize,
                    sp: a.seasonal[0] as usize,
                    sd: a.seasonal[1] as usize,
                    sq: a.seasonal[2] as usize,
                    m: series.frequency.season().unwrap_or(0),
                    constant: a.constant,
                })
            }),
            arima_search: arima_search(spec),
            ..Options::default()
        };
        let f = eightball_forecast::forecast(&series.values, &opts)
            .map_err(|e| format!("forecast '{name}': {e}"))?;
        let paths = f.paths.clone();
        let backtest_vintages = vintage_status(model, spec);
        let note = format!(
            "forecast '{name}': {} on {} observations (RMSE {:.4}{}){}",
            f.best.label,
            f.history.len(),
            f.best.fit.rmse,
            f.period
                .map(|m| format!(", season {m}"))
                .unwrap_or_default(),
            match backtest_vintages {
                Some(true) => "; backtest on as-published vintages",
                Some(false) => "; backtest on revised data",
                None => "",
            }
        );
        let summary = ForecastSummary {
            name: name.clone(),
            method: f.best.label.clone(),
            observations: Some(f.history.len()),
            interval: f.interval,
            calibration: f.calibration.clone(),
            aggregate_coverage: f.aggregate_coverage.clone(),
            backtest_vintages,
        };
        out.insert(
            name.clone(),
            ForecastRun {
                paths,
                note,
                summary,
            },
        );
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
