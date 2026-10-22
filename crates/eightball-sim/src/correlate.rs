#![allow(clippy::needless_range_loop)] // index form mirrors the matrix math
//! Correlating assumptions by rearranging or transforming their uniforms.
//!
//! Coefficients in the model are rank (Spearman) correlations, as in Crystal Ball.
//! - `iman_conover` (default): reorders each block's uniforms to match the target rank
//!   correlation. Marginals are untouched, so Latin hypercube / Sobol stratification survives.
//! - `gaussian_copula` / `t_copula`: transforms uniforms through a correlated normal (or t)
//!   vector, using ρ_pearson = 2·sin(π·ρ_s/6) so the target is still a rank correlation.

use eightball_model::{CorrelationMethod, Correlations, Distribution};
use eightball_stats::{Dist, rng::Stream, rng::stream_id};
use statrs_shim::{norm_cdf, norm_ppf};

use crate::linalg::{Mat, cholesky, repair_correlation};

/// Normal cdf/ppf via eightball-stats distributions (keeps one numeric source of truth).
mod statrs_shim {
    use std::sync::OnceLock;

    use eightball_model::Distribution;
    use eightball_stats::Dist;

    fn std_normal() -> &'static Dist {
        static N: OnceLock<Dist> = OnceLock::new();
        N.get_or_init(|| {
            Dist::from_model(
                &Distribution::Normal {
                    mean: 0.0.into(),
                    sd: 1.0.into(),
                },
                None,
            )
            .expect("standard normal")
        })
    }
    pub fn norm_ppf(u: f64) -> f64 {
        std_normal().ppf(u)
    }
    pub fn norm_cdf(x: f64) -> f64 {
        std_normal().cdf(x)
    }
}

#[derive(Debug, Clone)]
pub struct Correlator {
    pub method: CorrelationMethod,
    /// Positions (into the runner's assumption list) of the correlated assumptions.
    pub members: Vec<usize>,
    /// Stream ids for the members (for Iman–Conover score permutations).
    streams: Vec<u64>,
    /// Target matrix after repair (rank correlations).
    pub target: Mat,
    /// Whether the user's matrix had to be adjusted to be valid.
    pub repaired: bool,
    /// Cholesky factor of the (Pearson-converted, for copulas) target.
    chol: Mat,
    t_dof: f64,
    t_dist: Option<Dist>,
    chi2: Option<Dist>,
}

/// Iman–Conover needs enough trials per block to estimate the score correlation.
const MIN_IC_BLOCK: usize = 8;

impl Correlator {
    /// `names` are the runner's assumptions in order.
    pub fn new(spec: &Correlations, names: &[String]) -> Result<Option<Correlator>, String> {
        if spec.pairs.is_empty() {
            return Ok(None);
        }
        if spec.method == CorrelationMethod::ClaytonCopula {
            return Err("clayton_copula is not implemented yet; use iman_conover, gaussian_copula or t_copula".into());
        }
        let pos = |n: &str| names.iter().position(|m| m == n);
        let mut members: Vec<usize> = Vec::new();
        for (a, b, _) in &spec.pairs {
            for n in [a, b] {
                let p = pos(n)
                    .ok_or_else(|| format!("correlated name '{n}' is not a sampled assumption"))?;
                if !members.contains(&p) {
                    members.push(p);
                }
            }
        }
        members.sort_unstable();
        let k = members.len();
        let mut m = crate::linalg::identity(k);
        for (a, b, r) in &spec.pairs {
            let i = members
                .iter()
                .position(|&p| Some(p) == pos(a))
                .expect("member");
            let j = members
                .iter()
                .position(|&p| Some(p) == pos(b))
                .expect("member");
            m[i][j] = *r;
            m[j][i] = *r;
        }
        let (target, repaired) = repair_correlation(&m);
        let pearson: Mat = if spec.method == CorrelationMethod::ImanConover {
            target.clone()
        } else {
            target
                .iter()
                .enumerate()
                .map(|(i, row)| {
                    row.iter()
                        .enumerate()
                        .map(|(j, &r)| {
                            if i == j {
                                1.0
                            } else {
                                2.0 * (std::f64::consts::PI * r / 6.0).sin()
                            }
                        })
                        .collect()
                })
                .collect()
        };
        let chol = cholesky(&pearson)
            .or_else(|| cholesky(&repair_correlation(&pearson).0))
            .ok_or("correlation matrix is not positive definite")?;
        let t_dof = spec.dof.unwrap_or(5.0);
        let (t_dist, chi2) = if spec.method == CorrelationMethod::TCopula {
            let t = Dist::from_model(
                &Distribution::StudentT {
                    midpoint: 0.0.into(),
                    scale: 1.0.into(),
                    dof: t_dof.into(),
                },
                None,
            )
            .map_err(|e| e.to_string())?;
            let c = Dist::from_model(
                &Distribution::Gamma {
                    shape: (t_dof / 2.0).into(),
                    scale: 2.0.into(),
                    location: 0.0.into(),
                },
                None,
            )
            .map_err(|e| e.to_string())?;
            (Some(t), Some(c))
        } else {
            (None, None)
        };
        let streams = members
            .iter()
            .map(|&p| stream_id(&format!("correlate/{}", names[p])))
            .collect();
        Ok(Some(Correlator {
            method: spec.method,
            members,
            streams,
            target,
            repaired,
            chol,
            t_dof,
            t_dist,
            chi2,
        }))
    }

    /// Correlate in place. `u[p]` are the uniforms of assumption `p` for trials `start..start+len`.
    pub fn apply(&self, seed: u64, start: u64, u: &mut [Vec<f64>]) {
        match self.method {
            CorrelationMethod::ImanConover => self.iman_conover(seed, start, u),
            CorrelationMethod::GaussianCopula | CorrelationMethod::TCopula => {
                self.copula(seed, start, u)
            }
            CorrelationMethod::ClaytonCopula => {}
        }
    }

    fn copula(&self, seed: u64, start: u64, u: &mut [Vec<f64>]) {
        let k = self.members.len();
        let len = u[self.members[0]].len();
        let chi_stream = Stream::new(seed, stream_id("correlate/t_copula/chi2"));
        let mut z = vec![0.0; k];
        for t in 0..len {
            for (i, &p) in self.members.iter().enumerate() {
                z[i] = norm_ppf(u[p][t]);
            }
            let scale = match (&self.chi2, &self.t_dist) {
                (Some(c), Some(_)) => {
                    (c.ppf(chi_stream.uniform(start + t as u64, 0)) / self.t_dof).sqrt()
                }
                _ => 1.0,
            };
            for (i, &p) in self.members.iter().enumerate() {
                let x: f64 = (0..=i).map(|j| self.chol[i][j] * z[j]).sum();
                let v = match &self.t_dist {
                    Some(td) => td.cdf(x / scale),
                    None => norm_cdf(x),
                };
                u[p][t] = v.clamp(1e-16, 1.0 - 1e-16);
            }
        }
    }

    fn iman_conover(&self, seed: u64, start: u64, u: &mut [Vec<f64>]) {
        let k = self.members.len();
        let m = u[self.members[0]].len();
        if m < MIN_IC_BLOCK.max(k + 2) {
            return;
        }
        // van der Waerden scores, independently permuted per member.
        let scores: Vec<f64> = (0..m)
            .map(|i| norm_ppf((i + 1) as f64 / (m + 1) as f64))
            .collect();
        let s: Vec<Vec<f64>> = self
            .streams
            .iter()
            .map(|&sid| {
                let st = Stream::new(seed, sid);
                let mut keys: Vec<(u64, usize)> =
                    (0..m).map(|i| (st.u64(start + i as u64, 0), i)).collect();
                keys.sort_unstable();
                keys.iter().map(|&(_, i)| scores[i]).collect()
            })
            .collect();
        // Sample correlation of the scores (E) and its Cholesky factor.
        let mut e = vec![vec![0.0; k]; k];
        let var: f64 = scores.iter().map(|x| x * x).sum::<f64>();
        for i in 0..k {
            for j in 0..k {
                e[i][j] = (0..m).map(|t| s[i][t] * s[j][t]).sum::<f64>() / var;
            }
        }
        let Some(f) = cholesky(&e) else { return };
        // T = P · F⁻¹ · s for each trial (column-vector form).
        let mut tcols = vec![vec![0.0; m]; k];
        let mut y = vec![0.0; k];
        for t in 0..m {
            for i in 0..k {
                let acc: f64 = (0..i).map(|j| f[i][j] * y[j]).sum();
                y[i] = (s[i][t] - acc) / f[i][i];
            }
            for i in 0..k {
                tcols[i][t] = (0..=i).map(|j| self.chol[i][j] * y[j]).sum();
            }
        }
        // Rearrange each member's uniforms to follow the ranks of its T column.
        for (i, &p) in self.members.iter().enumerate() {
            let mut sorted = u[p].clone();
            sorted.sort_unstable_by(f64::total_cmp);
            let mut order: Vec<usize> = (0..m).collect();
            order.sort_unstable_by(|&a, &b| tcols[i][a].total_cmp(&tcols[i][b]));
            for (rank, &t) in order.iter().enumerate() {
                u[p][t] = sorted[rank];
            }
        }
    }
}
