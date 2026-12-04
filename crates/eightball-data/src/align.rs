//! Frequency alignment of dated series: calendar resampling (downsampling only) and as-of joins.
//! Both match pandas (`oracles/gen_resample.py`): `resample` is `Series.resample(rule)` with
//! `'D'`, `'W-<week_end>'`, `'MS'`, `'QS'` or `'YS'` and `min_count=1` for `sum`; `as_of` is
//! `merge_asof(direction="backward")`.

use crate::{DataError, Frequency, Series, excel_serial_to_iso, parse_date};

/// How the values of one resampled period combine. Missing values are skipped; a period with
/// no values is missing (also for `Sum`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aggregation {
    Sum,
    Mean,
    Last,
    First,
    Max,
    Min,
}

/// Finer to coarser; `None` for periods without dates.
fn rank(f: Frequency) -> Option<u8> {
    match f {
        Frequency::Daily => Some(0),
        Frequency::Weekly => Some(1),
        Frequency::Monthly => Some(2),
        Frequency::Quarterly => Some(3),
        Frequency::Yearly => Some(4),
        Frequency::Periods => None,
    }
}

fn iso(days: i64) -> String {
    excel_serial_to_iso((days + 25_569) as f64)
}

fn dates(labels: &[String]) -> Result<Vec<i64>, DataError> {
    labels
        .iter()
        .map(|l| {
            parse_date(l).ok_or_else(|| {
                DataError::Invalid(format!(
                    "'{l}' is not a date (resampling and date alignment need a time column of dates)"
                ))
            })
        })
        .collect()
}

/// Label day of the period that contains `day`: the week's last day (weeks end on `week_end`,
/// 0 = Monday … 6 = Sunday), else the first day of the month, quarter or year.
fn period_of(day: i64, to: Frequency, week_end: u32) -> i64 {
    let (y, m) = {
        let s = iso(day);
        (s[..4].to_string(), s[5..7].parse::<u32>().unwrap_or(1))
    };
    let first = |m: u32| parse_date(&format!("{y}-{m:02}-01")).unwrap_or(day);
    match to {
        // 1970-01-01 was a Thursday (3 with Monday = 0).
        Frequency::Weekly => day + (i64::from(week_end) - (day + 3).rem_euclid(7)).rem_euclid(7),
        Frequency::Monthly => first(m),
        Frequency::Quarterly => first((m - 1) / 3 * 3 + 1),
        Frequency::Yearly => first(1),
        Frequency::Daily | Frequency::Periods => day,
    }
}

/// Downsample a dated series to calendar periods: weeks labelled by their last day, months,
/// quarters and years by their first day (`YYYY-MM-DD`), days by the date. Every period from
/// the first row's to the last row's is present; periods without values are missing.
/// Upsampling (to a finer frequency than the series') is refused.
pub fn resample(
    series: &Series,
    to: Frequency,
    how: Aggregation,
    week_end: u32,
) -> Result<Series, DataError> {
    let target =
        rank(to).ok_or_else(|| DataError::Invalid("resample needs a calendar frequency".into()))?;
    if rank(series.frequency).is_some_and(|from| from > target) {
        let name = |f: Frequency| format!("{f:?}").to_lowercase();
        return Err(DataError::Invalid(format!(
            "cannot resample {} data to {}: upsampling is not supported (resample to the same or a coarser frequency)",
            name(series.frequency),
            name(to)
        )));
    }
    let mut rows: Vec<(i64, Option<f64>)> = dates(&series.labels)?
        .into_iter()
        .zip(series.values.iter().copied())
        .collect();
    // Stable: rows of one day keep file order (first/last).
    rows.sort_by_key(|r| r.0);
    let span = match to {
        Frequency::Weekly => 7,
        Frequency::Monthly => 31,
        Frequency::Quarterly => 92,
        Frequency::Yearly => 366,
        Frequency::Daily | Frequency::Periods => 1,
    };
    let (mut labels, mut values) = (vec![], vec![]);
    if let (Some(a), Some(b)) = (rows.first(), rows.last()) {
        let (mut p, end) = (period_of(a.0, to, week_end), period_of(b.0, to, week_end));
        let mut i = 0;
        loop {
            let mut vals = vec![];
            while i < rows.len() && period_of(rows[i].0, to, week_end) == p {
                vals.extend(rows[i].1.filter(|v| !v.is_nan()));
                i += 1;
            }
            labels.push(iso(p));
            values.push(match (vals.first(), vals.last()) {
                (None, _) | (_, None) => None,
                (Some(&f), Some(&l)) => Some(match how {
                    Aggregation::Sum => vals.iter().sum(),
                    Aggregation::Mean => vals.iter().sum::<f64>() / vals.len() as f64,
                    Aggregation::First => f,
                    Aggregation::Last => l,
                    Aggregation::Max => vals.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                    Aggregation::Min => vals.iter().copied().fold(f64::INFINITY, f64::min),
                }),
            });
            if p >= end {
                break;
            }
            // `span` days after a period's label day is inside the next period.
            p = period_of(p + span, to, week_end);
        }
    }
    Ok(Series {
        name: series.name.clone(),
        time: series.time.clone(),
        labels,
        values,
        frequency: to,
    })
}

/// As-of join: for each date in `on`, the value of the latest `series` row dated on or before
/// it (the last such row in file order on ties), or `None` before the first row. Values are
/// taken as they are, missing ones included.
pub fn as_of(series: &Series, on: &[String]) -> Result<Vec<Option<f64>>, DataError> {
    let mut rows: Vec<(i64, Option<f64>)> = dates(&series.labels)?
        .into_iter()
        .zip(series.values.iter().copied())
        .collect();
    rows.sort_by_key(|r| r.0);
    Ok(dates(on)?
        .into_iter()
        .map(|t| {
            rows.partition_point(|r| r.0 <= t)
                .checked_sub(1)
                .and_then(|k| rows[k].1)
        })
        .collect())
}
