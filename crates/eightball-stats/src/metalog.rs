//! Metalog distribution (Keelin 2016): a quantile function linear in its coefficients,
//! fitted to elicited `[p, x]` pairs. Supports unbounded, semi-bounded and bounded forms.

#[derive(Debug, Clone)]
pub struct Metalog {
    a: Vec<f64>,
    lower: Option<f64>,
    upper: Option<f64>,
}

fn basis(j: usize, y: f64) -> f64 {
    let l = (y / (1.0 - y)).ln();
    let c = y - 0.5;
    match j {
        1 => 1.0,
        2 => l,
        3 => c * l,
        4 => c,
        j if j % 2 == 1 => c.powi(((j - 1) / 2) as i32),
        j => c.powi((j / 2 - 1) as i32) * l,
    }
}

/// Solve `A x = b` (n×n, row-major) by Gaussian elimination with partial pivoting.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let piv = (col..n).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[piv][col].abs() < 1e-300 {
            return None;
        }
        a.swap(col, piv);
        b.swap(col, piv);
        for r in col + 1..n {
            let f = a[r][col] / a[col][col];
            let (top, rest) = a.split_at_mut(r);
            for (x, &y) in rest[0][col..].iter_mut().zip(&top[col][col..]) {
                *x -= f * y;
            }
            b[r] -= f * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|c| a[r][c] * x[c]).sum();
        x[r] = (b[r] - s) / a[r][r];
    }
    Some(x)
}

impl Metalog {
    pub fn fit(
        q: &[(f64, f64)],
        lower: Option<f64>,
        upper: Option<f64>,
        terms: Option<u8>,
    ) -> Result<Self, String> {
        let n = q.len();
        let k = terms.map_or(n.min(16), usize::from);
        if n < 2 || k < 2 || k > n {
            return Err(format!(
                "need 2 <= terms <= quantiles (got {k} terms, {n} quantiles)"
            ));
        }
        let z: Vec<f64> = q
            .iter()
            .map(|&(_, x)| match (lower, upper) {
                (None, None) => Ok(x),
                (Some(l), None) if x > l => Ok((x - l).ln()),
                (None, Some(u)) if x < u => Ok(-(u - x).ln()),
                (Some(l), Some(u)) if x > l && x < u => Ok(((x - l) / (u - x)).ln()),
                _ => Err(format!("quantile value {x} lies outside the bounds")),
            })
            .collect::<Result<_, _>>()?;
        // Least squares via normal equations (k is small).
        let rows: Vec<Vec<f64>> = q
            .iter()
            .map(|&(p, _)| (1..=k).map(|j| basis(j, p)).collect())
            .collect();
        let mut ata = vec![vec![0.0; k]; k];
        let mut atz = vec![0.0; k];
        for (row, zi) in rows.iter().zip(&z) {
            for i in 0..k {
                atz[i] += row[i] * zi;
                for j in 0..k {
                    ata[i][j] += row[i] * row[j];
                }
            }
        }
        let a = solve(ata, atz).ok_or("quantile pairs are degenerate")?;
        let m = Metalog { a, lower, upper };
        // Feasibility: the quantile function must be strictly increasing.
        let mut prev = f64::NEG_INFINITY;
        for i in 1..2000 {
            let x = m.ppf(i as f64 / 2000.0);
            if !(x > prev) {
                return Err("these quantiles give a non-monotonic metalog; use fewer terms or adjust values".into());
            }
            prev = x;
        }
        Ok(m)
    }

    fn m(&self, y: f64) -> f64 {
        self.a
            .iter()
            .enumerate()
            .map(|(i, a)| a * basis(i + 1, y))
            .sum()
    }

    pub fn ppf(&self, y: f64) -> f64 {
        let m = self.m(y);
        match (self.lower, self.upper) {
            (None, None) => m,
            (Some(l), None) => l + m.exp(),
            (None, Some(u)) => u - (-m).exp(),
            (Some(l), Some(u)) => (l + u * m.exp()) / (1.0 + m.exp()),
        }
    }

    pub fn cdf(&self, x: f64) -> f64 {
        let (mut lo, mut hi) = (1e-15, 1.0 - 1e-15);
        if x <= self.ppf(lo) {
            return 0.0;
        }
        if x >= self.ppf(hi) {
            return 1.0;
        }
        for _ in 0..100 {
            let mid = 0.5 * (lo + hi);
            if self.ppf(mid) < x {
                lo = mid
            } else {
                hi = mid
            }
        }
        0.5 * (lo + hi)
    }

    pub fn pdf(&self, x: f64) -> f64 {
        let y = self.cdf(x);
        if y <= 0.0 || y >= 1.0 {
            return 0.0;
        }
        let h = (y.min(1.0 - y) * 1e-4).max(1e-12);
        let dq = (self.ppf(y + h) - self.ppf(y - h)) / (2.0 * h);
        if dq > 0.0 { 1.0 / dq } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reproduces_elicited_quantiles() {
        let q = [(0.1, 20.0), (0.5, 50.0), (0.9, 120.0)];
        for (lower, upper) in [(None, None), (Some(0.0), None), (Some(0.0), Some(500.0))] {
            let m = Metalog::fit(&q, lower, upper, None).unwrap();
            for &(p, x) in &q {
                assert!((m.ppf(p) - x).abs() < 1e-9, "{lower:?} {upper:?} p={p}");
                assert!((m.cdf(x) - p).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn bounds_are_respected() {
        let m = Metalog::fit(
            &[(0.1, 0.02), (0.5, 0.05), (0.9, 0.12)],
            Some(0.0),
            Some(1.0),
            None,
        )
        .unwrap();
        assert!(m.ppf(1e-12) > 0.0 && m.ppf(1.0 - 1e-12) < 1.0);
    }

    #[test]
    fn rejects_infeasible() {
        assert!(Metalog::fit(&[(0.1, 0.0), (0.5, 100.0), (0.9, 101.0)], None, None, None).is_err());
        assert!(Metalog::fit(&[(0.5, 1.0)], None, None, None).is_err());
    }
}
