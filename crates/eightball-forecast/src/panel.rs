//! Many series with one set of options: per-series method selection in parallel, and accuracy
//! pooled across the panel.

use rayon::prelude::*;
use serde::Serialize;

use crate::{Forecast, Options, forecast};

/// One series of a panel.
pub struct PanelInput<'a> {
    pub id: &'a str,
    pub values: &'a [Option<f64>],
    /// Seasonal period suggested by the series' frequency (overrides `Options::period_hint`).
    pub period_hint: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PanelEntry {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forecast: Option<Forecast>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Pre-fit data-quality findings (errors here mean the series was not fitted).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub quality: Vec<crate::quality::Issue>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PanelSummary {
    pub series: usize,
    pub failed: usize,
    /// How often each method was best, most frequent first.
    pub wins: Vec<(String, usize)>,
    /// Validation WAPE (%) of the chosen methods pooled over the panel: Σ|error| / Σ|actual|,
    /// so large series weigh more than small ones.
    pub wape: f64,
    /// Validation sMAPE (%) pooled over every scored pair of the chosen methods.
    pub smape: f64,
    /// Series with at least one data-quality finding.
    pub flagged: usize,
    /// Backtest interval coverage pooled over series (rolling windows only).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub coverage: Vec<crate::calibrate::Coverage>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Panel {
    pub entries: Vec<PanelEntry>,
    pub summary: PanelSummary,
}

/// Forecast every series with the same options; results keep input order. A series that
/// cannot be forecast gets an error entry instead of failing the panel. Regressors and events
/// describe a single series, so they are rejected here.
pub fn forecast_panel(inputs: &[PanelInput], opts: &Options) -> Result<Panel, String> {
    if !opts.regressors.is_empty() || !opts.events.is_empty() {
        return Err("regressors and events are not supported for panel forecasts yet".into());
    }
    let entries: Vec<PanelEntry> = inputs
        .par_iter()
        .map(|inp| {
            let o = Options {
                period_hint: inp.period_hint.or(opts.period_hint),
                ..opts.clone()
            };
            let quality = crate::quality::check(inp.values, &o);
            let (forecast, error) = match crate::quality::blocking(&quality) {
                Some(reason) => (None, Some(reason)),
                None => match forecast(inp.values, &o) {
                    Ok(f) => (Some(f), None),
                    Err(e) => (None, Some(e.to_string())),
                },
            };
            PanelEntry {
                id: inp.id.to_string(),
                forecast,
                error,
                quality,
            }
        })
        .collect();
    let mut wins: Vec<(String, usize)> = Vec::new();
    let (mut abs_error, mut abs_actual) = (0.0, 0.0);
    let (mut smape_sum, mut smape_n) = (0.0, 0usize);
    // (model hits, model n, conformal hits, conformal n) per level.
    let mut cover = [(0.0, 0usize, 0.0, 0usize); crate::calibrate::LEVELS.len()];
    for f in entries.iter().filter_map(|e| e.forecast.as_ref()) {
        if let Some(c) = &f.calibration {
            for (acc, cv) in cover.iter_mut().zip(&c.coverage) {
                acc.0 += cv.model.unwrap_or(0.0) * cv.model_n as f64;
                acc.1 += cv.model_n;
                acc.2 += cv.conformal.unwrap_or(0.0) * cv.conformal_n as f64;
                acc.3 += cv.conformal_n;
            }
        }
        let label = f.best.method.label();
        match wins.iter_mut().find(|(l, _)| l == label) {
            Some(w) => w.1 += 1,
            None => wins.push((label.to_string(), 1)),
        }
        let v = &f.best.validation;
        if v.mad.is_finite() && v.n > 0 {
            abs_error += v.abs_error;
            abs_actual += v.abs_actual;
            smape_sum += v.smape_sum;
            smape_n += v.smape_n;
        }
    }
    wins.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let failed = entries.iter().filter(|e| e.error.is_some()).count();
    Ok(Panel {
        summary: PanelSummary {
            series: entries.len(),
            failed,
            wins,
            wape: if abs_actual > 0.0 {
                100.0 * abs_error / abs_actual
            } else {
                f64::NAN
            },
            smape: if smape_n > 0 {
                smape_sum / smape_n as f64
            } else {
                f64::NAN
            },
            flagged: entries.iter().filter(|e| !e.quality.is_empty()).count(),
            coverage: if cover.iter().any(|c| c.1 + c.3 > 0) {
                crate::calibrate::LEVELS
                    .iter()
                    .zip(cover)
                    .map(|(&level, (mh, mn, ch, cn))| crate::calibrate::Coverage {
                        level,
                        model: (mn > 0).then(|| mh / mn as f64),
                        model_n: mn,
                        conformal: (cn > 0).then(|| ch / cn as f64),
                        conformal_n: cn,
                    })
                    .collect()
            } else {
                vec![]
            },
        },
        entries,
    })
}
