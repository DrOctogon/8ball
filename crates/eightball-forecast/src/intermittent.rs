//! Intermittent demand (ADR-0012): Syntetos–Boylan classification and the Croston, SBA and TSB
//! methods. Simulated paths keep zero periods: each step draws whether demand occurs and, if it
//! does, a historical non-zero size rescaled to the current smoothed size.

use serde::Serialize;

use crate::methods::{Method, Spec};

/// Syntetos–Boylan demand classes (cut-offs ADI 1.32, CV² 0.49).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DemandClass {
    Smooth,
    Erratic,
    Intermittent,
    Lumpy,
}

#[derive(Debug, Clone, Serialize)]
pub struct DemandProfile {
    pub class: DemandClass,
    /// Average demand interval: periods per non-zero demand.
    pub adi: f64,
    /// Squared coefficient of variation of the non-zero demand sizes.
    pub cv2: f64,
    /// Share of zero periods.
    pub zero_share: f64,
    /// Methods recommended for this class.
    pub recommended: Vec<Method>,
}

pub const ADI_CUTOFF: f64 = 1.32;
pub const CV2_CUTOFF: f64 = 0.49;

/// Classify a non-negative demand series. `None` for negative values, non-finite values or fewer
/// than two non-zero demands.
pub fn classify(y: &[f64]) -> Option<DemandProfile> {
    if y.iter().any(|v| !v.is_finite() || *v < 0.0) {
        return None;
    }
    let sizes: Vec<f64> = y.iter().copied().filter(|&v| v > 0.0).collect();
    if sizes.len() < 2 {
        return None;
    }
    let adi = y.len() as f64 / sizes.len() as f64;
    let mean = sizes.iter().sum::<f64>() / sizes.len() as f64;
    let var = sizes.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / sizes.len() as f64;
    let cv2 = var / (mean * mean);
    let class = match (adi >= ADI_CUTOFF, cv2 >= CV2_CUTOFF) {
        (false, false) => DemandClass::Smooth,
        (false, true) => DemandClass::Erratic,
        (true, false) => DemandClass::Intermittent,
        (true, true) => DemandClass::Lumpy,
    };
    let recommended = match class {
        DemandClass::Smooth | DemandClass::Erratic => vec![],
        DemandClass::Intermittent => vec![Method::Sba, Method::Croston],
        DemandClass::Lumpy => vec![Method::Sba, Method::Tsb],
    };
    Some(DemandProfile {
        class,
        adi,
        cv2,
        zero_share: 1.0 - sizes.len() as f64 / y.len() as f64,
        recommended,
    })
}

/// Whether the intermittent methods join the default candidate list.
pub fn is_intermittent(y: &[f64]) -> bool {
    classify(y).is_some_and(|p| matches!(p.class, DemandClass::Intermittent | DemandClass::Lumpy))
}

#[derive(Clone, Copy)]
struct State {
    /// Smoothed non-zero size.
    z: f64,
    /// Smoothed interval (Croston/SBA).
    p: f64,
    /// Smoothed demand probability (TSB).
    d: f64,
    /// Periods since the last demand.
    q: f64,
}

fn alpha(spec: &Spec) -> f64 {
    spec.params.alpha.unwrap_or(0.1)
}

fn point(method: Method, s: &State, a: f64) -> f64 {
    match method {
        Method::Croston => s.z / s.p,
        Method::Sba => (1.0 - a / 2.0) * s.z / s.p,
        _ => s.d * s.z,
    }
}

fn step(s: &mut State, v: f64, a: f64, b: f64) {
    s.q += 1.0;
    let hit = v > 0.0;
    s.d += b * (if hit { 1.0 } else { 0.0 } - s.d);
    if hit {
        s.z += a * (v - s.z);
        s.p += a * (s.q - s.p);
        s.q = 0.0;
    }
}

/// One-step fitted values (NaN up to the first demand) and the state after the last value.
fn filter(spec: &Spec, y: &[f64]) -> (Vec<f64>, Option<State>) {
    let (a, b) = (alpha(spec), spec.params.beta.unwrap_or(0.1));
    let mut fitted = vec![f64::NAN; y.len()];
    let Some(first) = y.iter().position(|&v| v > 0.0) else {
        return (fitted, None);
    };
    let interval = (first + 1) as f64;
    let mut s = State {
        z: y[first],
        p: interval,
        d: 1.0 / interval,
        q: 0.0,
    };
    for t in first + 1..y.len() {
        fitted[t] = point(spec.method, &s, a);
        step(&mut s, y[t], a, b);
    }
    (fitted, Some(s))
}

pub(crate) fn run(spec: &Spec, y: &[f64], h: usize) -> (Vec<f64>, Vec<f64>) {
    let (fitted, state) = filter(spec, y);
    let f = state.map_or(0.0, |s| point(spec.method, &s, alpha(spec)));
    (fitted, vec![f; h])
}

/// Paths with explicit zero periods. Occurrence probability is 1/p (Croston/SBA) or d (TSB);
/// sizes are bootstrapped from history and rescaled so the path mean matches the point forecast.
pub(crate) fn paths(spec: &Spec, y: &[f64], h: usize, n_paths: usize, seed: u64) -> Vec<Vec<f64>> {
    let (_, state) = filter(spec, y);
    let sizes: Vec<f64> = y.iter().copied().filter(|&v| v > 0.0).collect();
    let Some(start) = state else {
        return vec![vec![0.0; h]; n_paths];
    };
    let mean = sizes.iter().sum::<f64>() / sizes.len() as f64;
    let (a, b) = (alpha(spec), spec.params.beta.unwrap_or(0.1));
    let stream = eightball_stats::rng::Stream::new(
        seed,
        eightball_stats::rng::stream_id("forecast/intermittent"),
    );
    (0..n_paths)
        .map(|p| {
            let mut s = start;
            (0..h)
                .map(|k| {
                    let i = (p * h + k) as u64;
                    let prob = match spec.method {
                        Method::Tsb => s.d,
                        _ => 1.0 / s.p,
                    }
                    .clamp(0.0, 1.0);
                    let raw = if stream.uniform(i, 0) < prob {
                        let u = stream.uniform(i, 1);
                        let pick = ((u * sizes.len() as f64) as usize).min(sizes.len() - 1);
                        sizes[pick] * s.z / mean
                    } else {
                        0.0
                    };
                    // The state sees the unbiased draw; SBA's output carries its correction.
                    step(&mut s, raw, a, b);
                    if spec.method == Method::Sba {
                        raw * (1.0 - a / 2.0)
                    } else {
                        raw
                    }
                })
                .collect()
        })
        .collect()
}
