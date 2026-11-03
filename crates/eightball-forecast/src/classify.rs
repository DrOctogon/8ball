//! ABC/XYZ item classification for inventory planning, with the Syntetos–Boylan demand class.
//!
//! ABC ranks items by total value (the summed column: units, or revenue if that is what the column
//! holds). An item is A while the cumulative share *before* it is below `a`, B while below `b`, C
//! otherwise, so the largest item is always A. XYZ uses the coefficient of variation (population
//! SD / mean) of per-period values: X ≤ `x`, Y ≤ `y`, Z otherwise (and Z when the mean is zero).

use serde::Serialize;

use crate::intermittent::{DemandProfile, classify};

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Cutoffs {
    pub a: f64,
    pub b: f64,
    pub x: f64,
    pub y: f64,
}

impl Default for Cutoffs {
    fn default() -> Self {
        Cutoffs {
            a: 0.8,
            b: 0.95,
            x: 0.5,
            y: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemClass {
    pub id: String,
    pub periods: usize,
    pub total: f64,
    pub share: f64,
    /// Cumulative share including this item, in ABC order.
    pub cumulative_share: f64,
    pub abc: char,
    pub mean: f64,
    pub cv: f64,
    pub xyz: char,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub demand: Option<DemandProfile>,
}

/// Classify items; missing periods are ignored. Output is in ABC order (largest total first).
pub fn abc_xyz(
    items: &[(String, Vec<Option<f64>>)],
    cut: Cutoffs,
) -> Result<Vec<ItemClass>, String> {
    if !(0.0 < cut.a && cut.a < cut.b && cut.b <= 1.0 && 0.0 < cut.x && cut.x < cut.y) {
        return Err("cut-offs need 0 < a < b ≤ 1 and 0 < x < y".into());
    }
    let mut rows: Vec<ItemClass> = items
        .iter()
        .map(|(id, values)| {
            let v: Vec<f64> = values
                .iter()
                .flatten()
                .copied()
                .filter(|x| x.is_finite())
                .collect();
            let n = v.len().max(1) as f64;
            let total: f64 = v.iter().sum();
            let mean = total / n;
            let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt();
            let cv = if mean > 0.0 { sd / mean } else { f64::INFINITY };
            ItemClass {
                id: id.clone(),
                periods: v.len(),
                total,
                share: 0.0,
                cumulative_share: 0.0,
                abc: 'C',
                mean,
                cv,
                xyz: if cv <= cut.x {
                    'X'
                } else if cv <= cut.y {
                    'Y'
                } else {
                    'Z'
                },
                demand: classify(&v),
            }
        })
        .collect();
    if rows.iter().any(|r| r.total < 0.0) {
        return Err("ABC needs non-negative totals".into());
    }
    let grand: f64 = rows.iter().map(|r| r.total).sum();
    if !(grand > 0.0) {
        return Err("ABC needs a positive grand total".into());
    }
    rows.sort_by(|p, q| q.total.total_cmp(&p.total).then_with(|| p.id.cmp(&q.id)));
    let mut before = 0.0;
    for r in &mut rows {
        r.share = r.total / grand;
        r.abc = if before < cut.a {
            'A'
        } else if before < cut.b {
            'B'
        } else {
            'C'
        };
        before += r.share;
        r.cumulative_share = before;
    }
    Ok(rows)
}
