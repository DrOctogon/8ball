//! Learned ensembles (ADR-0015): per-lead non-negative weights summing to one, fit by least
//! squares on earlier rolling-window folds and judged on later folds that the weights never saw.

use serde::Serialize;

use crate::backtest::{Backtest, Pairs};
use crate::{ErrorMeasure, Method, score};

/// Folds needed before a learned ensemble is attempted.
pub const MIN_FOLDS: usize = 6;

#[derive(Debug, Clone, Serialize)]
pub struct LearnedEnsemble {
    /// True if it beat both the best single method and the equal-weight ensemble on later folds.
    pub kept: bool,
    pub reason: String,
    pub members: Vec<Method>,
    /// `weights[k][i]`: weight of `members[i]` at lead k + 1.
    pub weights: Vec<Vec<f64>>,
    pub fit_folds: usize,
    pub test_folds: usize,
    /// Scores (chosen measure) on the later test folds.
    pub score: f64,
    pub equal_weight_score: f64,
    pub best_single: Method,
    pub best_single_score: f64,
    #[serde(skip)]
    pub(crate) test_metrics: crate::Metrics,
}

/// Euclidean projection onto the probability simplex (Duchi et al., 2008).
fn project(v: &[f64]) -> Vec<f64> {
    let mut u = v.to_vec();
    u.sort_by(|a, b| b.total_cmp(a));
    let (mut cum, mut theta) = (0.0, 0.0);
    for (j, x) in u.iter().enumerate() {
        cum += x;
        let t = (cum - 1.0) / (j + 1) as f64;
        if x - t > 0.0 {
            theta = t;
        }
    }
    v.iter().map(|x| (x - theta).max(0.0)).collect()
}

/// argmin ‖Xw − y‖² over the simplex by projected gradient (step 1/trace(XᵀX)).
pub fn simplex_least_squares(x: &[Vec<f64>], y: &[f64]) -> Vec<f64> {
    let d = x.first().map_or(0, Vec::len);
    let scale = y
        .iter()
        .chain(x.iter().flatten())
        .fold(0.0f64, |m, v| m.max(v.abs()))
        .max(f64::MIN_POSITIVE);
    let trace: f64 = x.iter().flatten().map(|v| (v / scale).powi(2)).sum();
    let mut w = vec![1.0 / d as f64; d];
    if trace <= 0.0 {
        return w;
    }
    for _ in 0..5000 {
        let mut grad = vec![0.0; d];
        for (row, &target) in x.iter().zip(y) {
            let r = row.iter().zip(&w).map(|(a, b)| a * b).sum::<f64>() / scale - target / scale;
            for (g, a) in grad.iter_mut().zip(row) {
                *g += r * a / scale;
            }
        }
        let next = project(
            &w.iter()
                .zip(&grad)
                .map(|(wi, g)| wi - g / trace)
                .collect::<Vec<_>>(),
        );
        let moved = next.iter().zip(&w).map(|(a, b)| (a - b).abs()).sum::<f64>();
        w = next;
        if moved < 1e-12 {
            break;
        }
    }
    w
}

/// `None` when too few valid methods or folds; otherwise the fitted ensemble and its verdict.
pub(crate) fn learn(
    values: &[Option<f64>],
    bt: &Backtest,
    measure: ErrorMeasure,
) -> Option<LearnedEnsemble> {
    let members: Vec<Method> = bt
        .methods
        .iter()
        .filter(|m| m.valid && m.score.is_finite())
        .map(|m| m.method)
        .collect();
    let n = bt.folds.len();
    if members.len() < 2 || n < MIN_FOLDS {
        return None;
    }
    let test_start = n - n / 3;
    let cutoff = bt.folds[test_start].origin;
    // Fit folds must have every target observed before the first test origin.
    let fit: Vec<usize> = (0..test_start)
        .filter(|&j| bt.folds[j].origin + bt.folds[j].horizon <= cutoff)
        .collect();
    if fit.len() < 3 {
        return None;
    }
    let pred = |j: usize, m: Method| -> &[f64] {
        &bt.folds[j]
            .methods
            .iter()
            .find(|f| f.method == m)
            .expect("valid members have a forecast at every fold")
            .forecast
    };
    let weights: Vec<Vec<f64>> = (0..bt.horizon)
        .map(|k| {
            let (mut x, mut y) = (Vec::new(), Vec::new());
            for &j in &fit {
                let fold = &bt.folds[j];
                if let Some(a) = values
                    .get(fold.origin + k)
                    .copied()
                    .flatten()
                    .filter(|v| k < fold.horizon && v.is_finite())
                {
                    x.push(members.iter().map(|&m| pred(j, m)[k]).collect());
                    y.push(a);
                }
            }
            if y.len() < 2 {
                vec![1.0 / members.len() as f64; members.len()]
            } else {
                simplex_least_squares(&x, &y)
            }
        })
        .collect();
    let equal = vec![vec![1.0 / members.len() as f64; members.len()]; bt.horizon];
    let evaluate = |w: &[Vec<f64>]| {
        let mut pairs = Pairs::default();
        for (j, fold) in bt.folds.iter().enumerate().take(n).skip(test_start) {
            for (k, wk) in w.iter().enumerate().take(fold.horizon) {
                let t = fold.origin + k;
                if let Some(a) = values[t].filter(|v| v.is_finite()) {
                    let p: f64 = members
                        .iter()
                        .zip(wk)
                        .map(|(&m, wi)| wi * pred(j, m)[k])
                        .sum();
                    pairs.push(a, p, values[t - 1].unwrap_or(f64::NAN), fold.scale);
                }
            }
        }
        pairs.metrics()
    };
    let learned = evaluate(&weights);
    let learned_score = score(&learned, measure);
    let equal_score = score(&evaluate(&equal), measure);
    let (best_single, best_single_score) = members
        .iter()
        .enumerate()
        .map(|(i, &m)| {
            let mut one = vec![vec![0.0; members.len()]; bt.horizon];
            one.iter_mut().for_each(|w| w[i] = 1.0);
            (m, score(&evaluate(&one), measure))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let kept = learned_score < best_single_score && learned_score < equal_score;
    let reason = if kept {
        "beat the best single method and the equal-weight ensemble on later folds".into()
    } else if learned_score >= best_single_score {
        format!("dropped: {} was better on later folds", best_single.label())
    } else {
        "dropped: the equal-weight ensemble was better on later folds".into()
    };
    Some(LearnedEnsemble {
        kept,
        reason,
        members,
        weights,
        fit_folds: fit.len(),
        test_folds: n - test_start,
        score: learned_score,
        equal_weight_score: equal_score,
        best_single,
        best_single_score,
        test_metrics: learned,
    })
}
