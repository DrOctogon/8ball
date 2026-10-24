//! Search algorithms over the unit cube. Each asks the driver to evaluate batches of points and
//! receives, per point, the objectives to minimize and the total constraint violation.

// Index loops mirror the vector/matrix algebra.
#![allow(clippy::needless_range_loop)]

use eightball_sim::linalg::{Mat, jacobi_eigen};

/// What an algorithm learns about a point.
#[derive(Debug, Clone)]
pub struct Fit {
    pub obj: Vec<f64>,
    pub viol: f64,
}

impl Fit {
    pub fn feasible(&self) -> bool {
        self.viol == 0.0
    }
}

/// Deb's feasibility rules for one objective: feasible beats infeasible, smaller violation beats
/// larger, then the smaller objective.
pub fn better(a: &Fit, b: &Fit) -> bool {
    match (a.feasible(), b.feasible()) {
        (true, true) => a.obj[0] < b.obj[0],
        (true, false) => true,
        (false, true) => false,
        (false, false) => a.viol < b.viol,
    }
}

/// Constrained Pareto dominance.
pub fn dominates(a: &Fit, b: &Fit) -> bool {
    match (a.feasible(), b.feasible()) {
        (true, false) => true,
        (false, true) => false,
        (false, false) => a.viol < b.viol,
        (true, true) => {
            a.obj.iter().zip(&b.obj).all(|(x, y)| x <= y)
                && a.obj.iter().zip(&b.obj).any(|(x, y)| x < y)
        }
    }
}

/// The driver an algorithm uses: evaluate a batch (or `None` once the budget is spent).
pub trait Oracle {
    fn eval(&mut self, points: &[Vec<f64>]) -> Option<Vec<Fit>>;
}

/// Deterministic random numbers for the algorithms.
pub struct Rng {
    stream: eightball_stats::rng::Stream,
    i: u64,
}

impl Rng {
    pub fn new(seed: u64, name: &str) -> Rng {
        Rng {
            stream: eightball_stats::rng::Stream::new(seed, eightball_stats::rng::stream_id(name)),
            i: 0,
        }
    }

    pub fn uniform(&mut self) -> f64 {
        self.i += 1;
        self.stream.uniform(self.i, 0)
    }

    pub fn normal(&mut self) -> f64 {
        let (a, b) = (self.uniform().max(1e-300), self.uniform());
        (-2.0 * a.ln()).sqrt() * (2.0 * std::f64::consts::PI * b).cos()
    }
}

fn clip(x: &[f64]) -> Vec<f64> {
    x.iter().map(|v| v.clamp(0.0, 1.0)).collect()
}

/// Latin hypercube sample of `n` points in `d` dimensions.
pub fn lhs(n: usize, d: usize, rng: &mut Rng) -> Vec<Vec<f64>> {
    let mut pts = vec![vec![0.0; d]; n];
    for j in 0..d {
        let mut perm: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let k = (rng.uniform() * (i + 1) as f64) as usize;
            perm.swap(i, k.min(i));
        }
        for i in 0..n {
            pts[i][j] = (perm[i] as f64 + rng.uniform()) / n as f64;
        }
    }
    pts
}

// ---------------------------------------------------------------------------------------------
// CMA-ES with restarts (Hansen's tutorial parameters; IPOP: population doubles on restart).

pub fn cma_es(oracle: &mut dyn Oracle, x0: &[f64], rng: &mut Rng) {
    let n = x0.len();
    let mut lambda = 4 + (3.0 * (n as f64).ln()).floor() as usize;
    let mut start = x0.to_vec();
    for _ in 0..8 {
        if !cma_run(oracle, &start, lambda, rng) {
            return;
        }
        lambda *= 2;
        start = (0..n).map(|_| rng.uniform()).collect();
    }
}

/// One CMA-ES run; returns false when the budget is exhausted.
fn cma_run(oracle: &mut dyn Oracle, x0: &[f64], lambda: usize, rng: &mut Rng) -> bool {
    let n = x0.len();
    let nf = n as f64;
    let mu = lambda / 2;
    let raw: Vec<f64> = (0..mu)
        .map(|i| ((lambda as f64 + 1.0) / 2.0).ln() - ((i + 1) as f64).ln())
        .collect();
    let sw: f64 = raw.iter().sum();
    let w: Vec<f64> = raw.iter().map(|x| x / sw).collect();
    let mueff = 1.0 / w.iter().map(|x| x * x).sum::<f64>();
    let cc = (4.0 + mueff / nf) / (nf + 4.0 + 2.0 * mueff / nf);
    let cs = (mueff + 2.0) / (nf + mueff + 5.0);
    let c1 = 2.0 / ((nf + 1.3).powi(2) + mueff);
    let cmu = (1.0 - c1).min(2.0 * (mueff - 2.0 + 1.0 / mueff) / ((nf + 2.0).powi(2) + mueff));
    let damps = 1.0 + 2.0 * (0.0f64).max(((mueff - 1.0) / (nf + 1.0)).sqrt() - 1.0) + cs;
    let chi_n = nf.sqrt() * (1.0 - 1.0 / (4.0 * nf) + 1.0 / (21.0 * nf * nf));

    let mut mean = x0.to_vec();
    let mut sigma = 0.3;
    let mut c: Mat = (0..n)
        .map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect())
        .collect();
    let (mut b, mut d): (Mat, Vec<f64>) = (c.clone(), vec![1.0; n]);
    let (mut pc, mut ps) = (vec![0.0; n], vec![0.0; n]);
    let mut best: Option<Fit> = None;
    let mut stale = 0usize;
    let patience = 10 + (30.0 * nf / lambda as f64).ceil() as usize;
    for generation in 0.. {
        // Sample.
        let zs: Vec<Vec<f64>> = (0..lambda)
            .map(|_| (0..n).map(|_| rng.normal()).collect())
            .collect();
        let ys: Vec<Vec<f64>> = zs
            .iter()
            .map(|z| {
                (0..n)
                    .map(|i| (0..n).map(|j| b[i][j] * d[j] * z[j]).sum())
                    .collect()
            })
            .collect();
        let xs: Vec<Vec<f64>> = ys
            .iter()
            .map(|y| {
                clip(
                    &mean
                        .iter()
                        .zip(y)
                        .map(|(m, yi)| m + sigma * yi)
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        let Some(fits) = oracle.eval(&xs) else {
            return false;
        };
        let mut order: Vec<usize> = (0..lambda).collect();
        order.sort_by(|&a, &b| {
            if better(&fits[a], &fits[b]) {
                std::cmp::Ordering::Less
            } else if better(&fits[b], &fits[a]) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        });
        let gen_best = &fits[order[0]];
        if best.as_ref().is_none_or(|bf| better(gen_best, bf)) {
            let improved = best.as_ref().is_none_or(|bf| {
                !(bf.feasible() && gen_best.feasible())
                    || (bf.obj[0] - gen_best.obj[0]).abs() > 1e-9 * (1.0 + bf.obj[0].abs())
            });
            best = Some(gen_best.clone());
            stale = if improved { 0 } else { stale + 1 };
        } else {
            stale += 1;
        }
        // Recombine using the steps actually taken (after clipping).
        let old = mean.clone();
        let steps: Vec<Vec<f64>> = order[..mu]
            .iter()
            .map(|&k| {
                xs[k]
                    .iter()
                    .zip(&old)
                    .map(|(x, m)| (x - m) / sigma)
                    .collect()
            })
            .collect();
        let yw: Vec<f64> = (0..n)
            .map(|i| (0..mu).map(|k| w[k] * steps[k][i]).sum())
            .collect();
        mean = clip(
            &old.iter()
                .zip(&yw)
                .map(|(m, y)| m + sigma * y)
                .collect::<Vec<_>>(),
        );
        // C^{-1/2} yw = B D^{-1} Bᵀ yw
        let bty: Vec<f64> = (0..n)
            .map(|j| (0..n).map(|i| b[i][j] * yw[i]).sum::<f64>() / d[j])
            .collect();
        let cinv_y: Vec<f64> = (0..n)
            .map(|i| (0..n).map(|j| b[i][j] * bty[j]).sum())
            .collect();
        for i in 0..n {
            ps[i] = (1.0 - cs) * ps[i] + (cs * (2.0 - cs) * mueff).sqrt() * cinv_y[i];
        }
        let psn = ps.iter().map(|v| v * v).sum::<f64>().sqrt();
        let hsig = psn / (1.0 - (1.0 - cs).powi((2 * (generation + 1)).min(1000))).sqrt() / chi_n
            < 1.4 + 2.0 / (nf + 1.0);
        for i in 0..n {
            pc[i] = (1.0 - cc) * pc[i]
                + if hsig {
                    (cc * (2.0 - cc) * mueff).sqrt() * yw[i]
                } else {
                    0.0
                };
        }
        for i in 0..n {
            for j in 0..n {
                let rank_mu: f64 = (0..mu).map(|k| w[k] * steps[k][i] * steps[k][j]).sum();
                c[i][j] = (1.0 - c1 - cmu) * c[i][j]
                    + c1 * (pc[i] * pc[j] + if hsig { 0.0 } else { cc * (2.0 - cc) * c[i][j] })
                    + cmu * rank_mu;
            }
        }
        sigma *= ((cs / damps) * (psn / chi_n - 1.0)).exp();
        sigma = sigma.min(1.0);
        let (ev, vecs) = jacobi_eigen(&c);
        d = ev.iter().map(|v| v.max(1e-20).sqrt()).collect();
        b = vecs;
        let spread = sigma * d.iter().copied().fold(0.0f64, f64::max);
        if spread < 1e-7 || stale > patience {
            return true;
        }
    }
    true
}

// ---------------------------------------------------------------------------------------------
// NSGA-II (Deb et al. 2002) with constrained domination, SBX crossover, polynomial mutation.

fn non_dominated_sort(fits: &[Fit]) -> Vec<Vec<usize>> {
    let n = fits.len();
    let mut dominated_by = vec![0usize; n];
    let mut dominates_list: Vec<Vec<usize>> = vec![vec![]; n];
    for i in 0..n {
        for j in 0..n {
            if i != j && dominates(&fits[i], &fits[j]) {
                dominates_list[i].push(j);
            } else if i != j && dominates(&fits[j], &fits[i]) {
                dominated_by[i] += 1;
            }
        }
    }
    let mut fronts = vec![];
    let mut current: Vec<usize> = (0..n).filter(|&i| dominated_by[i] == 0).collect();
    while !current.is_empty() {
        let mut next = vec![];
        for &i in &current {
            for &j in &dominates_list[i] {
                dominated_by[j] -= 1;
                if dominated_by[j] == 0 {
                    next.push(j);
                }
            }
        }
        fronts.push(current);
        current = next;
    }
    fronts
}

fn crowding(front: &[usize], fits: &[Fit]) -> Vec<f64> {
    let m = fits[front[0]].obj.len();
    let mut dist = vec![0.0; front.len()];
    for k in 0..m {
        let mut idx: Vec<usize> = (0..front.len()).collect();
        idx.sort_by(|&a, &b| fits[front[a]].obj[k].total_cmp(&fits[front[b]].obj[k]));
        let lo = fits[front[idx[0]]].obj[k];
        let hi = fits[front[*idx.last().unwrap()]].obj[k];
        dist[idx[0]] = f64::INFINITY;
        dist[*idx.last().unwrap()] = f64::INFINITY;
        if hi > lo && hi.is_finite() && lo.is_finite() {
            for w in 1..idx.len().saturating_sub(1) {
                dist[idx[w]] +=
                    (fits[front[idx[w + 1]]].obj[k] - fits[front[idx[w - 1]]].obj[k]) / (hi - lo);
            }
        }
    }
    dist
}

/// Select `n` survivors: (rank, -crowding) for each index.
fn survivors(fits: &[Fit], n: usize) -> (Vec<usize>, Vec<(usize, f64)>) {
    let fronts = non_dominated_sort(fits);
    let mut chosen = vec![];
    let mut key = vec![(0usize, 0.0f64); fits.len()];
    for (r, front) in fronts.iter().enumerate() {
        let cd = crowding(front, fits);
        for (k, &i) in front.iter().enumerate() {
            key[i] = (r, cd[k]);
        }
        if chosen.len() + front.len() <= n {
            chosen.extend(front);
        } else {
            let mut f: Vec<usize> = front.clone();
            f.sort_by(|&a, &b| key[b].1.total_cmp(&key[a].1));
            chosen.extend(f.into_iter().take(n - chosen.len()));
            break;
        }
    }
    (chosen, key)
}

pub fn nsga2(oracle: &mut dyn Oracle, x0: &[f64], rng: &mut Rng) {
    let d = x0.len();
    let n = (4 * d).clamp(20, 100).div_ceil(2) * 2;
    let mut pop = lhs(n, d, rng);
    pop[0] = x0.to_vec();
    let Some(mut fits) = oracle.eval(&pop) else {
        return;
    };
    let (eta_c, eta_m) = (15.0, 20.0);
    let pm = 1.0 / d.max(1) as f64;
    loop {
        let (_, key) = survivors(&fits, fits.len());
        let tournament = |rng: &mut Rng| {
            let a = (rng.uniform() * n as f64) as usize % n;
            let b = (rng.uniform() * n as f64) as usize % n;
            if key[a].0 < key[b].0 || (key[a].0 == key[b].0 && key[a].1 > key[b].1) {
                a
            } else {
                b
            }
        };
        let mut kids: Vec<Vec<f64>> = Vec::with_capacity(n);
        while kids.len() < n {
            let (p1, p2) = (pop[tournament(rng)].clone(), pop[tournament(rng)].clone());
            let (mut c1, mut c2) = (p1.clone(), p2.clone());
            if rng.uniform() < 0.9 {
                for j in 0..d {
                    if rng.uniform() < 0.5 {
                        let u = rng.uniform();
                        let beta = if u <= 0.5 {
                            (2.0 * u).powf(1.0 / (eta_c + 1.0))
                        } else {
                            (1.0 / (2.0 * (1.0 - u))).powf(1.0 / (eta_c + 1.0))
                        };
                        c1[j] = 0.5 * ((1.0 + beta) * p1[j] + (1.0 - beta) * p2[j]);
                        c2[j] = 0.5 * ((1.0 - beta) * p1[j] + (1.0 + beta) * p2[j]);
                    }
                }
            }
            for c in [&mut c1, &mut c2] {
                for v in c.iter_mut() {
                    if rng.uniform() < pm {
                        let u = rng.uniform();
                        let delta = if u < 0.5 {
                            (2.0 * u).powf(1.0 / (eta_m + 1.0)) - 1.0
                        } else {
                            1.0 - (2.0 * (1.0 - u)).powf(1.0 / (eta_m + 1.0))
                        };
                        *v += delta;
                    }
                }
                kids.push(clip(c));
            }
        }
        kids.truncate(n);
        let Some(kfits) = oracle.eval(&kids) else {
            return;
        };
        let mut all_pop = pop;
        all_pop.extend(kids);
        let mut all_fits = fits;
        all_fits.extend(kfits);
        let (chosen, _) = survivors(&all_fits, n);
        pop = chosen.iter().map(|&i| all_pop[i].clone()).collect();
        fits = chosen.iter().map(|&i| all_fits[i].clone()).collect();
    }
}

/// Indices of the constrained-non-dominated points (first front, feasible only).
pub fn pareto(fits: &[Fit]) -> Vec<usize> {
    let feasible: Vec<usize> = (0..fits.len())
        .filter(|&i| fits[i].feasible() && fits[i].obj.iter().all(|v| v.is_finite()))
        .collect();
    feasible
        .iter()
        .copied()
        .filter(|&i| {
            !feasible
                .iter()
                .any(|&j| j != i && dominates(&fits[j], &fits[i]))
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Bayesian optimization: Matérn-5/2 Gaussian process on a penalized objective, expected
// improvement maximized by random and local search.

fn matern52(a: &[f64], b: &[f64], ell: f64) -> f64 {
    let r = a
        .iter()
        .zip(b)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f64>()
        .sqrt()
        / ell;
    let s = 5f64.sqrt() * r;
    (1.0 + s + s * s / 3.0) * (-s).exp()
}

struct Gp {
    x: Vec<Vec<f64>>,
    alpha: Vec<f64>,
    l: Mat,
    ell: f64,
    mean: f64,
    scale: f64,
}

fn chol(a: &Mat) -> Option<Mat> {
    eightball_sim::linalg::cholesky(a)
}

fn solve_lower(l: &Mat, b: &[f64]) -> Vec<f64> {
    let n = b.len();
    let mut y = vec![0.0; n];
    for i in 0..n {
        y[i] = (b[i] - (0..i).map(|j| l[i][j] * y[j]).sum::<f64>()) / l[i][i];
    }
    y
}

fn solve_upper_t(l: &Mat, y: &[f64]) -> Vec<f64> {
    let n = y.len();
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        x[i] = (y[i] - (i + 1..n).map(|j| l[j][i] * x[j]).sum::<f64>()) / l[i][i];
    }
    x
}

impl Gp {
    /// Fit with the length scale that maximizes the marginal likelihood over a small grid.
    fn fit(x: &[Vec<f64>], y: &[f64]) -> Option<Gp> {
        let n = y.len();
        let mean = y.iter().sum::<f64>() / n as f64;
        let scale = (y.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64)
            .sqrt()
            .max(1e-12);
        let z: Vec<f64> = y.iter().map(|v| (v - mean) / scale).collect();
        let dim = x[0].len().max(1) as f64;
        let mut best: Option<(f64, Gp)> = None;
        for ell in [0.05, 0.1, 0.2, 0.35, 0.6, 1.0].map(|e| e * dim.sqrt()) {
            let k: Mat = (0..n)
                .map(|i| {
                    (0..n)
                        .map(|j| matern52(&x[i], &x[j], ell) + if i == j { 1e-6 } else { 0.0 })
                        .collect()
                })
                .collect();
            let Some(l) = chol(&k) else { continue };
            let alpha = solve_upper_t(&l, &solve_lower(&l, &z));
            let ll = -0.5 * z.iter().zip(&alpha).map(|(a, b)| a * b).sum::<f64>()
                - (0..n).map(|i| l[i][i].ln()).sum::<f64>();
            if best.as_ref().is_none_or(|(b, _)| ll > *b) {
                best = Some((
                    ll,
                    Gp {
                        x: x.to_vec(),
                        alpha,
                        l,
                        ell,
                        mean,
                        scale,
                    },
                ));
            }
        }
        best.map(|b| b.1)
    }

    fn predict(&self, p: &[f64]) -> (f64, f64) {
        let k: Vec<f64> = self.x.iter().map(|xi| matern52(xi, p, self.ell)).collect();
        let mu = k.iter().zip(&self.alpha).map(|(a, b)| a * b).sum::<f64>();
        let v = solve_lower(&self.l, &k);
        let var = (1.0 - v.iter().map(|x| x * x).sum::<f64>()).max(1e-12);
        (self.mean + self.scale * mu, self.scale * var.sqrt())
    }
}

fn expected_improvement(mu: f64, sd: f64, best: f64) -> f64 {
    use statrs::distribution::{Continuous, ContinuousCDF, Normal};
    let n = Normal::standard();
    let z = (best - mu) / sd;
    (best - mu) * n.cdf(z) + sd * n.pdf(z)
}

pub fn bayes(oracle: &mut dyn Oracle, x0: &[f64], rng: &mut Rng) {
    let d = x0.len();
    let mut xs = lhs(2 * d + 2, d, rng);
    xs.insert(0, x0.to_vec());
    let Some(mut fs) = oracle.eval(&xs) else {
        return;
    };
    loop {
        // Penalized objective: infeasible points sit above every feasible one.
        let finite: Vec<f64> = fs
            .iter()
            .map(|f| f.obj[0])
            .filter(|v| v.is_finite())
            .collect();
        let (lo, hi) = finite
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                (a.min(*v), b.max(*v))
            });
        let span = if hi > lo { hi - lo } else { 1.0 };
        let worst = if hi.is_finite() { hi } else { 0.0 };
        let y: Vec<f64> = fs
            .iter()
            .map(|f| {
                let o = if f.obj[0].is_finite() {
                    f.obj[0]
                } else {
                    worst + span
                };
                if f.feasible() {
                    o
                } else {
                    o.max(worst) + span * (1.0 + f.viol.min(1e6))
                }
            })
            .collect();
        let best_i = (0..y.len())
            .min_by(|&a, &b| y[a].total_cmp(&y[b]))
            .unwrap_or(0);
        let Some(gp) = Gp::fit(&xs, &y) else { return };
        let mut cands: Vec<Vec<f64>> = (0..1500)
            .map(|_| (0..d).map(|_| rng.uniform()).collect())
            .collect();
        for _ in 0..300 {
            let base = &xs[best_i];
            cands.push(clip(
                &base
                    .iter()
                    .map(|v| v + 0.05 * rng.normal())
                    .collect::<Vec<_>>(),
            ));
        }
        let next = cands
            .into_iter()
            .map(|c| {
                let (mu, sd) = gp.predict(&c);
                (expected_improvement(mu, sd, y[best_i]), c)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1);
        let Some(next) = next else { return };
        let Some(f) = oracle.eval(std::slice::from_ref(&next)) else {
            return;
        };
        xs.push(next);
        fs.extend(f);
    }
}
