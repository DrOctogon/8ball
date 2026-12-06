//! Hypothesis tests on observed samples: t-tests, rank tests, one-way ANOVA, Kruskal–Wallis,
//! chi-square independence and correlation tests, with effect sizes and assumption checks, and
//! post-hoc pairwise comparisons (Tukey HSD after ANOVA, Dunn after Kruskal–Wallis).
//!
//! Tests follow `scipy.stats` defaults, including its automatic choice between exact and
//! normal-approximation p-values (see `oracles/gen_stats.py`); t, rank and correlation tests
//! also take scipy's one-sided `alternative`s (`oracles/gen_stats2.py`). Assumption checks are
//! reported, never used to switch tests.

use serde::{Deserialize, Serialize};
use statrs::function::{beta::beta_reg, erf::erfc, erf::erfc_inv, gamma::gamma_ur};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TestError {
    #[error("{0}")]
    TooSmall(String),
    #[error("{0}")]
    Invalid(String),
}

pub(crate) fn too_small(msg: impl Into<String>) -> TestError {
    TestError::TooSmall(msg.into())
}
pub(crate) fn invalid(msg: impl Into<String>) -> TestError {
    TestError::Invalid(msg.into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestKind {
    /// Two independent samples, Welch by default (Student with `equal_var`).
    T,
    PairedT,
    OneSampleT,
    MannWhitney,
    /// Signed-rank test of paired differences, or of one sample against `mu`.
    Wilcoxon,
    Anova,
    Kruskal,
    /// One-way ANOVA with Tukey HSD pairwise comparisons.
    Tukey,
    /// Kruskal–Wallis with Dunn's pairwise comparisons.
    Dunn,
    ChiSquare,
    Pearson,
    Spearman,
    Kendall,
}

/// Alternative hypothesis (scipy's `alternative`): the first sample, the paired difference or
/// the correlation is less or greater than under the null.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Alternative {
    #[default]
    #[serde(alias = "two-sided")]
    TwoSided,
    Less,
    Greater,
}

/// How a rank test's p-value was computed (scipy's `method="auto"` choice).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PValueMethod {
    Exact,
    /// Exact sign-flip permutation distribution (Wilcoxon with ties or zeros, n ≤ 13).
    Permutation,
    /// Normal approximation (with tie correction).
    Asymptotic,
}

/// Result of one test: statistic, degrees of freedom, p-value and effect size.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TestStat {
    pub statistic: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub df: Option<f64>,
    /// Denominator degrees of freedom (F tests).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub df2: Option<f64>,
    pub p_value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<PValueMethod>,
    pub effect_size: f64,
}

fn stat(statistic: f64, df: Option<f64>, p_value: f64, effect_size: f64) -> TestStat {
    TestStat {
        statistic,
        df,
        df2: None,
        p_value: p_value.clamp(0.0, 1.0),
        method: None,
        effect_size,
    }
}

// ---------- distributions (two-sided / upper-tail p-values without 1 − cdf cancellation)

/// Two-sided p-value of Student's t.
pub(crate) fn t_two_sided(t: f64, df: f64) -> f64 {
    beta_reg(df / 2.0, 0.5, df / (df + t * t))
}

/// Upper tail of F(d1, d2).
pub(crate) fn f_sf(f: f64, d1: f64, d2: f64) -> f64 {
    beta_reg(d2 / 2.0, d1 / 2.0, d2 / (d2 + d1 * f))
}

/// Upper tail of chi-square(df).
pub(crate) fn chi2_sf(x: f64, df: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    gamma_ur(df / 2.0, x / 2.0)
}

/// Two-sided p-value of a standard normal z.
pub(crate) fn z_two_sided(z: f64) -> f64 {
    erfc(z.abs() / std::f64::consts::SQRT_2)
}

/// P(Z > z) for a standard normal.
fn z_sf(z: f64) -> f64 {
    0.5 * erfc(z / std::f64::consts::SQRT_2)
}

/// One- or two-sided p-value of a statistic with a symmetric null distribution, from its
/// two-sided p-value.
fn tail(two_sided: f64, statistic: f64, alt: Alternative) -> f64 {
    let toward = match alt {
        Alternative::TwoSided => return two_sided,
        Alternative::Greater => statistic > 0.0,
        Alternative::Less => statistic < 0.0,
    };
    if toward {
        two_sided / 2.0
    } else {
        1.0 - two_sided / 2.0
    }
}

pub(crate) fn ndtri(p: f64) -> f64 {
    -std::f64::consts::SQRT_2 * erfc_inv(2.0 * p)
}

// ---------- helpers

pub(crate) fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len() as f64
}

/// Sample variance (n − 1).
fn var(x: &[f64]) -> f64 {
    let m = mean(x);
    x.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / (x.len() as f64 - 1.0)
}

fn median(x: &[f64]) -> f64 {
    let mut s = x.to_vec();
    s.sort_by(f64::total_cmp);
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        (s[n / 2 - 1] + s[n / 2]) / 2.0
    }
}

/// Average ranks (1-based) and the sizes of tied groups (> 1).
fn ranks(x: &[f64]) -> (Vec<f64>, Vec<usize>) {
    let mut idx: Vec<usize> = (0..x.len()).collect();
    idx.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
    let mut r = vec![0.0; x.len()];
    let mut ties = Vec::new();
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && x[idx[j + 1]] == x[idx[i]] {
            j += 1;
        }
        let avg = (i + j) as f64 / 2.0 + 1.0;
        for &k in &idx[i..=j] {
            r[k] = avg;
        }
        if j > i {
            ties.push(j - i + 1);
        }
        i = j + 1;
    }
    (r, ties)
}

fn tie_term(ties: &[usize]) -> f64 {
    ties.iter()
        .map(|&t| {
            let t = t as f64;
            t * t * t - t
        })
        .sum()
}

fn need(x: &[f64], min: usize, what: &str) -> Result<(), TestError> {
    if x.len() < min {
        return Err(too_small(format!(
            "{what} has {} value(s); this test needs at least {min}",
            x.len()
        )));
    }
    Ok(())
}

fn pooled_sd(x: &[f64], y: &[f64]) -> f64 {
    let (nx, ny) = (x.len() as f64, y.len() as f64);
    (((nx - 1.0) * var(x) + (ny - 1.0) * var(y)) / (nx + ny - 2.0)).sqrt()
}

// ---------- t-tests

/// Independent two-sample t-test: Welch (default) or Student (`equal_var`). Effect: Cohen's d
/// with the pooled standard deviation.
pub fn t_test(
    x: &[f64],
    y: &[f64],
    equal_var: bool,
    alt: Alternative,
) -> Result<TestStat, TestError> {
    need(x, 2, "the first group")?;
    need(y, 2, "the second group")?;
    let (nx, ny) = (x.len() as f64, y.len() as f64);
    let (vx, vy) = (var(x), var(y));
    // Exact constancy: rounding leaves a tiny nonzero variance for e.g. [0.1, 0.1, 0.1].
    if constant(x) && constant(y) {
        return Err(invalid(
            "both groups are constant; the t statistic is undefined",
        ));
    }
    let diff = mean(x) - mean(y);
    let (se, df) = if equal_var {
        let df = nx + ny - 2.0;
        let sp2 = ((nx - 1.0) * vx + (ny - 1.0) * vy) / df;
        ((sp2 * (1.0 / nx + 1.0 / ny)).sqrt(), df)
    } else {
        let (a, b) = (vx / nx, vy / ny);
        (
            (a + b).sqrt(),
            (a + b) * (a + b) / (a * a / (nx - 1.0) + b * b / (ny - 1.0)),
        )
    };
    let t = diff / se;
    Ok(stat(
        t,
        Some(df),
        tail(t_two_sided(t, df), t, alt),
        diff / pooled_sd(x, y),
    ))
}

/// One-sample t-test against `mu`. Effect: Cohen's d = (mean − mu) / sd.
pub fn one_sample_t(x: &[f64], mu: f64, alt: Alternative) -> Result<TestStat, TestError> {
    need(x, 2, "the sample")?;
    let sd = var(x).sqrt();
    if constant(x) {
        return Err(invalid(
            "the sample is constant; the t statistic is undefined",
        ));
    }
    let n = x.len() as f64;
    let d = mean(x) - mu;
    let t = d / (sd / n.sqrt());
    Ok(stat(
        t,
        Some(n - 1.0),
        tail(t_two_sided(t, n - 1.0), t, alt),
        d / sd,
    ))
}

/// Paired t-test (one-sample t on x − y). Effect: Cohen's d_z of the differences.
pub fn paired_t(x: &[f64], y: &[f64], alt: Alternative) -> Result<TestStat, TestError> {
    same_len(x, y)?;
    let d: Vec<f64> = x.iter().zip(y).map(|(a, b)| a - b).collect();
    one_sample_t(&d, 0.0, alt).map_err(|e| match e {
        TestError::TooSmall(_) => too_small("the paired t-test needs at least 2 pairs"),
        TestError::Invalid(_) => {
            invalid("the differences are constant; the t statistic is undefined")
        }
    })
}

fn same_len(x: &[f64], y: &[f64]) -> Result<(), TestError> {
    if x.len() != y.len() {
        return Err(invalid(format!(
            "paired samples differ in length ({} vs {})",
            x.len(),
            y.len()
        )));
    }
    Ok(())
}

// ---------- Mann–Whitney U

/// Mann–Whitney U test. Statistic: U of `x`. Exact when there are no ties and either sample
/// has ≤ 8 values, else normal approximation with tie and continuity corrections. Effect:
/// rank-biserial r = 2U/(n1·n2) − 1 (positive when `x` tends to be larger).
pub fn mann_whitney(x: &[f64], y: &[f64], alt: Alternative) -> Result<TestStat, TestError> {
    need(x, 1, "the first group")?;
    need(y, 1, "the second group")?;
    let (n1, n2) = (x.len() as f64, y.len() as f64);
    let all: Vec<f64> = x.iter().chain(y).copied().collect();
    let (r, ties) = ranks(&all);
    let u1 = r[..x.len()].iter().sum::<f64>() - n1 * (n1 + 1.0) / 2.0;
    let u2 = n1 * n2 - u1;
    let effect = 2.0 * u1 / (n1 * n2) - 1.0;
    // scipy: the upper tail of U1 (greater), U2 (less) or the larger of the two, doubled.
    let (u, factor) = match alt {
        Alternative::Greater => (u1, 1.0),
        Alternative::Less => (u2, 1.0),
        Alternative::TwoSided => (u1.max(u2), 2.0),
    };
    let (p, method) = if (x.len() > 8 && y.len() > 8) || !ties.is_empty() {
        let n = n1 + n2;
        let s = (n1 * n2 / 12.0 * ((n + 1.0) - tie_term(&ties) / (n * (n - 1.0)))).sqrt();
        (
            factor * z_sf((u - n1 * n2 / 2.0 - 0.5) / s),
            PValueMethod::Asymptotic,
        )
    } else {
        // P(U ≥ u) = P(U ≤ n1·n2 − u) by symmetry.
        let k = (n1 * n2 - u) as usize;
        let total = binom(x.len() + y.len(), x.len().min(y.len()));
        let cdf: f64 = mwu_counts(x.len(), y.len(), k).iter().sum::<f64>() / total;
        (factor * cdf, PValueMethod::Exact)
    };
    let mut s = stat(u1, None, p, effect);
    s.method = Some(method);
    Ok(s)
}

fn constant(x: &[f64]) -> bool {
    x.iter().all(|v| *v == x[0])
}

fn sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

fn binom(n: usize, k: usize) -> f64 {
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

/// Number of arrangements with U = 0..=k: coefficients of the Gaussian binomial
/// [n1 + n2 choose n1]_q = Π_{i=1..m} (1 − q^{n+i}) / (1 − q^i), m = min, n = max.
fn mwu_counts(n1: usize, n2: usize, k: usize) -> Vec<f64> {
    let (m, n) = (n1.min(n2), n1.max(n2));
    let mut c = vec![0.0; k + 1];
    c[0] = 1.0;
    for i in 1..=m {
        for j in (n + i..=k).rev() {
            c[j] -= c[j - n - i];
        }
        for j in i..=k {
            c[j] += c[j - i];
        }
    }
    c
}

// ---------- Wilcoxon signed-rank

/// Wilcoxon signed-rank test of differences `d` (zeros dropped, scipy's "wilcox"). Statistic:
/// min(R+, R−) two-sided, R+ one-sided. Exact when n ≤ 50 with no ties and no zeros; exact sign-flip permutation when
/// there are ties or zeros and n ≤ 13; otherwise normal approximation with tie correction (no
/// continuity correction). Effect: matched-pairs rank-biserial r = (R+ − R−)/(R+ + R−).
pub fn wilcoxon(d: &[f64], alt: Alternative) -> Result<TestStat, TestError> {
    let nz: Vec<f64> = d.iter().copied().filter(|v| *v != 0.0).collect();
    if nz.is_empty() {
        return Err(too_small(
            "all differences are zero (or there are none); the signed-rank test needs at least one non-zero difference",
        ));
    }
    let (r, ties) = ranks(&nz.iter().map(|v| v.abs()).collect::<Vec<_>>());
    // fold from +0.0: an empty f64 `sum` is −0.0.
    let rank_sum = |pos: bool| -> f64 {
        nz.iter()
            .zip(&r)
            .filter(|(v, _)| (**v > 0.0) == pos)
            .fold(0.0, |acc, (_, r)| acc + r)
    };
    let (r_plus, r_minus) = (rank_sum(true), rank_sum(false));
    let count = nz.len();
    let effect = (r_plus - r_minus) / (r_plus + r_minus);
    let exact_ok = ties.is_empty() && count == d.len();
    let method = if d.len() > 50 {
        PValueMethod::Asymptotic
    } else if exact_ok {
        PValueMethod::Exact
    } else if d.len() <= 13 {
        PValueMethod::Permutation
    } else {
        PValueMethod::Asymptotic
    };
    // Lower and upper tail probabilities of R+, combined per the alternative.
    let combine = |cdf: f64, sf: f64| match alt {
        Alternative::TwoSided => 2.0 * cdf.min(sf),
        Alternative::Less => cdf,
        Alternative::Greater => sf,
    };
    let p = match method {
        PValueMethod::Asymptotic => {
            let c = count as f64;
            let mn = c * (c + 1.0) * 0.25;
            let se = ((c * (c + 1.0) * (2.0 * c + 1.0) - tie_term(&ties) / 2.0) / 24.0).sqrt();
            let z = (r_plus - mn) / se;
            combine(z_sf(-z), z_sf(z))
        }
        PValueMethod::Exact => {
            // Subset-sum counts of ranks 1..=n; exact in u64 for n ≤ 50 (sum ≤ 2^50).
            let max = count * (count + 1) / 2;
            let mut c = vec![0u64; max + 1];
            c[0] = 1;
            for k in 1..=count {
                for s in (k..=max).rev() {
                    c[s] += c[s - k];
                }
            }
            let total = (1u64 << count) as f64;
            let k = r_plus as usize;
            let cdf = c[..=k].iter().sum::<u64>() as f64 / total;
            let sf = c[k..].iter().sum::<u64>() as f64 / total;
            combine(cdf, sf)
        }
        PValueMethod::Permutation => {
            let gamma = (r_plus * 100.0 * f64::EPSILON).abs();
            let (mut less, mut greater) = (0u32, 0u32);
            for signs in 0u32..(1 << count) {
                let s: f64 = (0..count)
                    .filter(|i| signs >> i & 1 == 1)
                    .map(|i| r[i])
                    .sum();
                less += u32::from(s <= r_plus + gamma);
                greater += u32::from(s >= r_plus - gamma);
            }
            let total = f64::from(1u32 << count);
            combine(f64::from(less) / total, f64::from(greater) / total)
        }
    };
    let statistic = if alt == Alternative::TwoSided {
        r_plus.min(r_minus)
    } else {
        r_plus
    };
    let mut s = stat(statistic, None, p, effect);
    s.method = Some(method);
    Ok(s)
}

// ---------- several groups

fn need_groups(groups: &[&[f64]], min_each: usize) -> Result<(), TestError> {
    if groups.len() < 2 {
        return Err(too_small(format!(
            "found {} group(s); this test compares at least 2",
            groups.len()
        )));
    }
    for (i, g) in groups.iter().enumerate() {
        need(g, min_each, &format!("group {}", i + 1))?;
    }
    Ok(())
}

/// One-way ANOVA. Effect: eta squared = SS_between / SS_total.
pub fn anova(groups: &[&[f64]]) -> Result<TestStat, TestError> {
    need_groups(groups, 2)?;
    let all: Vec<f64> = groups.iter().flat_map(|g| g.iter().copied()).collect();
    let grand = mean(&all);
    let ss_total: f64 = all.iter().map(|v| (v - grand) * (v - grand)).sum();
    let ss_between: f64 = groups
        .iter()
        .map(|g| g.len() as f64 * (mean(g) - grand) * (mean(g) - grand))
        .sum();
    let ss_within = ss_total - ss_between;
    let (k, n) = (groups.len() as f64, all.len() as f64);
    if ss_within <= 0.0 || groups.iter().all(|g| constant(g)) {
        return Err(invalid(
            "every group is constant; the F statistic is undefined",
        ));
    }
    let f = (ss_between / (k - 1.0)) / (ss_within / (n - k));
    let mut s = stat(
        f,
        Some(k - 1.0),
        f_sf(f, k - 1.0, n - k),
        ss_between / ss_total,
    );
    s.df2 = Some(n - k);
    Ok(s)
}

/// Kruskal–Wallis H test (tie-corrected). Effect: eta squared of H = (H − k + 1)/(n − k).
pub fn kruskal(groups: &[&[f64]]) -> Result<TestStat, TestError> {
    need_groups(groups, 1)?;
    let all: Vec<f64> = groups.iter().flat_map(|g| g.iter().copied()).collect();
    let (r, ties) = ranks(&all);
    let n = all.len() as f64;
    let mut start = 0;
    let mut sum = 0.0;
    for g in groups {
        let rs: f64 = r[start..start + g.len()].iter().sum();
        sum += rs * rs / g.len() as f64;
        start += g.len();
    }
    let correction = 1.0 - tie_term(&ties) / (n * n * n - n);
    if correction <= 0.0 {
        return Err(invalid(
            "all values are identical; the H statistic is undefined",
        ));
    }
    let h = (12.0 / (n * (n + 1.0)) * sum - 3.0 * (n + 1.0)) / correction;
    let k = groups.len() as f64;
    if n <= k {
        return Err(too_small(
            "every group has one value; the Kruskal-Wallis test needs more values than groups",
        ));
    }
    Ok(stat(
        h,
        Some(k - 1.0),
        chi2_sf(h, k - 1.0),
        (h - k + 1.0) / (n - k),
    ))
}

// ---------- post-hoc pairwise comparisons

/// Multiple-comparison adjustment for Dunn's test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PAdjust {
    #[default]
    Holm,
    Bonferroni,
}

/// One pair of a post-hoc comparison (`a` before `b` in group order).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PairComparison {
    pub a: String,
    pub b: String,
    /// Mean of `a` − mean of `b` (Tukey) or mean rank of `a` − mean rank of `b` (Dunn).
    pub difference: f64,
    /// Studentized range q = |difference| / SE (Tukey) or signed z (Dunn).
    pub statistic: f64,
    /// Family-wise p-value: Tukey's studentized range, or Dunn's adjusted p.
    pub p_value: f64,
    /// Dunn's p before adjustment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p_unadjusted: Option<f64>,
    /// 95% simultaneous confidence interval for the difference (Tukey).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ci_low: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ci_high: Option<f64>,
    pub significant: bool,
}

fn pairs(samples: &[Sample]) -> impl Iterator<Item = (usize, usize)> + '_ {
    (0..samples.len()).flat_map(move |i| (i + 1..samples.len()).map(move |j| (i, j)))
}

/// Tukey–Kramer HSD on every pair of groups (scipy's `tukey_hsd`, equal variances), with 95%
/// simultaneous intervals.
pub fn tukey_hsd(samples: &[Sample]) -> Result<Vec<PairComparison>, TestError> {
    let groups: Vec<&[f64]> = samples.iter().map(|s| s.values.as_slice()).collect();
    anova(&groups)?;
    let k = groups.len() as f64;
    let n: f64 = groups.iter().map(|g| g.len() as f64).sum();
    let df = n - k;
    let mse = groups
        .iter()
        .map(|g| (g.len() as f64 - 1.0) * var(g))
        .sum::<f64>()
        / df;
    let crit = crate::studentized_range::ppf(1.0 - ALPHA, k, df);
    Ok(pairs(samples)
        .map(|(i, j)| {
            let (a, b) = (groups[i], groups[j]);
            let diff = mean(a) - mean(b);
            let se = (mse / 2.0 * (1.0 / a.len() as f64 + 1.0 / b.len() as f64)).sqrt();
            let q = diff.abs() / se;
            let p = crate::studentized_range::sf(q, k, df);
            PairComparison {
                a: samples[i].name.clone(),
                b: samples[j].name.clone(),
                difference: diff,
                statistic: q,
                p_value: p,
                p_unadjusted: None,
                ci_low: Some(diff - crit * se),
                ci_high: Some(diff + crit * se),
                significant: p < ALPHA,
            }
        })
        .collect())
}

/// Dunn's test on every pair of groups: mean-rank differences with the tie-corrected variance,
/// two-sided normal p-values, adjusted by Holm or Bonferroni.
pub fn dunn(samples: &[Sample], adjust: PAdjust) -> Result<Vec<PairComparison>, TestError> {
    let groups: Vec<&[f64]> = samples.iter().map(|s| s.values.as_slice()).collect();
    kruskal(&groups)?;
    let all: Vec<f64> = groups.iter().flat_map(|g| g.iter().copied()).collect();
    let (r, ties) = ranks(&all);
    let n = all.len() as f64;
    let mut start = 0;
    let mean_ranks: Vec<f64> = groups
        .iter()
        .map(|g| {
            let m = mean(&r[start..start + g.len()]);
            start += g.len();
            m
        })
        .collect();
    let spread = n * (n + 1.0) / 12.0 - tie_term(&ties) / (12.0 * (n - 1.0));
    let mut out: Vec<PairComparison> = pairs(samples)
        .map(|(i, j)| {
            let diff = mean_ranks[i] - mean_ranks[j];
            let z = diff
                / (spread * (1.0 / groups[i].len() as f64 + 1.0 / groups[j].len() as f64)).sqrt();
            let p = z_two_sided(z);
            PairComparison {
                a: samples[i].name.clone(),
                b: samples[j].name.clone(),
                difference: diff,
                statistic: z,
                p_value: p,
                p_unadjusted: Some(p),
                ci_low: None,
                ci_high: None,
                significant: false,
            }
        })
        .collect();
    let m = out.len() as f64;
    match adjust {
        PAdjust::Bonferroni => out
            .iter_mut()
            .for_each(|c| c.p_value = (c.p_value * m).min(1.0)),
        PAdjust::Holm => {
            let mut order: Vec<usize> = (0..out.len()).collect();
            order.sort_by(|&a, &b| out[a].p_value.total_cmp(&out[b].p_value));
            let mut running: f64 = 0.0;
            for (rank, &i) in order.iter().enumerate() {
                running = running.max((out[i].p_value * (m - rank as f64)).min(1.0));
                out[i].p_value = running;
            }
        }
    }
    out.iter_mut()
        .for_each(|c| c.significant = c.p_value < ALPHA);
    Ok(out)
}

// ---------- chi-square independence

/// Expected counts under independence.
pub fn expected_counts(table: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let total: f64 = table.iter().flatten().sum();
    let cols = table.first().map_or(0, Vec::len);
    let col_sums: Vec<f64> = (0..cols)
        .map(|j| table.iter().map(|r| r[j]).sum())
        .collect();
    table
        .iter()
        .map(|r| {
            let rs: f64 = r.iter().sum();
            col_sums.iter().map(|cs| rs * cs / total).collect()
        })
        .collect()
}

/// Chi-square test of independence on a contingency table (Yates correction when df = 1).
/// Effect: Cramér's V from the uncorrected statistic.
pub fn chi_square(table: &[Vec<f64>]) -> Result<TestStat, TestError> {
    let (r, c) = (table.len(), table.first().map_or(0, Vec::len));
    if r < 2 || c < 2 || table.iter().any(|row| row.len() != c) {
        return Err(too_small(format!(
            "the table is {r}×{c}; chi-square needs at least 2 categories in each variable"
        )));
    }
    let expected = expected_counts(table);
    if expected.iter().flatten().any(|e| *e <= 0.0) {
        return Err(invalid("a row or column has no observations"));
    }
    let df = ((r - 1) * (c - 1)) as f64;
    let chi2 = |yates: bool| -> f64 {
        table
            .iter()
            .flatten()
            .zip(expected.iter().flatten())
            .map(|(&o, &e)| {
                let o = if yates {
                    o + (e - o).abs().min(0.5) * sign(e - o)
                } else {
                    o
                };
                (o - e) * (o - e) / e
            })
            .sum()
    };
    let x2 = chi2(df == 1.0);
    let n: f64 = table.iter().flatten().sum();
    let v = (chi2(false) / n / (r.min(c) - 1) as f64).sqrt();
    Ok(stat(x2, Some(df), chi2_sf(x2, df), v))
}

// ---------- correlation tests

fn need_pairs(x: &[f64], y: &[f64]) -> Result<(), TestError> {
    same_len(x, y)?;
    if x.len() < 3 {
        return Err(too_small(format!(
            "{} complete pair(s); correlation tests need at least 3",
            x.len()
        )));
    }
    if x.iter().all(|v| *v == x[0]) || y.iter().all(|v| *v == y[0]) {
        return Err(invalid(
            "a column is constant; the correlation is undefined",
        ));
    }
    Ok(())
}

fn corr(x: &[f64], y: &[f64]) -> f64 {
    let (mx, my) = (mean(x), mean(y));
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (a, b) in x.iter().zip(y) {
        let (dx, dy) = (a - mx, b - my);
        sxy += dx * dy;
        sxx += dx * dx;
        syy += dy * dy;
    }
    (sxy / (sxx.sqrt() * syy.sqrt())).clamp(-1.0, 1.0)
}

/// Pearson correlation test (exact under bivariate normality). Effect: r.
pub fn pearson(x: &[f64], y: &[f64], alt: Alternative) -> Result<TestStat, TestError> {
    need_pairs(x, y)?;
    let r = corr(x, y);
    let n = x.len() as f64;
    // scipy: r ~ Beta(n/2 − 1, n/2 − 1) on [−1, 1] under the null.
    let a = n / 2.0 - 1.0;
    let p = match alt {
        Alternative::TwoSided => 2.0 * beta_reg(a, a, (1.0 - r.abs()) / 2.0),
        Alternative::Greater => beta_reg(a, a, (1.0 - r) / 2.0),
        Alternative::Less => beta_reg(a, a, (1.0 + r) / 2.0),
    };
    Ok(stat(r, Some(n - 2.0), p, r))
}

/// Spearman rank correlation test (t approximation, n − 2 df). Effect: rho.
pub fn spearman(x: &[f64], y: &[f64], alt: Alternative) -> Result<TestStat, TestError> {
    need_pairs(x, y)?;
    let rho = corr(&ranks(x).0, &ranks(y).0);
    let df = x.len() as f64 - 2.0;
    let t = rho * (df / ((rho + 1.0) * (1.0 - rho))).max(0.0).sqrt();
    Ok(stat(rho, Some(df), tail(t_two_sided(t, df), t, alt), rho))
}

/// Largest sample counted pair by pair; above it Knight's O(n log n) algorithm gives the
/// same integer counts.
const KENDALL_PAIRWISE_MAX: usize = 1_000;

/// Concordant and discordant pairs (pairs tied in x or y are neither).
fn concordance(x: &[f64], y: &[f64]) -> (i64, i64) {
    if x.len() > KENDALL_PAIRWISE_MAX && x.iter().chain(y).all(|v| v.is_finite()) {
        concordance_knight(x, y)
    } else {
        concordance_pairwise(x, y)
    }
}

fn concordance_pairwise(x: &[f64], y: &[f64]) -> (i64, i64) {
    let n = x.len();
    let (mut con, mut dis) = (0i64, 0i64);
    for i in 0..n {
        for j in i + 1..n {
            // Signs, not the product: tiny differences would underflow to a false tie.
            let s = sign(x[i] - x[j]) * sign(y[i] - y[j]);
            if s > 0.0 {
                con += 1;
            } else if s < 0.0 {
                dis += 1;
            }
        }
    }
    (con, dis)
}

/// Knight (1966): sort by (x, y), then discordant pairs are the strict inversions of y in that
/// order, counted by merge sort; ties in x, in y and in both give the concordant count
/// (finite values only, so the order is total and −0 equals 0).
fn concordance_knight(x: &[f64], y: &[f64]) -> (i64, i64) {
    let n = x.len();
    let cmp = |a: f64, b: f64| a.partial_cmp(&b).expect("finite values");
    let pairs = |k: usize| (k * k.saturating_sub(1) / 2) as i64;
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_unstable_by(|&i, &j| cmp(x[i], x[j]).then(cmp(y[i], y[j])));
    // Pairs tied in x, and tied in both.
    let (mut x_ties, mut both_ties) = (0, 0);
    let mut i = 0;
    while i < n {
        let j = i + idx[i..].iter().take_while(|&&k| x[k] == x[idx[i]]).count();
        x_ties += pairs(j - i);
        let mut k = i;
        while k < j {
            let l = k + idx[k..j].iter().take_while(|&&m| y[m] == y[idx[k]]).count();
            both_ties += pairs(l - k);
            k = l;
        }
        i = j;
    }
    let (ys, dis) = inversions(idx.iter().map(|&i| y[i]).collect());
    let mut y_ties = 0;
    let mut i = 0;
    while i < n {
        let j = i + ys[i..].iter().take_while(|v| **v == ys[i]).count();
        y_ties += pairs(j - i);
        i = j;
    }
    (pairs(n) - x_ties - y_ties + both_ties - dis, dis)
}

/// Sorts `v` (bottom-up merge sort) and counts pairs i < j with v[i] > v[j]; equal values are
/// not inversions.
fn inversions(mut v: Vec<f64>) -> (Vec<f64>, i64) {
    let n = v.len();
    let mut buf = vec![0.0; n];
    let mut count = 0i64;
    let mut width = 1;
    while width < n {
        for lo in (0..n).step_by(2 * width) {
            let (mid, hi) = ((lo + width).min(n), (lo + 2 * width).min(n));
            let (mut i, mut j, mut k) = (lo, mid, lo);
            while i < mid && j < hi {
                if v[j] < v[i] {
                    buf[k] = v[j];
                    j += 1;
                    count += (mid - i) as i64;
                } else {
                    buf[k] = v[i];
                    i += 1;
                }
                k += 1;
            }
            buf[k..k + mid - i].copy_from_slice(&v[i..mid]);
            k += mid - i;
            buf[k..hi].copy_from_slice(&v[j..hi]);
        }
        std::mem::swap(&mut v, &mut buf);
        width *= 2;
    }
    (v, count)
}

/// Kendall tau-b test. Exact when there are no ties and n ≤ 33 (or at most one discordant /
/// concordant pair), else normal approximation with tie correction. Effect: tau.
pub fn kendall(x: &[f64], y: &[f64], alt: Alternative) -> Result<TestStat, TestError> {
    need_pairs(x, y)?;
    let n = x.len();
    let (con, dis) = concordance(x, y);
    let tie_stats = |v: &[f64]| -> (f64, f64, f64) {
        let (_, ties) = ranks(v);
        ties.iter().fold((0.0, 0.0, 0.0), |(t, a, b), &c| {
            let c = c as f64;
            (
                t + c * (c - 1.0) / 2.0,
                a + c * (c - 1.0) * (c - 2.0),
                b + c * (c - 1.0) * (2.0 * c + 5.0),
            )
        })
    };
    let (xtie, x0, x1) = tie_stats(x);
    let (ytie, y0, y1) = tie_stats(y);
    let tot = (n * (n - 1) / 2) as f64;
    let cmd = (con - dis) as f64;
    let tau = (cmd / (tot - xtie).sqrt() / (tot - ytie).sqrt()).clamp(-1.0, 1.0);
    let no_ties = xtie == 0.0 && ytie == 0.0;
    let (p, method) = if no_ties && (n <= 33 || dis.min(tot as i64 - dis) <= 1) {
        (
            kendall_p_exact(n, tot as i64 - dis, alt),
            PValueMethod::Exact,
        )
    } else {
        let nf = n as f64;
        let m = nf * (nf - 1.0);
        let var = (m * (2.0 * nf + 5.0) - x1 - y1) / 18.0
            + (2.0 * xtie * ytie) / m
            + x0 * y0 / (9.0 * m * (nf - 2.0));
        let z = cmd / var.sqrt();
        (tail(z_two_sided(z), z, alt), PValueMethod::Asymptotic)
    };
    let mut s = stat(tau, None, p, tau);
    s.method = Some(method);
    Ok(s)
}

/// Exact p-value for `c` concordant pairs among n (no ties), as scipy's `_kendall_p_exact`:
/// inversion counts of permutations (Kendall 1970). One-sided: half the two-sided value toward
/// the observed tail, else 1 − half of it plus the probability of exactly `c`.
fn kendall_p_exact(n: usize, c: i64, alt: Alternative) -> f64 {
    let tot = (n * (n - 1) / 2) as i64;
    let in_right_tail = c >= tot - c;
    let c = c.min(tot - c) as usize;
    let fact = |k: usize| (1..=k).fold(1.0, |a, i| a * i as f64);
    // (two-sided p before clipping, P(exactly c))
    let (two_sided, at_c) = if n <= 2 {
        (1.0, 1.0 / n as f64)
    } else if c == 0 {
        let p = if n < 171 { 2.0 / fact(n) } else { 0.0 };
        (p, p / 2.0)
    } else if c == 1 {
        let p = if n < 172 { 2.0 / fact(n - 1) } else { 0.0 };
        (p, (n - 1) as f64 / fact(n))
    } else if 4 * c == n * (n - 1) && alt == Alternative::TwoSided {
        (1.0, 0.0)
    } else {
        let mut new = vec![0.0; c + 1];
        new[0] = 1.0;
        new[1] = 1.0;
        for j in 3..=n {
            for i in 1..=c {
                new[i] += new[i - 1];
            }
            if j <= c {
                for i in (j..=c).rev() {
                    new[i] -= new[i - j];
                }
            }
        }
        (2.0 * new.iter().sum::<f64>() / fact(n), new[c] / fact(n))
    };
    let p = match alt {
        Alternative::TwoSided => two_sided,
        _ if in_right_tail == (alt == Alternative::Greater) => two_sided / 2.0,
        _ => 1.0 - two_sided / 2.0 + at_c,
    };
    p.clamp(0.0, 1.0)
}

// ---------- assumption checks

/// Shapiro–Wilk normality test (Royston 1995, as scipy ≥ 1.16): (W, p). Needs 3 ≤ n.
pub fn shapiro_wilk(x: &[f64]) -> Result<(f64, f64), TestError> {
    need(x, 3, "the sample")?;
    let mut y = x.to_vec();
    y.sort_by(f64::total_cmp);
    let n = y.len();
    let med = y[n / 2];
    y.iter_mut().for_each(|v| *v -= med);
    let w_of = |a: &[f64]| -> f64 {
        let num: f64 = a.iter().zip(&y).map(|(a, y)| a * y).sum();
        let m = mean(&y);
        let den: f64 = y.iter().map(|v| (v - m) * (v - m)).sum();
        num * num / den
    };
    if y[0] == y[n - 1] {
        return Err(invalid(
            "the sample is constant; normality cannot be tested",
        ));
    }
    if n == 3 {
        let c = std::f64::consts::SQRT_2 / 2.0;
        let w = w_of(&[-c, 0.0, c]).clamp(0.75, 1.0);
        let p = 1.0 - 6.0 / std::f64::consts::PI * w.sqrt().acos();
        return Ok((w, p.clamp(0.0, 1.0)));
    }
    let nf = n as f64;
    let m: Vec<f64> = (1..=n)
        .map(|i| ndtri((i as f64 - 3.0 / 8.0) / (nf + 0.25)))
        .collect();
    let u = nf.powf(-0.5);
    let mtm: f64 = m.iter().map(|v| v * v).sum();
    let c = |i: usize| mtm.powf(-0.5) * m[i];
    let (mn, mnm1) = (m[n - 1], m[n - 2]);
    let poly = |c0: f64, k: [f64; 5]| {
        c0 + k[0] * u + k[1] * u.powi(2) + k[2] * u.powi(3) + k[3] * u.powi(4) + k[4] * u.powi(5)
    };
    let an = poly(
        c(n - 1),
        [0.221157, -0.147981, -2.071190, 4.434685, -2.706056],
    );
    let anm1 = poly(
        c(n - 2),
        [0.042981, -0.293762, -1.752461, 5.682633, -3.582633],
    );
    let phi = if n <= 5 {
        (mtm - 2.0 * mn * mn) / (1.0 - 2.0 * an * an)
    } else {
        (mtm - 2.0 * mn * mn - 2.0 * mnm1 * mnm1) / (1.0 - 2.0 * an * an - 2.0 * anm1 * anm1)
    };
    let mut a: Vec<f64> = m.iter().map(|v| phi.powf(-0.5) * v).collect();
    if n > 5 {
        a[n - 2] = anm1;
        a[1] = -anm1;
    }
    a[n - 1] = an;
    a[0] = -an;
    let w = w_of(&a);
    let (mu, sigma, gw) = if n <= 11 {
        let u = nf;
        let gamma = -2.273 + 0.459 * u;
        (
            0.5440 - 0.39978 * u + 0.025054 * u.powi(2) - 0.0006714 * u.powi(3),
            (1.3822 - 0.77857 * u + 0.062767 * u.powi(2) - 0.0020322 * u.powi(3)).exp(),
            -(gamma - (1.0 - w).ln()).ln(),
        )
    } else {
        let u = nf.ln();
        (
            -1.5861 - 0.31082 * u - 0.083751 * u.powi(2) + 0.0038915 * u.powi(3),
            (-0.4803 - 0.082676 * u + 0.0030302 * u.powi(2)).exp(),
            (1.0 - w).ln(),
        )
    };
    let z = (gw - mu) / sigma;
    Ok((w, 0.5 * erfc(z / std::f64::consts::SQRT_2)))
}

/// Levene's test for equal variances, centred on group medians (Brown–Forsythe, scipy's
/// default): (W, p) with df (k − 1, n − k).
pub fn levene(groups: &[&[f64]]) -> Result<(f64, f64), TestError> {
    need_groups(groups, 2)?;
    let z: Vec<Vec<f64>> = groups
        .iter()
        .map(|g| {
            let m = median(g);
            g.iter().map(|v| (v - m).abs()).collect()
        })
        .collect();
    let all: Vec<f64> = z.iter().flatten().copied().collect();
    let (k, n) = (groups.len() as f64, all.len() as f64);
    let grand = mean(&all);
    let between: f64 = z
        .iter()
        .map(|g| g.len() as f64 * (mean(g) - grand).powi(2))
        .sum();
    let within: f64 = z
        .iter()
        .map(|g| {
            let m = mean(g);
            g.iter().map(|v| (v - m).powi(2)).sum::<f64>()
        })
        .sum();
    if within == 0.0 {
        return Err(invalid(
            "no spread around the group medians; Levene's test is undefined",
        ));
    }
    let w = (n - k) / (k - 1.0) * between / within;
    Ok((w, f_sf(w, k - 1.0, n - k)))
}

// ---------- reports

/// A named numeric sample: a group, or a column of row-aligned pairs.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub name: String,
    pub values: Vec<f64>,
}

/// Input to [`run`].
#[derive(Debug, Clone, PartialEq)]
pub enum TestData {
    /// Independent groups (t, Mann–Whitney, ANOVA, Kruskal–Wallis), two row-aligned columns
    /// (paired tests, correlations) or one sample (one-sample t, one-sample Wilcoxon).
    Samples(Vec<Sample>),
    /// Two row-aligned categorical columns (chi-square): (name, values) each.
    Categories([(String, Vec<String>); 2]),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TestOptions {
    /// Hypothesised mean (one-sample t) or location (one-sample Wilcoxon).
    pub mu: f64,
    /// Student's pooled-variance t-test instead of Welch's.
    pub equal_var: bool,
    /// Adjustment of Dunn's pairwise p-values.
    pub p_adjust: PAdjust,
    /// One-sided tests (t-tests, Mann–Whitney, Wilcoxon, correlations).
    pub alternative: Alternative,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SampleSummary {
    pub name: String,
    pub n: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mean: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub median: Option<f64>,
}

/// An assumption check, reported for information only.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Check {
    /// `normality`, `equal_variances` or `expected_counts`.
    pub check: &'static str,
    pub method: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample: Option<String>,
    pub statistic: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p_value: Option<f64>,
    pub passed: bool,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Contingency {
    pub rows: Vec<String>,
    pub columns: Vec<String>,
    pub counts: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TestReport {
    pub kind: TestKind,
    /// Full test name, e.g. "Welch two-sample t-test".
    pub test: &'static str,
    pub statistic_name: &'static str,
    pub alternative: Alternative,
    #[serde(flatten)]
    pub result: TestStat,
    pub effect_size_name: &'static str,
    /// Conventional label: negligible, small, medium or large.
    pub effect_magnitude: &'static str,
    pub samples: Vec<SampleSummary>,
    /// Rows dropped for a missing or non-numeric value (set by the data layer).
    pub missing: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<Contingency>,
    /// Post-hoc comparisons of every pair of groups (Tukey, Dunn).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pairwise: Option<Vec<PairComparison>>,
    pub checks: Vec<Check>,
    /// Plain-language reading at the 5% level.
    pub interpretation: String,
}

pub(crate) const ALPHA: f64 = 0.05;

fn summary(s: &Sample) -> SampleSummary {
    let n = s.values.len();
    SampleSummary {
        name: s.name.clone(),
        n,
        mean: (n > 0).then(|| mean(&s.values)),
        sd: (n > 1).then(|| var(&s.values).sqrt()),
        median: (n > 0).then(|| median(&s.values)),
    }
}

fn normality(name: &str, x: &[f64]) -> Option<Check> {
    // shortcut: skipped outside 3..=5000 values (scipy's p-value is unreliable above 5000).
    if !(3..=5000).contains(&x.len()) {
        return None;
    }
    let (w, p) = shapiro_wilk(x).ok()?;
    let passed = p >= ALPHA;
    Some(Check {
        check: "normality",
        method: "Shapiro-Wilk",
        sample: Some(name.to_string()),
        statistic: w,
        p_value: Some(p),
        passed,
        message: if passed {
            format!(
                "'{name}' is consistent with a normal distribution (p = {})",
                fmt_p(p)
            )
        } else {
            format!(
                "'{name}' departs from normality (p = {}); with small samples consider a rank-based test",
                fmt_p(p)
            )
        },
    })
}

fn equal_variances(samples: &[Sample], equal_var_assumed: bool) -> Option<Check> {
    let groups: Vec<&[f64]> = samples.iter().map(|s| s.values.as_slice()).collect();
    let (w, p) = levene(&groups).ok()?;
    let passed = p >= ALPHA;
    Some(Check {
        check: "equal_variances",
        method: "Levene (median)",
        sample: None,
        statistic: w,
        p_value: Some(p),
        passed,
        message: match (passed, equal_var_assumed) {
            (true, _) => format!("variances look similar (p = {})", fmt_p(p)),
            (false, true) => format!(
                "variances differ (p = {}); this test assumes they are equal — Welch's t-test (the default) does not",
                fmt_p(p)
            ),
            (false, false) => format!(
                "variances differ (p = {}); Welch's t-test allows for this",
                fmt_p(p)
            ),
        },
    })
}

pub(crate) fn fmt_p(p: f64) -> String {
    if p < 1e-4 {
        format!("{p:.2e}")
    } else {
        format!("{p:.4}")
    }
}

fn magnitude(effect_name: &str, v: f64) -> &'static str {
    let a = v.abs();
    let [s, m, l] = match effect_name {
        "cohens_d" => [0.2, 0.5, 0.8],
        "eta_squared" => [0.01, 0.06, 0.14],
        _ => [0.1, 0.3, 0.5],
    };
    if a >= l {
        "large"
    } else if a >= m {
        "medium"
    } else if a >= s {
        "small"
    } else {
        "negligible"
    }
}

fn two_numeric(kind: TestKind, s: &[Sample]) -> Result<(&Sample, &Sample), TestError> {
    match s {
        [a, b] => Ok((a, b)),
        _ => Err(invalid(format!(
            "{kind:?} needs exactly two samples, got {}",
            s.len()
        ))),
    }
}

/// Run a test and assemble a report with sample summaries, assumption checks and a reading.
pub fn run(kind: TestKind, data: &TestData, opts: TestOptions) -> Result<TestReport, TestError> {
    use TestKind as K;
    if opts.alternative != Alternative::TwoSided
        && matches!(
            kind,
            K::Anova | K::Kruskal | K::Tukey | K::Dunn | K::ChiSquare
        )
    {
        return Err(invalid(
            "one-sided alternatives apply to t-tests, Mann-Whitney, Wilcoxon and correlation tests",
        ));
    }
    let alt = opts.alternative;
    let samples = match (kind, data) {
        (K::ChiSquare, TestData::Categories(cols)) => return chi_square_report(cols),
        (K::ChiSquare, _) => return Err(invalid("chi_square needs two categorical columns")),
        (_, TestData::Categories(_)) => {
            return Err(invalid(format!("{kind:?} needs numeric samples")));
        }
        (_, TestData::Samples(s)) => s,
    };
    // Name the offending group in size errors; the test functions only see slices.
    let min_each = match kind {
        K::T | K::Anova | K::Tukey => 2,
        K::MannWhitney | K::Kruskal | K::Dunn => 1,
        _ => 0,
    };
    for s in samples {
        need(&s.values, min_each, &format!("group '{}'", s.name))?;
    }
    let vals = |i: usize| samples[i].values.as_slice();
    let mut checks = Vec::new();
    let mut pairwise = None;
    let (test, statistic_name, effect_name, result) = match kind {
        K::T => {
            let (a, b) = two_numeric(kind, samples)?;
            checks.extend(normality(&a.name, &a.values));
            checks.extend(normality(&b.name, &b.values));
            let r = t_test(&a.values, &b.values, opts.equal_var, alt)?;
            checks.extend(equal_variances(samples, opts.equal_var));
            let test = if opts.equal_var {
                "Student two-sample t-test (equal variances)"
            } else {
                "Welch two-sample t-test"
            };
            (test, "t", "cohens_d", r)
        }
        K::PairedT => {
            let (a, b) = two_numeric(kind, samples)?;
            let r = paired_t(&a.values, &b.values, alt)?;
            let d: Vec<f64> = a.values.iter().zip(&b.values).map(|(x, y)| x - y).collect();
            checks.extend(normality(&format!("{} − {}", a.name, b.name), &d));
            ("paired t-test", "t", "cohens_d", r)
        }
        K::OneSampleT => {
            let [a] = samples.as_slice() else {
                return Err(invalid("one_sample_t needs exactly one sample"));
            };
            let r = one_sample_t(&a.values, opts.mu, alt)?;
            checks.extend(normality(&a.name, &a.values));
            ("one-sample t-test", "t", "cohens_d", r)
        }
        K::MannWhitney => {
            let (a, b) = two_numeric(kind, samples)?;
            let r = mann_whitney(&a.values, &b.values, alt)?;
            ("Mann-Whitney U test", "U", "rank_biserial", r)
        }
        K::Wilcoxon => {
            let d: Vec<f64> = match samples.as_slice() {
                [a] => a.values.iter().map(|v| v - opts.mu).collect(),
                [a, b] => {
                    same_len(&a.values, &b.values)?;
                    a.values.iter().zip(&b.values).map(|(x, y)| x - y).collect()
                }
                _ => return Err(invalid("wilcoxon needs one sample or two paired columns")),
            };
            (
                "Wilcoxon signed-rank test",
                "W",
                "rank_biserial",
                wilcoxon(&d, alt)?,
            )
        }
        K::Anova | K::Tukey => {
            let groups: Vec<&[f64]> = (0..samples.len()).map(vals).collect();
            let r = anova(&groups)?;
            for s in samples {
                checks.extend(normality(&s.name, &s.values));
            }
            checks.extend(equal_variances(samples, true));
            if kind == K::Tukey {
                pairwise = Some(tukey_hsd(samples)?);
                ("one-way ANOVA with Tukey HSD", "F", "eta_squared", r)
            } else {
                ("one-way ANOVA", "F", "eta_squared", r)
            }
        }
        K::Kruskal => {
            let groups: Vec<&[f64]> = (0..samples.len()).map(vals).collect();
            let r = kruskal(&groups)?;
            ("Kruskal-Wallis H test", "H", "eta_squared", r)
        }
        K::Dunn => {
            let groups: Vec<&[f64]> = (0..samples.len()).map(vals).collect();
            let r = kruskal(&groups)?;
            pairwise = Some(dunn(samples, opts.p_adjust)?);
            let test = match opts.p_adjust {
                PAdjust::Holm => "Kruskal-Wallis H test with Dunn's test (Holm)",
                PAdjust::Bonferroni => "Kruskal-Wallis H test with Dunn's test (Bonferroni)",
            };
            (test, "H", "eta_squared", r)
        }
        K::Pearson | K::Spearman | K::Kendall => {
            let (a, b) = two_numeric(kind, samples)?;
            match kind {
                K::Pearson => {
                    let r = pearson(&a.values, &b.values, alt)?;
                    checks.extend(normality(&a.name, &a.values));
                    checks.extend(normality(&b.name, &b.values));
                    ("Pearson correlation test", "r", "r", r)
                }
                K::Spearman => (
                    "Spearman rank correlation test",
                    "rho",
                    "rho",
                    spearman(&a.values, &b.values, alt)?,
                ),
                _ => (
                    "Kendall tau-b correlation test",
                    "tau",
                    "tau",
                    kendall(&a.values, &b.values, alt)?,
                ),
            }
        }
        K::ChiSquare => unreachable!("handled above"),
    };
    let summaries: Vec<SampleSummary> = samples.iter().map(summary).collect();
    let mut interpretation = interpret(kind, opts, &summaries, &result, effect_name);
    if let Some(p) = &pairwise {
        interpretation += &pairwise_reading(kind, p);
    }
    Ok(TestReport {
        kind,
        test,
        statistic_name,
        alternative: alt,
        effect_magnitude: magnitude(effect_name, result.effect_size),
        result,
        effect_size_name: effect_name,
        samples: summaries,
        missing: 0,
        table: None,
        pairwise,
        checks,
        interpretation,
    })
}

fn pairwise_reading(kind: TestKind, pairs: &[PairComparison]) -> String {
    let method = if kind == TestKind::Tukey {
        "Tukey HSD"
    } else {
        "Dunn's test"
    };
    let differ: Vec<String> = pairs
        .iter()
        .filter(|c| c.significant)
        .map(|c| format!("'{}' vs '{}' (p = {})", c.a, c.b, fmt_p(c.p_value)))
        .collect();
    if differ.is_empty() {
        format!(" {method}: no pair of groups differs at the 5% family-wise level.")
    } else {
        format!(
            " {method}: {} of {} pairs differ at the 5% family-wise level: {}.",
            differ.len(),
            pairs.len(),
            differ.join(", ")
        )
    }
}

fn chi_square_report(cols: &[(String, Vec<String>); 2]) -> Result<TestReport, TestError> {
    let [(an, a), (bn, b)] = cols;
    if a.len() != b.len() {
        return Err(invalid("the categorical columns differ in length"));
    }
    let levels = |v: &[String]| {
        let mut out: Vec<String> = Vec::new();
        for x in v {
            if !out.contains(x) {
                out.push(x.clone());
            }
        }
        out
    };
    let (rows, columns) = (levels(a), levels(b));
    let mut counts = vec![vec![0.0; columns.len()]; rows.len()];
    for (x, y) in a.iter().zip(b) {
        let i = rows.iter().position(|r| r == x).expect("level");
        let j = columns.iter().position(|c| c == y).expect("level");
        counts[i][j] += 1.0;
    }
    let result = chi_square(&counts).map_err(|e| match e {
        TestError::TooSmall(_) => too_small(format!(
            "'{an}' has {} and '{bn}' has {} categor(ies); chi-square needs at least 2 in each",
            rows.len(),
            columns.len()
        )),
        e => e,
    })?;
    let expected = expected_counts(&counts);
    let min_e = expected
        .iter()
        .flatten()
        .copied()
        .fold(f64::INFINITY, f64::min);
    let low = expected.iter().flatten().filter(|e| **e < 5.0).count();
    let checks = vec![Check {
        check: "expected_counts",
        method: "expected count ≥ 5 in every cell",
        sample: None,
        statistic: min_e,
        p_value: None,
        passed: low == 0,
        message: if low == 0 {
            format!("all expected counts are at least 5 (smallest {min_e:.2})")
        } else {
            format!(
                "{low} of {} cells have an expected count below 5 (smallest {min_e:.2}); the p-value may be inaccurate",
                expected.len() * columns.len()
            )
        },
    }];
    let n = a.len();
    let samples = vec![
        SampleSummary {
            name: an.clone(),
            n,
            mean: None,
            sd: None,
            median: None,
        },
        SampleSummary {
            name: bn.clone(),
            n,
            mean: None,
            sd: None,
            median: None,
        },
    ];
    let interpretation = interpret(
        TestKind::ChiSquare,
        TestOptions::default(),
        &samples,
        &result,
        "cramers_v",
    );
    Ok(TestReport {
        kind: TestKind::ChiSquare,
        test: "chi-square test of independence",
        statistic_name: "chi2",
        alternative: Alternative::TwoSided,
        effect_size_name: "cramers_v",
        effect_magnitude: magnitude("cramers_v", result.effect_size),
        result,
        samples,
        missing: 0,
        pairwise: None,
        table: Some(Contingency {
            rows,
            columns,
            counts,
        }),
        checks,
        interpretation,
    })
}

fn interpret(
    kind: TestKind,
    opts: TestOptions,
    s: &[SampleSummary],
    r: &TestStat,
    effect_name: &str,
) -> String {
    use TestKind as K;
    let sig = r.p_value < ALPHA;
    let p = fmt_p(r.p_value);
    let verdict = if sig {
        format!("statistically significant at the 5% level (p = {p})")
    } else {
        format!("not statistically significant at the 5% level (p = {p})")
    };
    let effect = format!(
        "{} = {:.3} ({})",
        match effect_name {
            "cohens_d" => "Cohen's d",
            "rank_biserial" => "rank-biserial r",
            "eta_squared" => "eta squared",
            "cramers_v" => "Cramér's V",
            other => other,
        },
        r.effect_size,
        magnitude(effect_name, r.effect_size)
    );
    let m = |i: usize| s[i].mean.unwrap_or(f64::NAN);
    let md = |i: usize| s[i].median.unwrap_or(f64::NAN);
    let names = || {
        s.iter()
            .map(|x| format!("'{}'", x.name))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let reading = match kind {
        K::T => format!(
            "The mean of '{}' ({:.4}) vs '{}' ({:.4}): the difference is {verdict}. {effect}.",
            s[0].name,
            m(0),
            s[1].name,
            m(1)
        ),
        K::PairedT => format!(
            "The mean difference '{}' − '{}' ({:.4}) is {verdict}. {effect}.",
            s[0].name,
            s[1].name,
            m(0) - m(1)
        ),
        K::OneSampleT => format!(
            "The mean of '{}' ({:.4}) vs {}: the difference is {verdict}. {effect}.",
            s[0].name,
            m(0),
            opts.mu
        ),
        K::MannWhitney => format!(
            "Values in '{}' (median {:.4}) vs '{}' (median {:.4}): the shift is {verdict}. {effect}.",
            s[0].name,
            md(0),
            s[1].name,
            md(1)
        ),
        K::Wilcoxon => {
            let what = if s.len() == 2 {
                format!("the paired differences '{}' − '{}'", s[0].name, s[1].name)
            } else {
                format!("'{}' against {}", s[0].name, opts.mu)
            };
            format!("The signed-rank shift of {what} is {verdict}. {effect}.")
        }
        K::Anova | K::Tukey => format!(
            "The difference between the means of {} is {verdict}. {effect}.",
            names()
        ),
        K::Kruskal | K::Dunn => format!(
            "The difference between the distributions of {} is {verdict}. {effect}.",
            names()
        ),
        K::ChiSquare => format!(
            "The association between '{}' and '{}' is {verdict}. {effect}.",
            s[0].name, s[1].name
        ),
        K::Pearson | K::Spearman | K::Kendall => {
            let dir = if r.statistic >= 0.0 {
                "positive"
            } else {
                "negative"
            };
            format!(
                "'{}' and '{}' show a {} {dir} association ({} = {:.3}), {verdict}.",
                s[0].name,
                s[1].name,
                magnitude(effect_name, r.effect_size),
                effect_name,
                r.statistic
            )
        }
    };
    let side = match opts.alternative {
        Alternative::TwoSided => return reading,
        Alternative::Greater => "greater",
        Alternative::Less => "less",
    };
    let h1 = match kind {
        K::T => format!(
            "the mean of '{}' is {side} than that of '{}'",
            s[0].name, s[1].name
        ),
        K::PairedT => format!(
            "the mean difference '{}' − '{}' is {side} than 0",
            s[0].name, s[1].name
        ),
        K::OneSampleT => format!("the mean of '{}' is {side} than {}", s[0].name, opts.mu),
        K::MannWhitney => format!(
            "values in '{}' tend to be {side} than in '{}'",
            s[0].name, s[1].name
        ),
        K::Wilcoxon if s.len() == 2 => format!(
            "the differences '{}' − '{}' tend to be {side} than 0",
            s[0].name, s[1].name
        ),
        K::Wilcoxon => format!("'{}' tends to be {side} than {}", s[0].name, opts.mu),
        _ if opts.alternative == Alternative::Greater => "the association is positive".into(),
        _ => "the association is negative".into(),
    };
    format!("{reading} One-sided test: the alternative is that {h1}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic integers with many ties, −0/0 and duplicate (x, y) points.
    fn sample(n: usize, levels: u64, seed: u64) -> (Vec<f64>, Vec<f64>) {
        let mut state = seed;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            state >> 33
        };
        (0..n)
            .map(|_| {
                let a = (next() % levels) as f64;
                let b = if next() % 3 == 0 {
                    -a
                } else {
                    a + (next() % 4) as f64
                };
                (if a == 0.0 { -0.0 } else { a }, b)
            })
            .unzip()
    }

    #[test]
    fn knight_counts_equal_pairwise_counts() {
        for (n, levels, seed) in [
            (3, 2, 1),
            (40, 1_000_000, 2),
            (200, 5, 3),
            (1_001, 30, 4),
            (2_500, 1_000_000, 5),
            (3_000, 7, 6),
        ] {
            let (x, y) = sample(n, levels, seed);
            assert_eq!(
                concordance_knight(&x, &y),
                concordance_pairwise(&x, &y),
                "n {n}"
            );
            // Constant x: every pair is tied.
            let flat = vec![1.0; n];
            assert_eq!(concordance_knight(&flat, &y), (0, 0));
        }
        assert_eq!(
            inversions(vec![3.0, 1.0, 2.0, 1.0]),
            (vec![1.0, 1.0, 2.0, 3.0], 4)
        );
    }
}
