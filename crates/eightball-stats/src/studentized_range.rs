//! Studentized range distribution (the range of k standard normals over an independent
//! chi/√ν scale), for Tukey's HSD. Computed by adaptive Gauss–Kronrod quadrature of the
//! double integral, as `scipy.stats.studentized_range` does with `nquad`:
//!
//! P(Q > q) = ∫₀^∞ f_ν(s) · (1 − W(q·s)) ds,  W(w) = k ∫ φ(z) [Φ(z + w) − Φ(z)]^(k−1) dz,
//!
//! with f_ν the density of √(χ²_ν/ν). For ν ≥ 100 000 the scale is taken as 1 (scipy's switch).

// libm, not statrs: statrs' erfc is only good to about 1e-11.
use libm::{erfc, lgamma};
use std::f64::consts::{PI, SQRT_2};

/// Upper tail P(Q > q) for k groups and ν degrees of freedom.
pub fn sf(q: f64, k: f64, df: f64) -> f64 {
    if q <= 0.0 {
        return 1.0;
    }
    if df >= 100_000.0 {
        return (1.0 - w_range(q, k)).clamp(0.0, 1.0);
    }
    let log_const = df / 2.0 * df.ln() - lgamma(df / 2.0) - (df / 2.0 - 1.0) * 2f64.ln();
    let density = |s: f64| {
        if s <= 0.0 {
            0.0
        } else {
            (log_const + (df - 1.0) * s.ln() - df * s * s / 2.0).exp()
        }
    };
    let integrand = |s: f64| {
        let d = density(s);
        if d == 0.0 {
            0.0
        } else {
            d * (1.0 - w_range(q * s, k))
        }
    };
    let mode = ((df - 1.0) / df).max(0.0).sqrt();
    let sd = 1.0 / (2.0 * df).sqrt();
    let mut cuts = vec![0.0];
    cuts.extend(
        (-4..=4)
            .map(|j| mode + f64::from(2 * j) * sd)
            .filter(|&c| c > 0.0),
    );
    cuts.push(mode + 40.0 * sd);
    let total: f64 = cuts
        .windows(2)
        .map(|w| adaptive(&integrand, w[0], w[1], TOL, 40))
        .sum();
    total.clamp(0.0, 1.0)
}

/// Quantile: the q with P(Q ≤ q) = p (Illinois root finding on the tail).
pub fn ppf(p: f64, k: f64, df: f64) -> f64 {
    let target = 1.0 - p;
    let g = |q: f64| sf(q, k, df) - target;
    let (mut a, mut b) = (0.0, 2.0);
    let (mut ga, mut gb) = (g(a), g(b));
    while gb > 0.0 {
        a = b;
        ga = gb;
        b *= 2.0;
        gb = g(b);
    }
    let mut side = 0;
    let mut last = f64::NAN;
    for _ in 0..200 {
        let c = (a * gb - b * ga) / (gb - ga);
        let gc = g(c);
        if gc == 0.0 || (c - last).abs() <= 1e-12 * c {
            return c;
        }
        last = c;
        if (gc > 0.0) == (ga > 0.0) {
            a = c;
            ga = gc;
            if side == -1 {
                gb /= 2.0;
            }
            side = -1;
        } else {
            b = c;
            gb = gc;
            if side == 1 {
                ga /= 2.0;
            }
            side = 1;
        }
    }
    (a + b) / 2.0
}

/// Probability that the range of k standard normals is at most w.
fn w_range(w: f64, k: f64) -> f64 {
    let phi = |z: f64| (-z * z / 2.0).exp() / (2.0 * PI).sqrt();
    // Φ(z + w) − Φ(z) from the nearer tail to avoid cancellation.
    let band = |z: f64| {
        if z > 0.0 {
            0.5 * (erfc(z / SQRT_2) - erfc((z + w) / SQRT_2))
        } else {
            0.5 * (erfc(-(z + w) / SQRT_2) - erfc(-z / SQRT_2))
        }
    };
    let f = |z: f64| k * phi(z) * band(z).powf(k - 1.0);
    // φ(z) < 1e-18 outside ±9.
    (-3..3)
        .map(|i| adaptive(&f, 3.0 * f64::from(i), 3.0 * f64::from(i + 1), TOL, 40))
        .sum::<f64>()
        .min(1.0)
}

// Gauss–Kronrod 7/15 nodes and weights (QUADPACK qk15).
const XGK: [f64; 8] = [
    0.991_455_371_120_812_6,
    0.949_107_912_342_758_5,
    0.864_864_423_359_769_1,
    0.741_531_185_599_394_4,
    0.586_087_235_467_691_1,
    0.405_845_151_377_397_2,
    0.207_784_955_007_898_5,
    0.0,
];
const WGK: [f64; 8] = [
    0.022_935_322_010_529_22,
    0.063_092_092_629_978_55,
    0.104_790_010_322_250_18,
    0.140_653_259_715_525_92,
    0.169_004_726_639_267_9,
    0.190_350_578_064_785_4,
    0.204_432_940_075_298_9,
    0.209_482_141_084_727_83,
];
const WG: [f64; 4] = [
    0.129_484_966_168_869_7,
    0.279_705_391_489_276_7,
    0.381_830_050_505_118_9,
    0.417_959_183_673_469_4,
];

/// Kronrod estimate and QUADPACK's error estimate on [a, b].
fn gk15(f: &impl Fn(f64) -> f64, a: f64, b: f64) -> (f64, f64) {
    let (c, h) = ((a + b) / 2.0, (b - a) / 2.0);
    let fc = f(c);
    let mut fv = [(0.0, 0.0); 7];
    let mut kron = WGK[7] * fc;
    let mut gauss = WG[3] * fc;
    let mut abs = WGK[7] * fc.abs();
    for i in 0..7 {
        let (f1, f2) = (f(c - h * XGK[i]), f(c + h * XGK[i]));
        fv[i] = (f1, f2);
        kron += WGK[i] * (f1 + f2);
        abs += WGK[i] * (f1.abs() + f2.abs());
        if i % 2 == 1 {
            gauss += WG[i / 2] * (f1 + f2);
        }
    }
    let mid = kron / 2.0;
    let asc = (WGK[7] * (fc - mid).abs()
        + (0..7)
            .map(|i| WGK[i] * ((fv[i].0 - mid).abs() + (fv[i].1 - mid).abs()))
            .sum::<f64>())
        * h.abs();
    let mut err = ((kron - gauss) * h).abs();
    if asc != 0.0 && err != 0.0 {
        err = asc * (200.0 * err / asc).powf(1.5).min(1.0);
    }
    (kron * h, err.max(50.0 * f64::EPSILON * abs * h.abs()))
}

/// Per-panel tolerance on QUADPACK's error estimate (absolute, or 10× relative); reproduces
/// scipy's tails down to 1e-7 within 3e-10 relative (oracles/gen_stats2.py).
const TOL: f64 = 1e-12;

fn adaptive(f: &impl Fn(f64) -> f64, a: f64, b: f64, tol: f64, depth: u32) -> f64 {
    let (k, err) = gk15(f, a, b);
    if err <= tol.max(10.0 * tol * k.abs()) || depth == 0 {
        return k;
    }
    let m = (a + b) / 2.0;
    adaptive(f, a, m, tol, depth - 1) + adaptive(f, m, b, tol, depth - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gauss_kronrod_is_exact_for_polynomials() {
        let (k, _) = gk15(&|x: f64| x.powi(20), -1.0, 1.0);
        assert!((k - 2.0 / 21.0).abs() < 1e-15, "{k}");
        let (g, err) = gk15(&|x: f64| x.powi(12), 0.0, 1.0);
        assert!((g - 1.0 / 13.0).abs() < 1e-15 && err < 1e-15, "{g} {err}");
    }
}
