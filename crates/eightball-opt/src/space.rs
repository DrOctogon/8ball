//! Decision space: every decision maps to one coordinate in [0, 1]; algorithms search the unit
//! cube and candidates are decoded (snapped to steps, discrete values and categories).

use std::collections::BTreeMap;

use eightball_model::{Decision, Model};

#[derive(Debug, Clone)]
pub struct Var {
    pub name: String,
    pub decision: Decision,
}

#[derive(Debug, Clone)]
pub struct Space {
    pub vars: Vec<Var>,
}

impl Space {
    pub fn new(model: &Model) -> Space {
        Space {
            vars: model
                .decisions
                .iter()
                .map(|(n, d)| Var {
                    name: n.clone(),
                    decision: d.clone(),
                })
                .collect(),
        }
    }

    pub fn dim(&self) -> usize {
        self.vars.len()
    }

    /// Number of distinct values of a variable (`None` = continuous without a step).
    pub fn levels(&self, i: usize) -> Option<u64> {
        match &self.vars[i].decision {
            Decision::Continuous { min, max, step, .. } => step
                .filter(|s| *s > 0.0)
                .map(|s| ((max - min) / s + 1e-9).floor() as u64 + 1),
            Decision::Integer { min, max, step, .. } => {
                let s = step.unwrap_or(1).max(1);
                Some(((max - min) / s) as u64 + 1)
            }
            Decision::Discrete { values } => Some(values.len() as u64),
            Decision::Categorical { values } => Some(values.len() as u64),
        }
    }

    /// Size of the whole grid when every variable is discrete.
    pub fn grid_size(&self) -> Option<u64> {
        (0..self.dim()).try_fold(1u64, |acc, i| {
            self.levels(i).and_then(|l| acc.checked_mul(l))
        })
    }

    /// Value of variable `i` at unit coordinate `u`.
    pub fn value(&self, i: usize, u: f64) -> f64 {
        let u = u.clamp(0.0, 1.0);
        let pick = |n: usize| ((u * n as f64) as usize).min(n.saturating_sub(1));
        match &self.vars[i].decision {
            Decision::Continuous { min, max, step, .. } => {
                let v = min + u * (max - min);
                match step.filter(|s| *s > 0.0) {
                    Some(s) => (min + ((v - min) / s).round() * s).min(*max),
                    None => v,
                }
            }
            Decision::Integer { min, max, step, .. } => {
                let s = step.unwrap_or(1).max(1) as f64;
                let k = ((max - min) as f64 / s).floor();
                *min as f64 + (u * k).round() * s
            }
            Decision::Discrete { values } => values[pick(values.len())],
            // Categorical decisions are 1-based indexes in formulas.
            Decision::Categorical { values } => (pick(values.len()) + 1) as f64,
        }
    }

    /// Unit coordinate of a value (inverse of `value`, centered in its cell for discrete kinds).
    pub fn unit(&self, i: usize, v: f64) -> f64 {
        let center = |k: usize, n: usize| (k as f64 + 0.5) / n.max(1) as f64;
        match &self.vars[i].decision {
            Decision::Continuous { min, max, .. } => {
                if max > min {
                    (v - min) / (max - min)
                } else {
                    0.5
                }
            }
            Decision::Integer { min, max, .. } => {
                if max > min {
                    (v - *min as f64) / (*max - *min) as f64
                } else {
                    0.5
                }
            }
            Decision::Discrete { values } => {
                let k = values
                    .iter()
                    .enumerate()
                    .min_by(|a, b| (a.1 - v).abs().total_cmp(&(b.1 - v).abs()))
                    .map_or(0, |(k, _)| k);
                center(k, values.len())
            }
            Decision::Categorical { values } => {
                center((v.round() as usize).saturating_sub(1), values.len())
            }
        }
        .clamp(0.0, 1.0)
    }

    pub fn decode(&self, u: &[f64]) -> BTreeMap<String, f64> {
        self.vars
            .iter()
            .enumerate()
            .map(|(i, v)| (v.name.clone(), self.value(i, u[i])))
            .collect()
    }

    /// Starting point: each decision's `initial` (or the simulator's default).
    pub fn initial(&self) -> Vec<f64> {
        (0..self.dim())
            .map(|i| {
                self.unit(
                    i,
                    eightball_sim::runner::default_decision_value(&self.vars[i].decision),
                )
            })
            .collect()
    }

    /// The `k`-th point of the full grid (mixed radix), as unit coordinates.
    pub fn grid_point(&self, mut k: u64) -> Vec<f64> {
        (0..self.dim())
            .map(|i| {
                let n = self.levels(i).unwrap_or(1);
                let j = k % n;
                k /= n;
                if n == 1 {
                    0.5
                } else {
                    j as f64 / (n - 1) as f64
                }
            })
            .collect()
    }

    /// Display text for a decision value (category name for categorical decisions).
    pub fn display(&self, name: &str, v: f64) -> String {
        match self
            .vars
            .iter()
            .find(|x| x.name == name)
            .map(|x| &x.decision)
        {
            Some(Decision::Categorical { values }) => values
                .get((v.round() as usize).saturating_sub(1))
                .cloned()
                .unwrap_or_default(),
            _ => format!("{v}"),
        }
    }
}
