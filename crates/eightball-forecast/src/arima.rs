//! Seasonal ARIMA: exact Gaussian likelihood by Kalman filter, automatic order selection
//! (stepwise search in the style of Hyndman & Khandakar's auto.arima), forecasts with exact
//! forecast-error variances, and simulated paths.
//!
//! Model: `φ(B) Φ(Bᵐ) (wₜ − μ) = θ(B) Θ(Bᵐ) εₜ` with `wₜ = (1−B)ᵈ (1−Bᵐ)ᴰ yₜ`, `εₜ ~ N(0, σ²)`.
//! The ARMA part is estimated on the differenced series with a stationary initial state,
//! the same likelihood as statsmodels' SARIMAX with `simple_differencing=True`.

// Index loops mirror the matrix algebra in the comments.
#![allow(clippy::needless_range_loop)]

use serde::{Deserialize, Serialize};

/// ARIMA(p,d,q)(P,D,Q)m orders. `m <= 1` (or P = D = Q = 0) means non-seasonal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Order {
    pub p: usize,
    pub d: usize,
    pub q: usize,
    #[serde(default)]
    pub sp: usize,
    #[serde(default)]
    pub sd: usize,
    #[serde(default)]
    pub sq: usize,
    #[serde(default)]
    pub m: usize,
    /// Include a mean (d + D = 0) or drift (d + D = 1) term.
    #[serde(default)]
    pub constant: bool,
}

/// How automatic order selection confirms its CSS search with exact maximum likelihood.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Search {
    /// Refit the two CSS-best candidates exactly and keep the lower AICc.
    #[default]
    Exact,
    /// Refit only the CSS-best candidate (the second if that fit fails), in the spirit of R
    /// `auto.arima(approximation = TRUE)`: about half the exact-likelihood work, but the
    /// chosen order can differ from `Exact`.
    Fast,
}

impl Order {
    fn seasonal(&self) -> bool {
        self.m > 1 && (self.sp + self.sd + self.sq) > 0
    }

    /// Estimated coefficients (excluding σ²).
    pub fn n_coef(&self) -> usize {
        self.p + self.q + self.sp + self.sq + usize::from(self.constant)
    }

    pub fn label(&self) -> String {
        let mut s = format!("ARIMA({},{},{})", self.p, self.d, self.q);
        if self.seasonal() {
            s += &format!("({},{},{}){}", self.sp, self.sd, self.sq, self.m);
        }
        if self.constant {
            s += if self.d + self.sd == 0 {
                " with mean"
            } else {
                " with drift"
            };
        }
        s
    }
}

/// A fitted ARIMA model.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Arima {
    pub order: Order,
    pub ar: Vec<f64>,
    pub ma: Vec<f64>,
    pub sar: Vec<f64>,
    pub sma: Vec<f64>,
    /// Mean of the differenced series (0 without a constant).
    pub mean: f64,
    pub sigma2: f64,
    pub loglik: f64,
    pub aicc: f64,
}

// ---------------------------------------------------------------------------------------------
// Polynomials

/// Product of two polynomials given by their coefficient vectors (index = power of B).
fn poly_mul(a: &[f64], b: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

/// Polynomial `1 + sign·Σ cᵢ B^(i·step)`.
fn lag_poly(c: &[f64], step: usize, sign: f64) -> Vec<f64> {
    let mut p = vec![0.0; c.len() * step + 1];
    p[0] = 1.0;
    for (i, v) in c.iter().enumerate() {
        p[(i + 1) * step] = sign * v;
    }
    p
}

/// Full AR coefficients φ* with `1 − Σ φ*ⱼ Bʲ = φ(B) Φ(Bᵐ)`.
fn full_ar(ar: &[f64], sar: &[f64], m: usize) -> Vec<f64> {
    let p = poly_mul(&lag_poly(ar, 1, -1.0), &lag_poly(sar, m.max(1), -1.0));
    p[1..].iter().map(|v| -v).collect()
}

/// Full MA coefficients θ* with `1 + Σ θ*ⱼ Bʲ = θ(B) Θ(Bᵐ)`.
fn full_ma(ma: &[f64], sma: &[f64], m: usize) -> Vec<f64> {
    poly_mul(&lag_poly(ma, 1, 1.0), &lag_poly(sma, m.max(1), 1.0))[1..].to_vec()
}

/// Differencing polynomial δ(B) = (1−B)ᵈ (1−Bᵐ)ᴰ, δ₀ = 1.
pub fn diff_poly(d: usize, sd: usize, m: usize) -> Vec<f64> {
    let mut p = vec![1.0];
    for _ in 0..d {
        p = poly_mul(&p, &[1.0, -1.0]);
    }
    for _ in 0..sd {
        p = poly_mul(&p, &lag_poly(&[1.0], m.max(1), -1.0));
    }
    p
}

/// Apply δ(B) to y (the result is shorter by deg δ).
pub fn difference(y: &[f64], delta: &[f64]) -> Vec<f64> {
    let k = delta.len() - 1;
    (k..y.len())
        .map(|t| delta.iter().enumerate().map(|(j, c)| c * y[t - j]).sum())
        .collect()
}

// ---------------------------------------------------------------------------------------------
// State space and Kalman filter (Harvey representation)

struct Ssm {
    r: usize,
    /// First column of T (AR coefficients padded to r).
    phi: Vec<f64>,
    /// R = [1, θ*₁, …, θ*_{r−1}].
    rv: Vec<f64>,
}

impl Ssm {
    fn new(ar: &[f64], ma: &[f64]) -> Ssm {
        let r = ar.len().max(ma.len() + 1);
        let mut phi = ar.to_vec();
        phi.resize(r, 0.0);
        let mut rv = vec![1.0];
        rv.extend_from_slice(ma);
        rv.resize(r, 0.0);
        Ssm { r, phi, rv }
    }

    /// T·x for a state vector.
    fn tx(&self, x: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; self.r];
        self.tx_into(x, &mut out);
        out
    }

    fn tx_into(&self, x: &[f64], out: &mut [f64]) {
        for (i, o) in out.iter_mut().enumerate() {
            *o = self.phi[i] * x[0] + if i + 1 < self.r { x[i + 1] } else { 0.0 };
        }
    }

    /// One Kalman covariance step in a single pass: with X = P − c cᵀ/f (the updated
    /// covariance) and companion T, (T X Tᵀ + R Rᵀ)ᵢⱼ = φᵢφⱼX₀₀ + φᵢX₀,ⱼ₊₁ + φⱼXᵢ₊₁,₀ +
    /// Xᵢ₊₁,ⱼ₊₁ + RᵢRⱼ. Filled symmetrically from the upper triangle.
    fn update_predict_cov(&self, p: &[f64], c: &[f64], f: f64, out: &mut [f64]) {
        let r = self.r;
        let x = |a: usize, b: usize| p[a * r + b] - c[a] * c[b] / f;
        let x00 = x(0, 0);
        for i in 0..r {
            let (pi, xi0) = (self.phi[i], if i + 1 < r { x(i + 1, 0) } else { 0.0 });
            for j in i..r {
                let pj = self.phi[j];
                let mut v = pi * pj * x00 + pj * xi0 + self.rv[i] * self.rv[j];
                if j + 1 < r {
                    v += pi * x(0, j + 1);
                    if i + 1 < r {
                        v += x(i + 1, j + 1);
                    }
                }
                out[i * r + j] = v;
                out[j * r + i] = v;
            }
        }
    }

    /// Stationary state covariance (unit σ²), P = T P Tᵀ + R Rᵀ, built from the ARMA
    /// autocovariances (Brockwell & Davis §3.3) instead of iterating the Lyapunov equation.
    fn initial_cov(&self) -> Vec<f64> {
        let r = self.r;
        let phi = &self.phi; // φ₁..φ_r (index 0 ↔ lag 1)
        let th = &self.rv; // θ₀ = 1, θ₁..θ_{r−1}
        let pp = phi.iter().rposition(|&v| v != 0.0).map_or(0, |i| i + 1);
        // ψ weights up to lag r.
        let mut psi = vec![0.0; r + 1];
        for j in 0..=r {
            let mut v = if j < r { th[j] } else { 0.0 };
            for k in 1..=j.min(pp) {
                v += phi[k - 1] * psi[j - k];
            }
            psi[j] = v;
        }
        // γ(k) for k = 0..r: solve the first pp+1 equations, recurse for the rest.
        let rhs = |k: usize| -> f64 { (k..r).map(|j| th[j] * psi[j - k]).sum() };
        let mut gamma = vec![0.0; r + 1];
        if pp == 0 {
            for (k, g) in gamma.iter_mut().enumerate() {
                *g = rhs(k);
            }
        } else {
            let nn = pp + 1;
            let mut a = vec![0.0; nn * nn];
            let mut bvec: Vec<f64> = (0..nn).map(rhs).collect();
            for k in 0..nn {
                a[k * nn + k] += 1.0;
                for i in 1..=pp {
                    let lag = (k as i64 - i as i64).unsigned_abs() as usize;
                    a[k * nn + lag] -= phi[i - 1];
                }
            }
            if !solve(&mut a, &mut bvec, nn) {
                return vec![f64::NAN; r * r];
            }
            gamma[..nn].copy_from_slice(&bvec);
            for k in nn..=r {
                gamma[k] = rhs(k) + (1..=pp).map(|i| phi[i - 1] * gamma[k - i]).sum::<f64>();
            }
        }
        // α_{t,i} = Σ_{j=0}^{r−i} φ_{i+j} w_{t−1−j} + θ_{i+j−1} ε_{t−j}   (i = 1..r), so with
        // aᵢ[j] = φ_{i+j}, bᵢ[j] = θ_{i+j−1}, Γ[j][k] = γ(j−k), W[j][k] = E[w_{t−1−j} ε_{t−k}] = ψ_{k−1−j}:
        // P_il = aᵢᵀ Γ a_l + aᵢᵀ W b_l + bᵢᵀ Wᵀ a_l + bᵢᵀ b_l.
        let av: Vec<Vec<f64>> = (1..=r)
            .map(|i| (0..=r - i).map(|j| phi[i + j - 1]).collect())
            .collect();
        let bv: Vec<Vec<f64>> = (1..=r)
            .map(|i| {
                (0..=r - i)
                    .map(|j| if i + j - 1 < r { th[i + j - 1] } else { 0.0 })
                    .collect()
            })
            .collect();
        let w = |j: usize, k: usize| if k > j { psi[k - 1 - j] } else { 0.0 };
        // Γ a_l, W b_l, Wᵀ a_l for every l (each a vector over j = 0..r−1).
        let mut ga = vec![vec![0.0; r]; r];
        let mut wb = vec![vec![0.0; r]; r];
        let mut wta = vec![vec![0.0; r]; r];
        for l in 0..r {
            for (k, (&al, &bl)) in av[l].iter().zip(&bv[l]).enumerate() {
                if al != 0.0 {
                    for j in 0..r {
                        ga[l][j] += gamma[(j as i64 - k as i64).unsigned_abs() as usize] * al;
                        wta[l][j] += w(k, j) * al;
                    }
                }
                if bl != 0.0 {
                    for j in 0..r {
                        wb[l][j] += w(j, k) * bl;
                    }
                }
            }
        }
        let mut p = vec![0.0; r * r];
        for i in 0..r {
            for l in i..r {
                let mut v = 0.0;
                for (j, (&ai, &bi)) in av[i].iter().zip(&bv[i]).enumerate() {
                    v += ai * (ga[l][j] + wb[l][j]) + bi * wta[l][j];
                    if j < bv[l].len() {
                        v += bi * bv[l][j];
                    }
                }
                p[i * r + l] = v;
                p[l * r + i] = v;
            }
        }
        p
    }
}

/// Solve A x = b in place (Gaussian elimination with partial pivoting); false if singular.
fn solve(a: &mut [f64], b: &mut [f64], n: usize) -> bool {
    for c in 0..n {
        let piv = (c..n)
            .max_by(|&i, &j| a[i * n + c].abs().total_cmp(&a[j * n + c].abs()))
            .unwrap_or(c);
        if !(a[piv * n + c].abs() > 1e-300) {
            return false;
        }
        if piv != c {
            for j in 0..n {
                a.swap(c * n + j, piv * n + j);
            }
            b.swap(c, piv);
        }
        for i in c + 1..n {
            let f = a[i * n + c] / a[c * n + c];
            if f != 0.0 {
                for j in c..n {
                    a[i * n + j] -= f * a[c * n + j];
                }
                b[i] -= f * b[c];
            }
        }
    }
    for c in (0..n).rev() {
        let mut v = b[c];
        for j in c + 1..n {
            v -= a[c * n + j] * b[j];
        }
        b[c] = v / a[c * n + c];
    }
    b.iter().all(|v| v.is_finite())
}

struct Filtered {
    /// Innovations vₜ and their (unit-σ²) variances Fₜ.
    v: Vec<f64>,
    f: Vec<f64>,
    /// One-step predictions of w (including the mean).
    pred: Vec<f64>,
    /// Predicted state and covariance for t = n + 1.
    a: Vec<f64>,
    p: Vec<f64>,
}

fn filter(ssm: &Ssm, w: &[f64], mean: f64) -> Filtered {
    let r = ssm.r;
    let mut a = vec![0.0; r];
    let mut p = ssm.initial_cov();
    let (mut vs, mut fs, mut pred) = (
        Vec::with_capacity(w.len()),
        Vec::with_capacity(w.len()),
        Vec::with_capacity(w.len()),
    );
    let mut steady = false;
    // Buffers reused across steps: the filter runs for every likelihood evaluation.
    let (mut a_next, mut col) = (vec![0.0; r], vec![0.0; r]);
    let mut next = vec![0.0; r * r];
    for &x in w {
        let f = p[0];
        let v = x - mean - a[0];
        vs.push(v);
        fs.push(f);
        pred.push(mean + a[0]);
        // Update: a += P[:,0] v / F; P -= P[:,0] P[0,:] / F.
        for (i, c) in col.iter_mut().enumerate() {
            *c = p[i * r];
        }
        for i in 0..r {
            a[i] += col[i] * v / f;
        }
        ssm.tx_into(&a, &mut a_next);
        std::mem::swap(&mut a, &mut a_next);
        if !steady {
            ssm.update_predict_cov(&p, &col, f, &mut next);
            steady = (next[0] - p[0]).abs() < 1e-13 * p[0].abs().max(1.0)
                && next
                    .iter()
                    .zip(&p)
                    .all(|(x, y)| (x - y).abs() < 1e-11 * (1.0 + y.abs()));
            std::mem::swap(&mut p, &mut next);
        }
    }
    Filtered {
        v: vs,
        f: fs,
        pred,
        a,
        p,
    }
}

/// Concentrated exact log-likelihood (σ² profiled out) and the implied σ².
fn concentrated(fl: &Filtered) -> (f64, f64) {
    let n = fl.v.len() as f64;
    if fl.f.iter().any(|&f| !(f > 0.0)) {
        return (f64::NEG_INFINITY, f64::NAN);
    }
    let ss: f64 = fl.v.iter().zip(&fl.f).map(|(v, f)| v * v / f).sum();
    let logf: f64 = fl.f.iter().map(|f| f.ln()).sum();
    let s2 = ss / n;
    (
        -0.5 * n * ((2.0 * std::f64::consts::PI).ln() + 1.0 + s2.ln()) - 0.5 * logf,
        s2,
    )
}

// ---------------------------------------------------------------------------------------------
// Parameter transforms

/// Map unconstrained reals to the coefficients of a stationary AR polynomial `1 − Σ φⱼ Bʲ`
/// via partial autocorrelations (Barndorff-Nielsen & Schou; Monahan 1984).
fn to_stationary(u: &[f64]) -> Vec<f64> {
    let mut phi: Vec<f64> = Vec::with_capacity(u.len());
    for &x in u {
        let r = x.tanh();
        let prev = phi.clone();
        let k = prev.len();
        for j in 0..k {
            phi[j] = prev[j] - r * prev[k - 1 - j];
        }
        phi.push(r);
    }
    phi
}

struct Layout {
    order: Order,
    /// Location and scale for the mean parameter.
    mu0: f64,
    mus: f64,
}

impl Layout {
    fn dim(&self) -> usize {
        self.order.n_coef()
    }

    /// (ar, ma, sar, sma, mean) from unconstrained coordinates.
    fn unpack(&self, x: &[f64]) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>, f64) {
        let o = &self.order;
        let mut i = 0;
        let mut take = |k: usize| {
            let s = &x[i..i + k];
            i += k;
            s.to_vec()
        };
        let ar = to_stationary(&take(o.p));
        let ma: Vec<f64> = to_stationary(&take(o.q)).iter().map(|v| -v).collect();
        let sar = to_stationary(&take(o.sp));
        let sma: Vec<f64> = to_stationary(&take(o.sq)).iter().map(|v| -v).collect();
        let mean = if o.constant {
            self.mu0 + self.mus * take(1)[0]
        } else {
            0.0
        };
        (ar, ma, sar, sma, mean)
    }
}

fn nelder_mead(
    f: impl Fn(&[f64]) -> f64,
    x0: &[f64],
    step: f64,
    max_iter: usize,
) -> (Vec<f64>, f64) {
    let d = x0.len();
    if d == 0 {
        return (vec![], f(&[]));
    }
    let mut s: Vec<(Vec<f64>, f64)> = (0..=d)
        .map(|i| {
            let mut x = x0.to_vec();
            if i > 0 {
                x[i - 1] += step;
            }
            let v = f(&x);
            (x, v)
        })
        .collect();
    for _ in 0..max_iter {
        s.sort_by(|a, b| a.1.total_cmp(&b.1));
        if (s[d].1 - s[0].1).abs() <= 1e-10 * (1.0 + s[0].1.abs()) {
            break;
        }
        let c: Vec<f64> = (0..d)
            .map(|j| s[..d].iter().map(|p| p.0[j]).sum::<f64>() / d as f64)
            .collect();
        let at = |t: f64, w: &[f64]| {
            c.iter()
                .zip(w)
                .map(|(ci, wi)| ci + t * (wi - ci))
                .collect::<Vec<f64>>()
        };
        let r = at(-1.0, &s[d].0);
        let fr = f(&r);
        if fr < s[0].1 {
            let e = at(-2.0, &s[d].0);
            let fe = f(&e);
            s[d] = if fe < fr { (e, fe) } else { (r, fr) };
        } else if fr < s[d - 1].1 {
            s[d] = (r, fr);
        } else {
            let k = at(0.5, &s[d].0);
            let fk = f(&k);
            if fk < s[d].1 {
                s[d] = (k, fk);
            } else {
                let b0 = s[0].0.clone();
                for p in s.iter_mut().skip(1) {
                    p.0 =
                        p.0.iter()
                            .zip(&b0)
                            .map(|(x, b)| b + 0.5 * (x - b))
                            .collect();
                    p.1 = f(&p.0);
                }
            }
        }
    }
    s.sort_by(|a, b| a.1.total_cmp(&b.1));
    s.swap_remove(0)
}

/// Quasi-Newton (BFGS) with central-difference gradients and a backtracking line search.
fn bfgs(f: &impl Fn(&[f64]) -> f64, x0: &[f64], max_iter: usize) -> (Vec<f64>, f64) {
    let d = x0.len();
    let mut x = x0.to_vec();
    let mut fx = f(&x);
    if d == 0 || !fx.is_finite() {
        return (x, fx);
    }
    let grad = |x: &[f64]| -> Vec<f64> {
        let mut g = vec![0.0; d];
        let mut xp = x.to_vec();
        for i in 0..d {
            let h = 1e-6 * (1.0 + x[i].abs());
            xp[i] = x[i] + h;
            let fp = f(&xp);
            xp[i] = x[i] - h;
            let fm = f(&xp);
            xp[i] = x[i];
            g[i] = if fp.is_finite() && fm.is_finite() {
                (fp - fm) / (2.0 * h)
            } else {
                0.0
            };
        }
        g
    };
    let identity = |d: usize| -> Vec<f64> {
        (0..d * d)
            .map(|k| if k / d == k % d { 1.0 } else { 0.0 })
            .collect()
    };
    let mut hinv = identity(d);
    let mut g = grad(&x);
    for _ in 0..max_iter {
        if g.iter().all(|v| v.abs() < 1e-7) {
            break;
        }
        let mut p: Vec<f64> = (0..d)
            .map(|i| -(0..d).map(|j| hinv[i * d + j] * g[j]).sum::<f64>())
            .collect();
        let mut slope: f64 = p.iter().zip(&g).map(|(a, b)| a * b).sum();
        if !(slope < 0.0) {
            hinv = identity(d);
            p = g.iter().map(|v| -v).collect();
            slope = -g.iter().map(|v| v * v).sum::<f64>();
        }
        // Keep steps moderate in the unconstrained coordinates.
        let pn = p.iter().map(|v| v * v).sum::<f64>().sqrt();
        let mut t = if pn > 2.0 { 2.0 / pn } else { 1.0 };
        let mut accepted = None;
        for _ in 0..40 {
            let xn: Vec<f64> = x.iter().zip(&p).map(|(a, b)| a + t * b).collect();
            let fnew = f(&xn);
            if fnew.is_finite() && fnew <= fx + 1e-4 * t * slope {
                accepted = Some((xn, fnew));
                break;
            }
            t *= 0.5;
        }
        let Some((xn, fnew)) = accepted else { break };
        let gn = grad(&xn);
        let sv: Vec<f64> = xn.iter().zip(&x).map(|(a, b)| a - b).collect();
        let yv: Vec<f64> = gn.iter().zip(&g).map(|(a, b)| a - b).collect();
        let sy: f64 = sv.iter().zip(&yv).map(|(a, b)| a * b).sum();
        let improvement = fx - fnew;
        x = xn;
        fx = fnew;
        g = gn;
        if sy > 1e-12 {
            let rho = 1.0 / sy;
            let hy: Vec<f64> = (0..d)
                .map(|i| (0..d).map(|j| hinv[i * d + j] * yv[j]).sum())
                .collect();
            let yhy: f64 = yv.iter().zip(&hy).map(|(a, b)| a * b).sum();
            for i in 0..d {
                for j in 0..d {
                    hinv[i * d + j] += -rho * (hy[i] * sv[j] + sv[i] * hy[j])
                        + (rho * rho * yhy + rho) * sv[i] * sv[j];
                }
            }
        }
        if improvement.abs() < 1e-11 * (1.0 + fx.abs()) {
            break;
        }
    }
    (x, fx)
}

/// Minimize a smooth objective: BFGS, then a short Nelder–Mead polish (which also recovers
/// when the gradient is unreliable near the stationarity boundary).
pub(crate) fn minimize(f: impl Fn(&[f64]) -> f64, x0: &[f64]) -> (Vec<f64>, f64) {
    let d = x0.len();
    let (x, v) = bfgs(&f, x0, 200);
    let (x2, v2) = nelder_mead(&f, &x, 0.05, 40 * d.max(1));
    if v2 < v { (x2, v2) } else { (x, v) }
}

// ---------------------------------------------------------------------------------------------
// Estimation

fn aicc(loglik: f64, k: usize, n: usize) -> f64 {
    let k = (k + 1) as f64; // + σ²
    let n = n as f64;
    if n - k - 1.0 <= 0.0 {
        return f64::INFINITY;
    }
    -2.0 * loglik + 2.0 * k + 2.0 * k * (k + 1.0) / (n - k - 1.0)
}

/// Conditional sum of squares of the ARMA residuals, summed from `start` (at least the AR
/// order; a common `start` makes models with different orders comparable).
fn css(w: &[f64], ar: &[f64], ma: &[f64], mean: f64, start: usize) -> (f64, usize) {
    let p = ar.len();
    let q = ma.len();
    let mut e = vec![0.0; w.len()];
    let mut ss = 0.0;
    for t in p..w.len() {
        let mut v = w[t] - mean;
        for (j, c) in ar.iter().enumerate() {
            v -= c * (w[t - j - 1] - mean);
        }
        for j in 0..q.min(t) {
            v -= ma[j] * e[t - j - 1];
        }
        e[t] = v;
        if t >= start {
            ss += v * v;
        }
    }
    (ss, w.len().saturating_sub(start.max(p)))
}

/// Log-likelihood of given coefficients on y (exact, σ² concentrated out).
pub fn loglik(model: &Arima, y: &[f64]) -> f64 {
    let o = &model.order;
    let w = difference(y, &diff_poly(o.d, o.sd, o.m));
    let ssm = Ssm::new(
        &full_ar(&model.ar, &model.sar, o.m),
        &full_ma(&model.ma, &model.sma, o.m),
    );
    concentrated(&filter(&ssm, &w, model.mean)).0
}

fn layout_for(order: Order, w: &[f64]) -> Layout {
    let n = w.len().max(1) as f64;
    let mu0 = w.iter().sum::<f64>() / n;
    let sd = (w.iter().map(|v| (v - mu0).powi(2)).sum::<f64>() / n).sqrt();
    Layout {
        order,
        mu0,
        mus: if sd > 0.0 { sd } else { 1.0 },
    }
}

/// Fit by conditional sum of squares (fast; used for the order search and as starting values).
fn fit_css(order: Order, w: &[f64], start: usize) -> Option<(Vec<f64>, f64)> {
    let lay = layout_for(order, w);
    let m = order.m;
    let obj = |x: &[f64]| {
        let (ar, ma, sar, sma, mean) = lay.unpack(x);
        let (ss, n) = css(
            w,
            &full_ar(&ar, &sar, m),
            &full_ma(&ma, &sma, m),
            mean,
            start,
        );
        if n == 0 || !ss.is_finite() {
            f64::INFINITY
        } else {
            0.5 * n as f64 * (ss / n as f64).ln()
        }
    };
    let x0 = vec![0.0; lay.dim()];
    let (x, v) = minimize(obj, &x0);
    v.is_finite().then_some((x, v))
}

/// Fit an ARIMA of the given order by exact maximum likelihood.
pub fn fit(order: Order, y: &[f64]) -> Option<Arima> {
    fit_opts(order, y, true)
}

/// `thorough`: also optimize from a zero start (not only from the CSS estimates).
fn fit_opts(order: Order, y: &[f64], thorough: bool) -> Option<Arima> {
    let order = non_seasonal_if_m1(order);
    let delta = diff_poly(order.d, order.sd, order.m);
    if y.len() <= delta.len() + order.n_coef() + 2 {
        return None;
    }
    let w = difference(y, &delta);
    let lay = layout_for(order, &w);
    let m = order.m;
    let negll = |x: &[f64]| {
        let (ar, ma, sar, sma, mean) = lay.unpack(x);
        let ssm = Ssm::new(&full_ar(&ar, &sar, m), &full_ma(&ma, &sma, m));
        let ll = concentrated(&filter(&ssm, &w, mean)).0;
        if ll.is_finite() { -ll } else { f64::INFINITY }
    };
    let mut starts = vec![vec![0.0; lay.dim()]];
    if let Some((x, _)) = fit_css(order, &w, 0) {
        if thorough {
            starts.insert(0, x);
        } else {
            starts = vec![x];
        }
    }
    let (x, v) = starts
        .iter()
        .map(|s| minimize(negll, s))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    if !v.is_finite() {
        return None;
    }
    let (ar, ma, sar, sma, mean) = lay.unpack(&x);
    let ssm = Ssm::new(&full_ar(&ar, &sar, m), &full_ma(&ma, &sma, m));
    let (ll, s2) = concentrated(&filter(&ssm, &w, mean));
    Some(Arima {
        order,
        ar,
        ma,
        sar,
        sma,
        mean,
        sigma2: s2,
        loglik: ll,
        aicc: aicc(ll, order.n_coef(), w.len()),
    })
}

fn non_seasonal_if_m1(mut order: Order) -> Order {
    if order.m <= 1 {
        order.sp = 0;
        order.sd = 0;
        order.sq = 0;
        order.m = 0;
    }
    order
}

// ---------------------------------------------------------------------------------------------
// Regression with ARIMA errors

/// `yₜ = xₜ'β + uₜ` with `uₜ` following `arima` (statsmodels SARIMAX with exog and
/// `simple_differencing=True`: y and every regressor are differenced before estimation).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RegArima {
    /// The model of the errors `u = y − Xβ`; its `loglik` and `aicc` are the full model's.
    pub arima: Arima,
    pub beta: Vec<f64>,
    /// Standard errors of β from the numerical Hessian of the log-likelihood (NaN if singular).
    pub beta_se: Vec<f64>,
}

/// A regressor has no (finite) value for a forecast period (both 0-based).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingFuture {
    pub regressor: usize,
    pub period: usize,
}

/// `y − Xβ` over the history (`x` holds one column per regressor).
pub fn xreg_errors(y: &[f64], x: &[Vec<f64>], beta: &[f64]) -> Vec<f64> {
    (0..y.len())
        .map(|t| y[t] - x.iter().zip(beta).map(|(c, b)| c[t] * b).sum::<f64>())
        .collect()
}

/// OLS of `w` on `cols` (plus an intercept when `intercept`): (coefficients, standard errors),
/// intercept excluded from both. `None` when the design is rank deficient (QR with a rank
/// tolerance, as plain regression).
fn ols(w: &[f64], cols: &[Vec<f64>], intercept: bool) -> Option<(Vec<f64>, Vec<f64>)> {
    let mut design: Vec<Vec<f64>> = cols.to_vec();
    if intercept {
        design.insert(0, vec![1.0; w.len()]);
    }
    let (b, rss, inv) = eightball_stats::regress::least_squares(&design, w).ok()?;
    let df = (w.len() - design.len()) as f64;
    let se: Vec<f64> = (0..b.len())
        .map(|j| (rss / df * inv[j][j]).max(0.0).sqrt())
        .collect();
    let skip = usize::from(intercept);
    Some((b[skip..].to_vec(), se[skip..].to_vec()))
}

/// Fit regression with ARIMA errors of the given order by exact maximum likelihood (ARMA
/// coefficients, mean and β jointly). Without regressors this is [`fit`]. `None` if the data
/// are too short, non-finite, or the regressors are collinear after differencing.
pub fn fit_xreg(order: Order, y: &[f64], x: &[Vec<f64>]) -> Option<RegArima> {
    if x.is_empty() {
        return fit(order, y).map(|arima| RegArima {
            arima,
            beta: vec![],
            beta_se: vec![],
        });
    }
    if x.iter().any(|c| c.len() != y.len()) || x.iter().flatten().chain(y).any(|v| !v.is_finite()) {
        return None;
    }
    let order = non_seasonal_if_m1(order);
    let nb = x.len();
    let delta = diff_poly(order.d, order.sd, order.m);
    if y.len() <= delta.len() + order.n_coef() + nb + 2 {
        return None;
    }
    let w = difference(y, &delta);
    let xd: Vec<Vec<f64>> = x.iter().map(|c| difference(c, &delta)).collect();
    let (b0, se0) = ols(&w, &xd, order.constant)?;
    // β = b0 + scale · coordinate keeps the optimizer's coordinates near unit size.
    let scale: Vec<f64> = se0
        .iter()
        .map(|s| if s.is_finite() && *s > 0.0 { *s } else { 1.0 })
        .collect();
    let z0 = xreg_errors(&w, &xd, &b0);
    let lay = layout_for(order, &z0);
    let dim = lay.dim();
    let m = order.m;
    let beta_of =
        |x: &[f64]| -> Vec<f64> { (0..nb).map(|j| b0[j] + scale[j] * x[dim + j]).collect() };
    let negll = |x: &[f64]| {
        let (ar, ma, sar, sma, mean) = lay.unpack(&x[..dim]);
        let ssm = Ssm::new(&full_ar(&ar, &sar, m), &full_ma(&ma, &sma, m));
        let z = xreg_errors(&w, &xd, &beta_of(x));
        let ll = concentrated(&filter(&ssm, &z, mean)).0;
        if ll.is_finite() { -ll } else { f64::INFINITY }
    };
    let mut starts = vec![vec![0.0; dim + nb]];
    if let Some((mut s, _)) = fit_css(order, &z0, 0) {
        s.resize(dim + nb, 0.0);
        starts.insert(0, s);
    }
    let (xh, v) = starts
        .iter()
        .map(|s| minimize(negll, s))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    if !v.is_finite() {
        return None;
    }
    let beta = beta_of(&xh);
    let (ar, ma, sar, sma, mean) = lay.unpack(&xh[..dim]);
    let ssm = Ssm::new(&full_ar(&ar, &sar, m), &full_ma(&ma, &sma, m));
    let (ll, s2) = concentrated(&filter(&ssm, &xreg_errors(&w, &xd, &beta), mean));
    // β block of the inverse Hessian. The ARMA transform is a separate block of the Jacobian, so
    // it does not change the β block; the concentrated (profile) likelihood gives the same block.
    let cov = inverse_hessian(&negll, &xh);
    let beta_se = (0..nb)
        .map(|j| {
            let c = cov
                .as_ref()
                .map_or(f64::NAN, |c| c[(dim + j) * (dim + nb) + dim + j]);
            if c > 0.0 {
                scale[j] * c.sqrt()
            } else {
                f64::NAN
            }
        })
        .collect();
    Some(RegArima {
        arima: Arima {
            order,
            ar,
            ma,
            sar,
            sma,
            mean,
            sigma2: s2,
            loglik: ll,
            aicc: aicc(ll, order.n_coef() + nb, w.len()),
        },
        beta,
        beta_se,
    })
}

/// Inverse of the central-difference Hessian of `f` at `x` (row-major), if it is invertible.
fn inverse_hessian(f: &impl Fn(&[f64]) -> f64, x: &[f64]) -> Option<Vec<f64>> {
    let d = x.len();
    let h = 1e-4;
    let at = |i: usize, si: f64, j: usize, sj: f64| {
        let mut p = x.to_vec();
        p[i] += si * h;
        p[j] += sj * h;
        f(&p)
    };
    let mut hess = vec![0.0; d * d];
    for i in 0..d {
        for j in i..d {
            let v = (at(i, 1.0, j, 1.0) - at(i, 1.0, j, -1.0) - at(i, -1.0, j, 1.0)
                + at(i, -1.0, j, -1.0))
                / (4.0 * h * h);
            hess[i * d + j] = v;
            hess[j * d + i] = v;
        }
    }
    let mut inv = vec![0.0; d * d];
    for j in 0..d {
        let mut e = vec![0.0; d];
        e[j] = 1.0;
        if !solve(&mut hess.clone(), &mut e, d) {
            return None;
        }
        for i in 0..d {
            inv[i * d + j] = e[i];
        }
    }
    Some(inv)
}

/// `xₜ'β` for the first `h` future periods, or the first missing regressor value.
fn future_xbeta(x_future: &[Vec<f64>], beta: &[f64], h: usize) -> Result<Vec<f64>, MissingFuture> {
    for (j, c) in x_future.iter().enumerate() {
        if let Some(period) = (0..h).find(|&i| !c.get(i).is_some_and(|v| v.is_finite())) {
            return Err(MissingFuture {
                regressor: j,
                period,
            });
        }
    }
    Ok((0..h)
        .map(|i| x_future.iter().zip(beta).map(|(c, b)| c[i] * b).sum())
        .collect())
}

/// Forecast `h` steps given the regressors' history `x` and their future values `x_future`
/// (forecast variance treats β as known, as statsmodels does).
pub fn forecast_xreg(
    model: &RegArima,
    y: &[f64],
    x: &[Vec<f64>],
    x_future: &[Vec<f64>],
    h: usize,
) -> Result<ArimaForecast, MissingFuture> {
    let xf = future_xbeta(x_future, &model.beta, h)?;
    let u = xreg_errors(y, x, &model.beta);
    let mut fc = forecast(&model.arima, &u, h);
    // In-sample: fitted u plus xₜ'β = yₜ − uₜ.
    for ((f, a), b) in fc.fitted.iter_mut().zip(y).zip(&u) {
        *f += a - b;
    }
    fc.forecast.iter_mut().zip(&xf).for_each(|(f, v)| *f += v);
    Ok(fc)
}

/// Simulated paths (as [`paths`]) given future regressor values.
pub fn paths_xreg(
    model: &RegArima,
    y: &[f64],
    x: &[Vec<f64>],
    x_future: &[Vec<f64>],
    h: usize,
    n_paths: usize,
    seed: u64,
) -> Result<Vec<Vec<f64>>, MissingFuture> {
    let xf = future_xbeta(x_future, &model.beta, h)?;
    let mut out = paths(
        &model.arima,
        &xreg_errors(y, x, &model.beta),
        h,
        n_paths,
        seed,
    );
    for p in &mut out {
        p.iter_mut().zip(&xf).for_each(|(v, b)| *v += b);
    }
    Ok(out)
}

/// A regression with ARIMA errors ready to forecast from any prefix of its history: the fitted
/// model with its lag-shifted regressor columns.
#[derive(Debug, Clone, PartialEq)]
pub struct XregFit {
    pub model: RegArima,
    /// First row of y in the fit (the largest regressor lag).
    pub start: usize,
    /// History rows; the rows after them hold each regressor's forecast.
    pub n: usize,
    /// Lag-shifted regressor columns over the history and forecast rows.
    pub x: Vec<Vec<f64>>,
    /// Per path, the lag-shifted columns of the forecast rows from each regressor's simulated path.
    pub x_paths: Vec<Vec<Vec<f64>>>,
}

impl XregFit {
    /// Regressor columns over rows `from..to` (NaN past the stored rows).
    fn rows(&self, from: usize, to: usize) -> Vec<Vec<f64>> {
        self.x
            .iter()
            .map(|c| {
                (from..to)
                    .map(|t| c.get(t).copied().unwrap_or(f64::NAN))
                    .collect()
            })
            .collect()
    }

    /// One-step fitted values over `y` and an `h`-step forecast from its end.
    pub fn forecast(&self, y: &[f64], h: usize) -> Result<(Vec<f64>, Vec<f64>), MissingFuture> {
        let t = y.len();
        if t <= self.start {
            return Ok((vec![f64::NAN; t], vec![f64::NAN; h]));
        }
        let f = forecast_xreg(
            &self.model,
            &y[self.start..],
            &self.rows(self.start, t),
            &self.rows(t, t + h),
            h,
        )?;
        let mut fitted = vec![f64::NAN; self.start];
        fitted.extend(f.fitted);
        Ok((fitted, f.forecast))
    }

    /// Simulated paths from the end of `y`: ARIMA error paths plus xβ, with each regressor's
    /// simulated path on forecast rows (its point forecast if there are no paths).
    pub fn paths(&self, y: &[f64], h: usize, n_paths: usize, seed: u64) -> Vec<Vec<f64>> {
        let t = y.len();
        if t <= self.start {
            return vec![vec![f64::NAN; h]; n_paths];
        }
        let u = xreg_errors(
            &y[self.start..],
            &self.rows(self.start, t),
            &self.model.beta,
        );
        let mut out = paths(&self.model.arima, &u, h, n_paths, seed);
        let future = self.rows(t, t + h);
        for (p, path) in out.iter_mut().enumerate() {
            for (k, v) in path.iter_mut().enumerate() {
                let row = t + k;
                *v += self
                    .model
                    .beta
                    .iter()
                    .enumerate()
                    .map(|(j, b)| {
                        let x = match self.x_paths.get(p % self.x_paths.len().max(1)) {
                            Some(xp) if row >= self.n => {
                                xp[j].get(row - self.n).copied().unwrap_or(f64::NAN)
                            }
                            _ => future[j][k],
                        };
                        b * x
                    })
                    .sum::<f64>();
            }
        }
        out
    }

    /// The same order refitted on the prefix `y` of the history.
    pub fn refit(&self, y: &[f64]) -> Option<XregFit> {
        let t = y.len();
        let model = fit_xreg(
            self.model.arima.order,
            y.get(self.start..)?,
            &self.rows(self.start, t),
        )?;
        Some(XregFit {
            model,
            ..self.clone()
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Order selection

/// KPSS level-stationarity statistic (short lag truncation, as urca/forecast).
pub fn kpss(y: &[f64]) -> f64 {
    let n = y.len();
    if n < 3 {
        return 0.0;
    }
    let mean = y.iter().sum::<f64>() / n as f64;
    let e: Vec<f64> = y.iter().map(|v| v - mean).collect();
    let mut s = 0.0;
    let mut eta = 0.0;
    for v in &e {
        s += v;
        eta += s * s;
    }
    let l = (4.0 * (n as f64 / 100.0).powf(0.25)).trunc() as usize;
    let mut s2 = e.iter().map(|v| v * v).sum::<f64>() / n as f64;
    for k in 1..=l.min(n - 1) {
        let g: f64 = (k..n).map(|t| e[t] * e[t - k]).sum::<f64>() / n as f64;
        s2 += 2.0 * (1.0 - k as f64 / (l as f64 + 1.0)) * g;
    }
    if s2 <= 0.0 {
        return 0.0;
    }
    eta / (n as f64 * n as f64 * s2)
}

/// Number of first differences (0–2) by repeated KPSS tests at the 5% level.
pub fn ndiffs(y: &[f64]) -> usize {
    let mut x = y.to_vec();
    for d in 0..2 {
        let var = {
            let m = x.iter().sum::<f64>() / x.len().max(1) as f64;
            x.iter().map(|v| (v - m).powi(2)).sum::<f64>()
        };
        if x.len() < 8 || var <= 1e-12 || kpss(&x) < 0.463 {
            return d;
        }
        x = difference(&x, &[1.0, -1.0]);
    }
    2
}

/// Seasonal differencing (0 or 1) by seasonal strength of a classical decomposition (> 0.64,
/// Wang, Smith & Hyndman 2006 — the forecast package's default `seas` test).
pub fn nsdiffs(y: &[f64], m: usize) -> usize {
    let n = y.len();
    if m < 2 || n < 2 * m + 2 {
        return 0;
    }
    // Centered 2×m moving average trend.
    let half = m / 2;
    let trend: Vec<f64> = (0..n)
        .map(|t| {
            if t < half || t + half >= n {
                return f64::NAN;
            }
            if m.is_multiple_of(2) {
                let s: f64 = y[t - half + 1..t + half].iter().sum();
                (s + 0.5 * (y[t - half] + y[t + half])) / m as f64
            } else {
                y[t - half..=t + half].iter().sum::<f64>() / m as f64
            }
        })
        .collect();
    let detr: Vec<f64> = y.iter().zip(&trend).map(|(a, b)| a - b).collect();
    let mut season = vec![0.0; m];
    for (j, s) in season.iter_mut().enumerate() {
        let v: Vec<f64> = detr
            .iter()
            .skip(j)
            .step_by(m)
            .copied()
            .filter(|x| x.is_finite())
            .collect();
        *s = v.iter().sum::<f64>() / v.len().max(1) as f64;
    }
    let sm = season.iter().sum::<f64>() / m as f64;
    let (mut sr, mut r): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
    for (t, d) in detr.iter().enumerate() {
        if d.is_finite() {
            let s = season[t % m] - sm;
            r.push(d - s);
            sr.push(*d);
        }
    }
    let var = |v: &[f64]| {
        let m = v.iter().sum::<f64>() / v.len() as f64;
        v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64
    };
    let strength = if var(&sr) > 0.0 {
        (1.0 - var(&r) / var(&sr)).max(0.0)
    } else {
        0.0
    };
    usize::from(strength > 0.64)
}

/// Automatic order selection: differencing by unit-root / seasonal-strength tests, then a
/// stepwise search over (p, q, P, Q, constant) by AICc on conditional-sum-of-squares fits, with
/// the two best candidates refitted by exact maximum likelihood.
pub fn auto(y: &[f64], m: usize) -> Option<Arima> {
    auto_with(y, m, Search::Exact)
}

/// [`auto`] with a choice of how many CSS-best candidates are refitted exactly.
pub fn auto_with(y: &[f64], m: usize, search: Search) -> Option<Arima> {
    refit_best(
        stepwise(y, &[], m)?,
        search,
        |o| fit_opts(o, y, false),
        |a| a.aicc,
    )
}

/// Automatic order selection with regressors, as R `auto.arima(xreg = )`: differencing from the
/// residuals of an OLS of y on the regressors, then the [`auto_with`] search with the regressors
/// in every candidate (β from OLS on the differenced data for the CSS scores, jointly estimated
/// in the exact refits). Without regressors this is [`auto_with`].
pub fn auto_xreg(y: &[f64], x: &[Vec<f64>], m: usize, search: Search) -> Option<RegArima> {
    if x.is_empty() {
        return auto_with(y, m, search).map(|arima| RegArima {
            arima,
            beta: vec![],
            beta_se: vec![],
        });
    }
    if x.iter().any(|c| c.len() != y.len()) || x.iter().flatten().chain(y).any(|v| !v.is_finite()) {
        return None;
    }
    refit_best(
        stepwise(y, x, m)?,
        search,
        |o| fit_xreg(o, y, x),
        |r| r.arima.aicc,
    )
}

/// Refit the CSS-best candidates exactly: the lower AICc of the two best (`Exact`) or the first
/// that fits (`Fast`).
fn refit_best<T>(
    cands: Vec<Order>,
    search: Search,
    fit: impl Fn(Order) -> Option<T>,
    aicc: impl Fn(&T) -> f64,
) -> Option<T> {
    let mut best_two = cands.into_iter().take(2);
    match search {
        Search::Exact => best_two
            .filter_map(fit)
            .min_by(|a, b| aicc(a).total_cmp(&aicc(b))),
        Search::Fast => best_two.find_map(fit),
    }
}

/// R's `is.constant`: `all.equal(x, rep(x[1]))`, a mean relative difference within 1.5e-8.
fn is_constant(x: &[f64]) -> bool {
    let Some(&first) = x.first() else {
        return true;
    };
    let n = x.len() as f64;
    let diff = x.iter().map(|v| (v - first).abs()).sum::<f64>() / n;
    let scale = x.iter().map(|v| v.abs()).sum::<f64>() / n;
    let tol = 1.5e-8;
    (if scale > tol { diff / scale } else { diff }) <= tol
}

/// Stepwise search: candidate orders with finite CSS AICc, best first. With regressors, the
/// differencing tests run on the OLS residuals and each candidate's CSS fit is on the differenced
/// series less the differenced regressors times their OLS coefficients.
fn stepwise(y: &[f64], x: &[Vec<f64>], m: usize) -> Option<Vec<Order>> {
    let m = if m >= 2 && y.len() >= 2 * m + 4 { m } else { 0 };
    let base = if x.is_empty() {
        y.to_vec()
    } else {
        xreg_errors(y, x, &ols(y, x, true)?.0)
    };
    // As R auto.arima(xreg = ): one difference fewer if it would make a regressor constant.
    let flattens = |d: usize, sd: usize| {
        x.iter()
            .any(|c| is_constant(&difference(c, &diff_poly(d, sd, m))))
    };
    let mut sd = if m > 0 { nsdiffs(&base, m) } else { 0 };
    if sd > 0 && flattens(0, sd) {
        sd -= 1;
    }
    let ys = if sd > 0 {
        difference(&base, &diff_poly(0, sd, m))
    } else {
        base
    };
    let mut d = ndiffs(&ys);
    if d > 0 && flattens(d, sd) {
        d -= 1;
    }
    let delta = diff_poly(d, sd, m);
    let w = difference(y, &delta);
    let n = w.len();
    let nb = x.len();
    let allow_const = d + sd <= 1;
    // Series each candidate's CSS fit sees, without and with a constant (`None`: the constant
    // is not allowed or is collinear with the differenced regressors).
    let (z_plain, z_const) = if x.is_empty() {
        (w.clone(), allow_const.then(|| w.clone()))
    } else {
        let xd: Vec<Vec<f64>> = x.iter().map(|c| difference(c, &delta)).collect();
        let z = |constant: bool| -> Option<Vec<f64>> {
            Some(xreg_errors(&w, &xd, &ols(&w, &xd, constant)?.0))
        };
        (z(false)?, if allow_const { z(true) } else { None })
    };
    let (max_p, max_q, max_sp, max_sq) = (
        5usize,
        5usize,
        if m > 0 { 2 } else { 0 },
        if m > 0 { 2 } else { 0 },
    );
    // Condition every candidate on the same leading points so their CSS likelihoods compare.
    let cond = (max_p + max_sp * m.max(1)).min(n / 4);
    let mut seen = std::collections::HashMap::<Order, f64>::new();
    let score = |o: Order, seen: &mut std::collections::HashMap<Order, f64>| -> f64 {
        if let Some(v) = seen.get(&o) {
            return *v;
        }
        let v = if n <= cond + o.n_coef() + 3 {
            f64::INFINITY
        } else {
            let z = if o.constant {
                z_const.as_ref()
            } else {
                Some(&z_plain)
            };
            match z.and_then(|z| fit_css(o, z, cond)) {
                Some((_, half_n_log_s2)) => {
                    let neff = n - cond;
                    // ll = −n/2 (log 2π + 1) − n/2 log σ²
                    let ll = -0.5 * neff as f64 * ((2.0 * std::f64::consts::PI).ln() + 1.0)
                        - half_n_log_s2;
                    aicc(ll, o.n_coef() + nb, neff)
                }
                None => f64::INFINITY,
            }
        };
        seen.insert(o, v);
        v
    };
    let mk = |p, q, sp, sq, c| Order {
        p,
        d,
        q,
        sp,
        sd,
        sq,
        m,
        constant: c && allow_const,
    };
    let seasonal = m > 0;
    let mut best = mk(2, 2, usize::from(seasonal), usize::from(seasonal), true);
    let mut best_v = score(best, &mut seen);
    for o in [
        mk(0, 0, 0, 0, true),
        mk(1, 0, usize::from(seasonal), 0, true),
        mk(0, 1, 0, usize::from(seasonal), true),
        mk(0, 0, 0, 0, false),
    ] {
        let v = score(o, &mut seen);
        if v < best_v {
            (best, best_v) = (o, v);
        }
    }
    for _ in 0..40 {
        let b = best;
        let mut moves: Vec<Order> = Vec::new();
        let add = |v: usize, delta: i64, max: usize| -> Option<usize> {
            let n = v as i64 + delta;
            (n >= 0 && n as usize <= max).then_some(n as usize)
        };
        for (dp, dq) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
        ] {
            if let (Some(p), Some(q)) = (add(b.p, dp, max_p), add(b.q, dq, max_q)) {
                moves.push(Order { p, q, ..b });
            }
        }
        if seasonal {
            for (dp, dq) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)] {
                if let (Some(sp), Some(sq)) = (add(b.sp, dp, max_sp), add(b.sq, dq, max_sq)) {
                    moves.push(Order { sp, sq, ..b });
                }
            }
        }
        if allow_const {
            moves.push(Order {
                constant: !b.constant,
                ..b
            });
        }
        let mut improved = false;
        for o in moves {
            let v = score(o, &mut seen);
            if v < best_v - 1e-9 {
                (best, best_v) = (o, v);
                improved = true;
            }
        }
        if !improved {
            break;
        }
    }
    let mut cands: Vec<(Order, f64)> = seen.into_iter().filter(|(_, v)| v.is_finite()).collect();
    cands.sort_by(|a, b| a.1.total_cmp(&b.1));
    Some(cands.into_iter().map(|(o, _)| o).collect())
}

// ---------------------------------------------------------------------------------------------
// Forecasting

/// `1/δ(B)` expansion coefficients c₀..c_{h−1}.
fn inverse_diff(delta: &[f64], h: usize) -> Vec<f64> {
    let mut c = vec![0.0; h];
    for j in 0..h {
        c[j] = if j == 0 { 1.0 } else { 0.0 };
        for k in 1..delta.len().min(j + 1) {
            c[j] -= delta[k] * c[j - k];
        }
    }
    c
}

#[derive(Debug)]
pub struct ArimaForecast {
    /// One-step in-sample predictions of y (NaN for the first deg δ points).
    pub fitted: Vec<f64>,
    pub forecast: Vec<f64>,
    /// Forecast standard errors.
    pub se: Vec<f64>,
    /// Standardized innovations scaled by σ (for bootstrapping).
    pub residuals: Vec<f64>,
}

/// Filter y with the model's coefficients and forecast `h` steps.
pub fn forecast(model: &Arima, y: &[f64], h: usize) -> ArimaForecast {
    let o = &model.order;
    let delta = diff_poly(o.d, o.sd, o.m);
    let k = delta.len() - 1;
    let n = y.len();
    if n <= k {
        let last = y.last().copied().unwrap_or(f64::NAN);
        return ArimaForecast {
            fitted: vec![f64::NAN; n],
            forecast: vec![last; h],
            se: vec![f64::NAN; h],
            residuals: vec![],
        };
    }
    let w = difference(y, &delta);
    let ssm = Ssm::new(
        &full_ar(&model.ar, &model.sar, o.m),
        &full_ma(&model.ma, &model.sma, o.m),
    );
    let fl = filter(&ssm, &w, model.mean);
    let mut fitted = vec![f64::NAN; k];
    for (i, pw) in fl.pred.iter().enumerate() {
        let t = i + k;
        fitted.push(pw - (1..=k).map(|j| delta[j] * y[t - j]).sum::<f64>());
    }
    // Point forecasts of w, then integrate.
    let mut a = fl.a.clone();
    let mut hist = y.to_vec();
    let mut fc = Vec::with_capacity(h);
    for i in 0..h {
        if i > 0 {
            a = ssm.tx(&a);
        }
        let wf = model.mean + a[0];
        let v = wf
            - (1..=k)
                .map(|j| delta[j] * hist[hist.len() - j])
                .sum::<f64>();
        hist.push(v);
        fc.push(v);
    }
    // Exact error variances: e_y(h) = g_hᵀ e₁ + Σ_{j=2..h} b_{hj} ε_{n+j}.
    let r = ssm.r;
    let c = inverse_diff(&delta, h);
    let mut zt: Vec<Vec<f64>> = Vec::with_capacity(h); // rows Z Tʲ
    let mut row = vec![0.0; r];
    row[0] = 1.0;
    for _ in 0..h {
        zt.push(row.clone());
        // (Z Tʲ) T: new[0] = Σ rowᵢ φᵢ, new[j] = row[j−1]
        let first: f64 = row.iter().zip(&ssm.phi).map(|(a, b)| a * b).sum();
        row = (0..r)
            .map(|j| if j == 0 { first } else { row[j - 1] })
            .collect();
    }
    let zr: Vec<f64> = zt
        .iter()
        .map(|z| z.iter().zip(&ssm.rv).map(|(a, b)| a * b).sum())
        .collect();
    let se = (1..=h)
        .map(|hh| {
            let mut g = vec![0.0; r];
            for i in 1..=hh {
                for (gj, zj) in g.iter_mut().zip(&zt[i - 1]) {
                    *gj += c[hh - i] * zj;
                }
            }
            let mut var = 0.0;
            for i in 0..r {
                for j in 0..r {
                    var += g[i] * fl.p[i * r + j] * g[j];
                }
            }
            for jj in 2..=hh {
                let b: f64 = (jj..=hh).map(|i| c[hh - i] * zr[i - jj]).sum();
                var += b * b;
            }
            (model.sigma2 * var.max(0.0)).sqrt()
        })
        .collect();
    let residuals = fl.v.iter().zip(&fl.f).map(|(v, f)| v / f.sqrt()).collect();
    ArimaForecast {
        fitted,
        forecast: fc,
        se,
        residuals,
    }
}

/// Simulated future paths: the uncertain final state is drawn from its Gaussian filtering
/// distribution and future shocks are bootstrapped from the standardized innovations.
pub fn paths(model: &Arima, y: &[f64], h: usize, n_paths: usize, seed: u64) -> Vec<Vec<f64>> {
    simulate(model, y, h, n_paths, Shocks::Random(seed))
}

/// Paths driven by caller-chosen innovations `shock(path, step)` (in data units), from the
/// filtered end-of-sample state without extra state jitter. Used for joint bootstraps.
pub fn paths_with(
    model: &Arima,
    y: &[f64],
    h: usize,
    n_paths: usize,
    shock: &dyn Fn(usize, usize) -> f64,
) -> Vec<Vec<f64>> {
    simulate(model, y, h, n_paths, Shocks::Given(shock))
}

enum Shocks<'a> {
    Random(u64),
    Given(&'a dyn Fn(usize, usize) -> f64),
}

fn simulate(model: &Arima, y: &[f64], h: usize, n_paths: usize, shocks: Shocks) -> Vec<Vec<f64>> {
    let seed = match shocks {
        Shocks::Random(seed) => seed,
        Shocks::Given(_) => 0,
    };
    let o = &model.order;
    let delta = diff_poly(o.d, o.sd, o.m);
    let k = delta.len() - 1;
    if y.len() <= k + 1 {
        return vec![vec![y.last().copied().unwrap_or(f64::NAN); h]; n_paths];
    }
    let w = difference(y, &delta);
    let ssm = Ssm::new(
        &full_ar(&model.ar, &model.sar, o.m),
        &full_ma(&model.ma, &model.sma, o.m),
    );
    let fl = filter(&ssm, &w, model.mean);
    let r = ssm.r;
    let sigma = model.sigma2.max(0.0).sqrt();
    let mut resid: Vec<f64> =
        fl.v.iter()
            .zip(&fl.f)
            .map(|(v, f)| v / f.sqrt())
            .skip(k.min(fl.v.len() / 4))
            .collect();
    let mean = resid.iter().sum::<f64>() / resid.len().max(1) as f64;
    resid.iter_mut().for_each(|r| *r -= mean);
    // State uncertainty beyond the next shock: P₁ − R Rᵀ (≥ 0), Cholesky with clamped pivots.
    let mut s: Vec<f64> = (0..r * r)
        .map(|i| fl.p[i] - ssm.rv[i / r] * ssm.rv[i % r])
        .collect();
    let mut l = vec![0.0; r * r];
    for j in 0..r {
        let mut dj = s[j * r + j];
        for kk in 0..j {
            dj -= l[j * r + kk] * l[j * r + kk];
        }
        let dj = if dj > 1e-12 { dj.sqrt() } else { 0.0 };
        l[j * r + j] = dj;
        for i in j + 1..r {
            let mut v = s[i * r + j];
            for kk in 0..j {
                v -= l[i * r + kk] * l[j * r + kk];
            }
            l[i * r + j] = if dj > 0.0 { v / dj } else { 0.0 };
        }
    }
    s.clear();
    let stream = eightball_stats::rng::Stream::new(
        seed,
        eightball_stats::rng::stream_id("forecast/arima-paths"),
    );
    // Box–Muller standard normal from the (index, sub-stream) pair.
    let normal = |idx: u64, sub: u32| {
        let u1 = stream.uniform(idx, sub).max(1e-300);
        let u2 = stream.uniform(idx, sub + 1);
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    };
    let shock = |p: usize, i: usize| {
        if let Shocks::Given(given) = &shocks {
            return given(p, i);
        }
        let idx = (p * (h + r) + i) as u64;
        if resid.is_empty() {
            normal(idx, 1) * sigma
        } else {
            let u = stream.uniform(idx, 0);
            // Standardized innovations already have standard deviation σ (centring, as R's
            // simulate.Arima(bootstrap = TRUE) does, keeps path means on the forecast).
            resid[((u * resid.len() as f64) as usize).min(resid.len() - 1)]
        }
    };
    let mut out = Vec::with_capacity(n_paths);
    for p in 0..n_paths {
        let z: Vec<f64> = (0..r)
            .map(|i| match shocks {
                Shocks::Random(_) => normal((p * (h + r) + h + i) as u64, 3) * sigma,
                Shocks::Given(_) => 0.0,
            })
            .collect();
        let mut a: Vec<f64> = (0..r)
            .map(|i| fl.a[i] + (0..=i).map(|j| l[i * r + j] * z[j]).sum::<f64>())
            .collect();
        let mut hist: Vec<f64> = y[y.len() - k..].to_vec();
        let mut path = Vec::with_capacity(h);
        for i in 0..h {
            if i > 0 {
                a = ssm.tx(&a);
            }
            let e = shock(p, i);
            for (aj, rj) in a.iter_mut().zip(&ssm.rv) {
                *aj += rj * e;
            }
            let wv = model.mean + a[0];
            let v = wv
                - (1..=k)
                    .map(|j| delta[j] * hist[hist.len() - j])
                    .sum::<f64>();
            hist.push(v);
            path.push(v);
        }
        out.push(path);
    }
    out
}
