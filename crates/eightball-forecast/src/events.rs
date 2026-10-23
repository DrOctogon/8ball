//! Events (Predictor's "View Events"): known occurrences — promotions, strikes, storms — that
//! moved the data. Event periods are replaced by a baseline before methods are fitted, so they
//! do not distort the forecast; each event's average effect (actual − baseline, per period of
//! the event) is then added back wherever the event recurs in the forecast horizon.

use serde::{Deserialize, Serialize};

/// When an event occurs. Indices are 0-based periods; indices ≥ the history length are
/// future periods.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Repeat {
    Never,
    /// Every `interval` periods from the start, into the forecast horizon as well.
    Every {
        interval: usize,
    },
    /// Additional starts (irregular intervals; may include future periods).
    Custom {
        starts: Vec<usize>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub name: String,
    pub start: usize,
    /// Periods one occurrence lasts (≥ 1).
    pub duration: usize,
    pub repeat: Repeat,
}

impl Event {
    /// First period of every occurrence before `end`.
    pub fn starts(&self, end: usize) -> Vec<usize> {
        let mut s = match &self.repeat {
            Repeat::Never => vec![self.start],
            Repeat::Every { interval } => {
                let step = (*interval).max(1);
                (self.start..end).step_by(step).collect()
            }
            Repeat::Custom { starts } => std::iter::once(self.start)
                .chain(starts.iter().copied())
                .collect(),
        };
        s.retain(|&t| t < end);
        s.sort_unstable();
        s.dedup();
        s
    }
}

/// Which event (index) and which period within it (0-based) covers each period.
pub type Layout = Vec<Option<(usize, usize)>>;

/// Lay events over `len` periods; errors on overlaps.
pub fn layout(events: &[Event], len: usize) -> Result<Layout, String> {
    let mut out: Layout = vec![None; len];
    for (e, ev) in events.iter().enumerate() {
        if ev.duration == 0 {
            return Err(format!("event '{}': duration must be at least 1", ev.name));
        }
        for s in ev.starts(len) {
            for k in 0..ev.duration {
                let t = s + k;
                if t >= len {
                    break;
                }
                if let Some((other, _)) = out[t] {
                    return Err(format!(
                        "events '{}' and '{}' overlap at period {}",
                        events[other].name,
                        ev.name,
                        t + 1
                    ));
                }
                out[t] = Some((e, k));
            }
        }
    }
    Ok(out)
}

/// Estimated effect of one event.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EventEffect {
    pub name: String,
    /// Average (actual − baseline) for each period of the event.
    pub effect: Vec<f64>,
    /// Effect relative to the baseline, per period of the event.
    pub relative: Vec<f64>,
    pub historical_occurrences: usize,
    /// Forecast periods (0-based within the horizon) the event covers.
    pub future_periods: Vec<usize>,
}

/// Average actual − baseline per event period over the historical occurrences.
pub fn effects(
    events: &[Event],
    hist: &Layout,
    y: &[f64],
    baseline: &[f64],
    future: &Layout,
) -> Vec<EventEffect> {
    events
        .iter()
        .enumerate()
        .map(|(e, ev)| {
            let mut sum = vec![0.0; ev.duration];
            let mut rel = vec![0.0; ev.duration];
            let mut cnt = vec![0usize; ev.duration];
            for (t, slot) in hist.iter().enumerate() {
                if let Some((i, k)) = *slot
                    && i == e
                    && baseline[t].is_finite()
                {
                    sum[k] += y[t] - baseline[t];
                    if baseline[t] != 0.0 {
                        rel[k] += (y[t] - baseline[t]) / baseline[t];
                    }
                    cnt[k] += 1;
                }
            }
            let occurrences = ev.starts(hist.len()).len();
            EventEffect {
                name: ev.name.clone(),
                effect: sum
                    .iter()
                    .zip(&cnt)
                    .map(|(s, &c)| if c > 0 { s / c as f64 } else { 0.0 })
                    .collect(),
                relative: rel
                    .iter()
                    .zip(&cnt)
                    .map(|(s, &c)| if c > 0 { s / c as f64 } else { 0.0 })
                    .collect(),
                historical_occurrences: occurrences,
                future_periods: future
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| matches!(s, Some((i, _)) if *i == e))
                    .map(|(k, _)| k)
                    .collect(),
            }
        })
        .collect()
}
