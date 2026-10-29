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
            let (forecast, error) = match forecast(inp.values, &o) {
                Ok(f) => (Some(f), None),
                Err(e) => (None, Some(e.to_string())),
            };
            PanelEntry {
                id: inp.id.to_string(),
                forecast,
                error,
            }
        })
        .collect();
    let mut wins: Vec<(String, usize)> = Vec::new();
    let (mut abs_error, mut abs_actual) = (0.0, 0.0);
    for f in entries.iter().filter_map(|e| e.forecast.as_ref()) {
        let label = f.best.method.label();
        match wins.iter_mut().find(|(l, _)| l == label) {
            Some(w) => w.1 += 1,
            None => wins.push((label.to_string(), 1)),
        }
        let v = &f.best.validation;
        if v.mad.is_finite() && v.n > 0 {
            abs_error += v.mad * v.n as f64;
            abs_actual += v.abs_actual;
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
        },
        entries,
    })
}
