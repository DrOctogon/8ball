//! Interval calibration from rolling-window backtests (ADR-0011).
//!
//! Coverage is always measured out of sample: model intervals are simulated from each fold's own
//! training prefix, and conformal intervals for a fold use only errors whose targets were observed
//! before that fold's origin. Final conformal intervals use every backtest error at each lead.

use serde::Serialize;

use crate::backtest::Backtest;

/// Errors needed at every lead before conformal intervals replace model intervals.
pub const MIN_WINDOWS: usize = 10;
/// Earlier errors needed before an online conformal interval is scored for a fold.
pub(crate) const MIN_ONLINE: usize = 5;
pub const LEVELS: [f64; 2] = [0.8, 0.95];

#[derive(Debug, Clone, Serialize)]
pub struct Calibration {
    /// Source of `lower`/`upper`: `conformal` (split-conformal on backtest errors) or `model`.
    pub interval_method: &'static str,
    /// Fewest scored backtest errors at any lead.
    pub min_windows: usize,
    pub coverage: Vec<Coverage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Coverage {
    pub level: f64,
    /// Share of observed backtest targets inside the model interval simulated at each origin.
    pub model: Option<f64>,
    pub model_n: usize,
    /// Share inside online conformal intervals built only from earlier observed errors.
    pub conformal: Option<f64>,
    pub conformal_n: usize,
}

/// Out-of-sample coverage of the forecast's interval for the sum and the mean over each backtest
/// window's horizon, from the same joint paths the forecast samples (`from_forecast` sums and
/// means them).
#[derive(Debug, Clone, Serialize)]
pub struct AggregateCoverage {
    /// The forecast's interval level.
    pub level: f64,
    /// Paths behind the interval: `model` (the method's paths simulated from each window's
    /// training prefix) or `conformal` (point forecast plus earlier windows' error vectors).
    pub interval_method: &'static str,
    /// Share of windows whose observed sum lies inside the interval of the paths' sums.
    pub sum: Option<f64>,
    pub mean: Option<f64>,
    /// Windows scored: every target observed and paths available.
    pub windows: usize,
}

/// `windows`: (observed targets, joint paths over those targets) per scored window.
pub(crate) fn aggregate_coverage(
    windows: &[(Vec<f64>, Vec<Vec<f64>>)],
    level: f64,
    interval_method: &'static str,
) -> AggregateCoverage {
    let inside = |mut sims: Vec<f64>, actual: f64| {
        sims.sort_by(f64::total_cmp);
        let lo = eightball_stats::percentile(&sims, (1.0 - level) / 2.0);
        let hi = eightball_stats::percentile(&sims, 1.0 - (1.0 - level) / 2.0);
        usize::from(lo <= actual && actual <= hi)
    };
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let (mut sum_hits, mut mean_hits) = (0, 0);
    for (actual, paths) in windows {
        sum_hits += inside(
            paths.iter().map(|p| p.iter().sum()).collect(),
            actual.iter().sum(),
        );
        mean_hits += inside(paths.iter().map(|p| mean(p)).collect(), mean(actual));
    }
    let n = windows.len();
    let share = |hits: usize| (n > 0).then(|| hits as f64 / n as f64);
    AggregateCoverage {
        level,
        interval_method,
        sum: share(sum_hits),
        mean: share(mean_hits),
        windows: n,
    }
}

/// The observed targets of a window, when every one is finite.
pub(crate) fn observed_window(values: &[Option<f64>], origin: usize, h: usize) -> Option<Vec<f64>> {
    values[origin..origin + h]
        .iter()
        .map(|v| v.filter(|v| v.is_finite()))
        .collect()
}

/// Conformal quantile of absolute errors: the ⌈(n+1)·level⌉-th smallest, infinite if n is too
/// small for the level.
fn quantile(mut abs: Vec<f64>, level: f64) -> f64 {
    abs.sort_by(f64::total_cmp);
    let rank = ((abs.len() + 1) as f64 * level).ceil() as usize;
    if rank == 0 || rank > abs.len() {
        f64::INFINITY
    } else {
        abs[rank - 1]
    }
}

pub(crate) struct Outcome {
    pub calibration: Calibration,
    /// Per-lead conformal half-widths at the nominal level, when conformal intervals are used.
    pub half_width: Option<Vec<f64>>,
    /// Signed errors per fold and lead (NaN where unobserved), for conformal paths.
    pub errors: Vec<Vec<f64>>,
}

/// `predictions[j]`: the selected method's forecast at fold j; `paths[j]`: its simulated paths
/// from fold j's training prefix (empty to skip model coverage).
pub(crate) fn assess(
    values: &[Option<f64>],
    bt: &Backtest,
    predictions: &[Option<Vec<f64>>],
    paths: &[Vec<Vec<f64>>],
    nominal: f64,
    allow_conformal: bool,
) -> Outcome {
    let h = bt.horizon;
    let mut errors = vec![vec![f64::NAN; h]; bt.folds.len()];
    // (target index, signed error) per lead.
    let mut by_lead: Vec<Vec<(usize, f64)>> = vec![Vec::new(); h];
    for (j, fold) in bt.folds.iter().enumerate() {
        let Some(pred) = &predictions[j] else {
            continue;
        };
        for k in 0..fold.horizon.min(pred.len()) {
            let t = fold.origin + k;
            if let Some(a) = values[t].filter(|v| v.is_finite())
                && pred[k].is_finite()
            {
                errors[j][k] = a - pred[k];
                by_lead[k].push((t, a - pred[k]));
            }
        }
    }
    let coverage = LEVELS
        .iter()
        .map(|&level| {
            let (mut mh, mut mn, mut ch, mut cn) = (0usize, 0usize, 0usize, 0usize);
            for (j, fold) in bt.folds.iter().enumerate() {
                for k in 0..fold.horizon.min(h) {
                    let e = errors[j][k];
                    if !e.is_finite() {
                        continue;
                    }
                    let actual = values[fold.origin + k].unwrap_or(f64::NAN);
                    if let Some(fold_paths) = paths.get(j).filter(|p| !p.is_empty()) {
                        let mut col: Vec<f64> = fold_paths.iter().map(|p| p[k]).collect();
                        col.sort_by(f64::total_cmp);
                        let lo = eightball_stats::percentile(&col, (1.0 - level) / 2.0);
                        let hi = eightball_stats::percentile(&col, 1.0 - (1.0 - level) / 2.0);
                        mn += 1;
                        mh += usize::from(lo <= actual && actual <= hi);
                    }
                    let earlier: Vec<f64> = by_lead[k]
                        .iter()
                        .filter(|(t, _)| *t < fold.origin)
                        .map(|(_, e)| e.abs())
                        .collect();
                    if earlier.len() >= MIN_ONLINE {
                        let q = quantile(earlier, level);
                        if q.is_finite() {
                            cn += 1;
                            ch += usize::from(e.abs() <= q);
                        }
                    }
                }
            }
            let share = |hits: usize, n: usize| (n > 0).then(|| hits as f64 / n as f64);
            Coverage {
                level,
                model: share(mh, mn),
                model_n: mn,
                conformal: share(ch, cn),
                conformal_n: cn,
            }
        })
        .collect();
    let min_windows = by_lead.iter().map(Vec::len).min().unwrap_or(0);
    let half_width: Vec<f64> = by_lead
        .iter()
        .map(|lead| quantile(lead.iter().map(|(_, e)| e.abs()).collect(), nominal))
        .collect();
    let usable =
        allow_conformal && min_windows >= MIN_WINDOWS && half_width.iter().all(|q| q.is_finite());
    let note = if !allow_conformal {
        Some("conformal intervals are not used for learned ensembles (weights were fit on the same folds)".into())
    } else if !usable {
        Some(format!(
            "model intervals kept: conformal needs at least {MIN_WINDOWS} backtest errors per lead and enough for the {:.0}% level (fewest: {min_windows})",
            100.0 * nominal
        ))
    } else {
        None
    };
    Outcome {
        calibration: Calibration {
            interval_method: if usable { "conformal" } else { "model" },
            min_windows,
            coverage,
            note,
        },
        half_width: usable.then_some(half_width),
        errors,
    }
}

/// Paths = point forecast + a whole fold's error vector (keeping cross-lead dependence); leads a
/// fold did not observe draw independently from that lead's errors.
pub(crate) fn paths(
    forecast: &[f64],
    errors: &[Vec<f64>],
    n_paths: usize,
    seed: u64,
) -> Vec<Vec<f64>> {
    let h = forecast.len();
    let pools: Vec<Vec<f64>> = (0..h)
        .map(|k| {
            errors
                .iter()
                .map(|e| e[k])
                .filter(|e| e.is_finite())
                .collect()
        })
        .collect();
    let stream = eightball_stats::rng::Stream::new(
        seed,
        eightball_stats::rng::stream_id("forecast/conformal"),
    );
    let pick = |u: f64, n: usize| ((u * n as f64) as usize).min(n.saturating_sub(1));
    (0..n_paths)
        .map(|p| {
            let fold = &errors[pick(stream.uniform(p as u64, 0), errors.len())];
            (0..h)
                .map(|k| {
                    let e = if fold[k].is_finite() {
                        fold[k]
                    } else if pools[k].is_empty() {
                        0.0
                    } else {
                        pools[k][pick(stream.uniform((p * h + k) as u64, 1), pools[k].len())]
                    };
                    forecast[k] + e
                })
                .collect()
        })
        .collect()
}
