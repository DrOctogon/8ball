#![allow(clippy::needless_range_loop)] // index form mirrors the matrix math
//! Small dense linear algebra for correlation matrices (k is the number of correlated assumptions).

pub type Mat = Vec<Vec<f64>>;

pub fn identity(k: usize) -> Mat {
    (0..k)
        .map(|i| (0..k).map(|j| f64::from(u8::from(i == j))).collect())
        .collect()
}

/// Lower-triangular Cholesky factor, or `None` if not positive definite.
pub fn cholesky(a: &Mat) -> Option<Mat> {
    let k = a.len();
    let mut l = vec![vec![0.0; k]; k];
    for i in 0..k {
        for j in 0..=i {
            let s: f64 = (0..j).map(|p| l[i][p] * l[j][p]).sum();
            if i == j {
                let d = a[i][i] - s;
                if !(d > 1e-12) {
                    return None;
                }
                l[i][j] = d.sqrt();
            } else {
                l[i][j] = (a[i][j] - s) / l[j][j];
            }
        }
    }
    Some(l)
}

/// Symmetric eigen-decomposition by cyclic Jacobi rotations: (eigenvalues, eigenvectors as columns).
pub fn jacobi_eigen(a: &Mat) -> (Vec<f64>, Mat) {
    let k = a.len();
    let mut a = a.clone();
    let mut v = identity(k);
    for _sweep in 0..100 {
        let off: f64 = (0..k)
            .flat_map(|i| (0..k).filter(move |&j| j != i).map(move |j| (i, j)))
            .map(|(i, j)| a[i][j] * a[i][j])
            .sum();
        if off < 1e-22 {
            break;
        }
        for p in 0..k {
            for q in p + 1..k {
                if a[p][q].abs() < 1e-300 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for r in 0..k {
                    let (arp, arq) = (a[r][p], a[r][q]);
                    a[r][p] = c * arp - s * arq;
                    a[r][q] = s * arp + c * arq;
                }
                for r in 0..k {
                    let (apr, aqr) = (a[p][r], a[q][r]);
                    a[p][r] = c * apr - s * aqr;
                    a[q][r] = s * apr + c * aqr;
                }
                for r in 0..k {
                    let (vrp, vrq) = (v[r][p], v[r][q]);
                    v[r][p] = c * vrp - s * vrq;
                    v[r][q] = s * vrp + c * vrq;
                }
            }
        }
    }
    ((0..k).map(|i| a[i][i]).collect(), v)
}

/// Nearest valid correlation matrix by eigenvalue clipping and unit-diagonal rescaling.
/// Returns the matrix unchanged when it is already positive definite.
pub fn repair_correlation(a: &Mat) -> (Mat, bool) {
    if cholesky(a).is_some() {
        return (a.clone(), false);
    }
    let k = a.len();
    let (vals, vecs) = jacobi_eigen(a);
    let clipped: Vec<f64> = vals.iter().map(|&l| l.max(1e-6)).collect();
    let mut b = vec![vec![0.0; k]; k];
    for i in 0..k {
        for j in 0..k {
            b[i][j] = (0..k).map(|p| vecs[i][p] * clipped[p] * vecs[j][p]).sum();
        }
    }
    let d: Vec<f64> = (0..k).map(|i| b[i][i].sqrt()).collect();
    for i in 0..k {
        for j in 0..k {
            b[i][j] /= d[i] * d[j];
        }
    }
    (b, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cholesky_reconstructs() {
        let a = vec![
            vec![1.0, 0.5, 0.2],
            vec![0.5, 1.0, 0.3],
            vec![0.2, 0.3, 1.0],
        ];
        let l = cholesky(&a).unwrap();
        for i in 0..3 {
            for j in 0..3 {
                let s: f64 = (0..3).map(|p| l[i][p] * l[j][p]).sum();
                assert!((s - a[i][j]).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn repairs_inconsistent_correlations() {
        // a~b and b~c strongly positive but a~c strongly negative: not PSD.
        let a = vec![
            vec![1.0, 0.9, -0.9],
            vec![0.9, 1.0, 0.9],
            vec![-0.9, 0.9, 1.0],
        ];
        assert!(cholesky(&a).is_none());
        let (b, changed) = repair_correlation(&a);
        assert!(changed && cholesky(&b).is_some());
        for (i, row) in b.iter().enumerate() {
            assert!((row[i] - 1.0).abs() < 1e-9);
        }
    }
}
