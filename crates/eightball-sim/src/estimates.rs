//! Estimates from sales history (`estimates:` and `from_estimate`): price elasticity and
//! promotion lift on a data table, and the distribution a `from_estimate` assumption samples.
//! Estimates run on the data entry when the model runs, so refreshing its snapshot
//! re-estimates them.

use std::path::Path;

use eightball_data::Table;
use eightball_model::{
    Distribution, EstimateDist, EstimateKind, EstimateSpec, FromEstimate, Model, Param, Seasonality,
};
use eightball_stats::cpg::{self, ElasticityFit, LiftFit};
use eightball_stats::regress::Predictor;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Estimate {
    Elasticity(ElasticityFit),
    Lift(LiftFit),
}

impl Estimate {
    /// `(estimate, standard error, df)` of a parameter: `elasticity` or a coefficient term of an
    /// elasticity regression; `average_lift` or `average_dip` of a lift estimate.
    pub fn parameter(&self, name: &str) -> Result<(f64, f64, f64), String> {
        match self {
            Estimate::Elasticity(f) => {
                let term = if name == "elasticity" {
                    cpg::LOG_PRICE
                } else {
                    name
                };
                let c = f
                    .regression
                    .coefficients
                    .iter()
                    .find(|c| c.term == term)
                    .ok_or_else(|| {
                        let terms: Vec<&str> = f
                            .regression
                            .coefficients
                            .iter()
                            .map(|c| c.term.as_str())
                            .collect();
                        format!(
                            "the elasticity estimate has no parameter '{name}' (use 'elasticity' or a term: {})",
                            terms.join(", ")
                        )
                    })?;
                Ok((c.estimate, c.std_error, f.regression.df_resid))
            }
            Estimate::Lift(f) => {
                let a = match name {
                    "average_lift" => Some(&f.average_lift),
                    "average_dip" => f.average_dip.as_ref(),
                    _ => {
                        return Err(format!(
                            "a lift estimate offers 'average_lift' or 'average_dip', not '{name}'"
                        ));
                    }
                }
                .ok_or("no average dip: set dip_periods and have at least 2 promotions followed by unpromoted periods")?;
                Ok((a.estimate, a.std_error, a.df))
            }
        }
    }
}

/// Days since 1970-01-01 → (ISO year, ISO week).
fn iso_week(days: i64) -> (i64, i64) {
    // 1970-01-01 was a Thursday; the ISO week belongs to the year of its Thursday.
    let thursday = days - (days + 3).rem_euclid(7) + 3;
    let year: i64 = eightball_data::excel_serial_to_iso((thursday + 25_569) as f64)[..4]
        .parse()
        .expect("ISO date");
    let jan1 = eightball_data::parse_date(&format!("{year:04}-01-01")).expect("date");
    (year, (thursday - jan1) / 7 + 1)
}

/// Run an estimate on a table (rows in time order). `holiday_dates` are the dates behind the
/// spec's `holidays`.
pub fn estimate(
    table: &Table,
    spec: &EstimateSpec,
    holiday_dates: Option<&[String]>,
) -> Result<Estimate, String> {
    let series = eightball_data::series(table, spec.time.as_deref(), Some(&spec.units))
        .map_err(|e| e.to_string())?;
    let numbers = |col: Option<&String>| -> Result<Option<Vec<Option<f64>>>, String> {
        col.map(|c| {
            table
                .column(c)
                .map(|c| {
                    c.cells
                        .iter()
                        .map(|v| v.number().filter(|x| x.is_finite()))
                        .collect()
                })
                .map_err(|e| e.to_string())
        })
        .transpose()
    };
    let units: Vec<Option<f64>> = series
        .values
        .iter()
        .map(|v| v.filter(|x| x.is_finite()))
        .collect();
    let price = numbers(spec.price.as_ref())?;
    let promotion = numbers(spec.promotion.as_ref())?;
    let depth = numbers(spec.depth.as_ref())?;
    let dated = !spec.seasonality.is_none() || spec.holidays.is_some();
    let days: Vec<Option<i64>> = series
        .labels
        .iter()
        .map(|l| eightball_data::parse_date(l))
        .collect();
    if dated && series.time.is_none() {
        return Err(
            "seasonality and holidays need a date column: set `time` (no column of dates found)"
                .into(),
        );
    }
    let n_all = units.len();
    let holiday: Option<Vec<f64>> = match holiday_dates {
        Some(dates) if spec.holidays.is_some() => {
            let mut flags = vec![0.0; n_all];
            let name = spec.holidays.as_deref().unwrap_or("holidays");
            if let Some(e) = crate::forecasting::date_event(name, dates, &series, 0)? {
                let mut starts = vec![e.start];
                if let eightball_forecast::events::Repeat::Custom { starts: s } = e.repeat {
                    starts.extend(s);
                }
                for s in starts.into_iter().filter(|&s| s < n_all) {
                    flags[s] = 1.0;
                }
            }
            Some(flags)
        }
        _ => None,
    };
    let complete = |i: usize| {
        units[i].is_some()
            && [&price, &promotion, &depth]
                .iter()
                .all(|c| c.as_ref().is_none_or(|c| c[i].is_some()))
            && (!dated || days[i].is_some())
    };
    let rows: Vec<usize> = (0..n_all).filter(|&i| complete(i)).collect();
    let missing = n_all - rows.len();
    let pick =
        |v: &[Option<f64>]| -> Vec<f64> { rows.iter().map(|&i| v[i].unwrap_or(0.0)).collect() };
    let labels: Vec<String> = rows.iter().map(|&i| series.labels[i].clone()).collect();
    let y = pick(&units);
    let promoted: Option<Vec<bool>> = promotion
        .as_ref()
        .map(|p| rows.iter().map(|&i| p[i] != Some(0.0)).collect());
    let season = match spec.seasonality {
        Seasonality::None => None,
        s => Some(Predictor::Categorical {
            name: if s == Seasonality::Month {
                "month"
            } else {
                "week"
            }
            .into(),
            values: rows
                .iter()
                .map(|&i| {
                    let d = days[i].unwrap_or(0);
                    match s {
                        Seasonality::Month => {
                            eightball_data::excel_serial_to_iso((d + 25_569) as f64)[5..7]
                                .to_string()
                        }
                        _ => format!("{:02}", iso_week(d).1),
                    }
                })
                .collect(),
            reference: None,
        }),
    };
    let holiday = holiday.map(|h| Predictor::Numeric {
        name: "holiday".into(),
        values: rows.iter().map(|&i| h[i]).collect(),
    });
    let mut est = match spec.kind {
        EstimateKind::Elasticity => {
            let price = price.ok_or("an elasticity estimate needs `price`")?;
            let mut controls = Vec::new();
            if let Some(p) = &promoted {
                controls.push(Predictor::Numeric {
                    name: "promotion".into(),
                    values: p.iter().map(|&b| f64::from(u8::from(b))).collect(),
                });
            }
            if let Some(d) = &depth {
                controls.push(Predictor::Numeric {
                    name: "depth".into(),
                    values: pick(d),
                });
            }
            controls.extend(season);
            controls.extend(holiday);
            Estimate::Elasticity(
                cpg::elasticity(&labels, &y, &pick(&price), controls).map_err(|e| e.to_string())?,
            )
        }
        EstimateKind::Lift => {
            let promoted = promoted.ok_or("a lift estimate needs `promotion`")?;
            let mut controls = Vec::new();
            if spec.trend {
                controls.push(Predictor::Numeric {
                    name: "trend".into(),
                    values: rows.iter().map(|&i| (i + 1) as f64).collect(),
                });
            }
            controls.extend(season);
            controls.extend(holiday);
            Estimate::Lift(
                cpg::lift(&labels, &y, &promoted, controls, spec.dip_periods as usize)
                    .map_err(|e| e.to_string())?,
            )
        }
    };
    match &mut est {
        Estimate::Elasticity(f) => f.missing = missing,
        Estimate::Lift(f) => f.missing = missing,
    }
    Ok(est)
}

/// Run a model's estimate on its data entry (after `prepare`), with the holidays entry's dates.
pub fn run_estimate(
    model: &Model,
    base_dir: Option<&Path>,
    name: &str,
) -> Result<Estimate, String> {
    let spec = model
        .estimates
        .get(name)
        .ok_or_else(|| format!("unknown estimate '{name}'"))?;
    let (table, _) = crate::forecasting::load_data_entry(model, base_dir, &spec.data)?;
    let mut spec = spec.clone();
    if spec.time.is_none() {
        spec.time = model.data[&spec.data].time.clone();
    }
    let holidays = match &spec.holidays {
        Some(h) => {
            let (t, _) = crate::forecasting::load_data_entry(model, base_dir, h)?;
            let src = &model.data[h];
            Some(
                crate::forecasting::event_dates(&t, src.time.as_deref(), src.value.as_deref())
                    .map_err(|e| format!("data '{h}': {e}"))?,
            )
        }
        None => None,
    };
    estimate(&table, &spec, holidays.as_deref())
        .map_err(|e| format!("estimate '{name}' on data '{}': {e}", spec.data))
}

/// The distribution a `from_estimate` assumption samples: Normal(estimate, SE) or Student
/// t(estimate, SE, df).
pub fn distribution(
    model: &Model,
    base_dir: Option<&Path>,
    fe: &FromEstimate,
) -> Result<Distribution, String> {
    let (est, se, df) = run_estimate(model, base_dir, &fe.estimate)?
        .parameter(&fe.parameter)
        .map_err(|e| format!("estimate '{}': {e}", fe.estimate))?;
    Ok(match fe.dist {
        EstimateDist::Normal => Distribution::Normal {
            mean: Param::Number(est),
            sd: Param::Number(se),
        },
        EstimateDist::T => Distribution::StudentT {
            midpoint: Param::Number(est),
            scale: Param::Number(se),
            dof: Param::Number(df),
        },
    })
}
