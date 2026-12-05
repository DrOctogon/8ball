//! Numeric distributions behind a single inverse-CDF interface.
//!
//! Every distribution is sampled by `ppf(u)` (inverse CDF), which makes Latin hypercube,
//! Sobol and copula sampling uniform across types. Truncation is generic:
//! `ppf_t(u) = ppf(F(a) + u·(F(b) − F(a)))`.

use eightball_model::{Bandwidth, BandwidthRule, Bounds, CustomEntry, Distribution, Param};
use statrs::distribution::{
    Beta, Binomial, Continuous, ContinuousCDF, Discrete, Gamma, Geometric, Hypergeometric,
    LogNormal, NegativeBinomial, Normal, Poisson, StudentsT, Triangular, Weibull,
};
use statrs::function::gamma::gamma as gamma_fn;
use statrs::statistics::Distribution as _;

use crate::metalog::Metalog;

const EULER_GAMMA: f64 = 0.577_215_664_901_532_9;
/// Discrete tables stop once the remaining tail mass is below this.
const TABLE_TAIL: f64 = 1e-15;
/// Hard cap on discrete table length.
const TABLE_MAX: usize = 1 << 22;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum DistError {
    #[error("{kind}: parameter '{field}' is an expression; resolve it before building")]
    Unresolved {
        kind: &'static str,
        field: &'static str,
    },
    #[error("{kind}: invalid parameters: {message}")]
    Invalid { kind: &'static str, message: String },
    #[error("truncation [{min}, {max}] has zero probability")]
    EmptyTruncation { min: f64, max: f64 },
}

/// A probability distribution with numeric parameters.
#[derive(Debug, Clone)]
pub struct Dist {
    kind: &'static str,
    shape: Shape,
    /// Truncation as CDF bounds `(F(a), F(b))` plus `(a, b)`.
    trunc: Option<Trunc>,
}

#[derive(Debug, Clone, Copy)]
struct Trunc {
    lo: f64,
    hi: f64,
    f_lo: f64,
    f_hi: f64,
}

#[derive(Debug, Clone)]
enum Shape {
    Normal(Normal),
    Triangular(Triangular, [f64; 3]),
    Uniform {
        a: f64,
        b: f64,
    },
    LogNormal(LogNormal, f64, f64),
    /// Standard beta on [0, 1], then `loc + scale·x`.
    Beta(Beta, f64, f64),
    Gamma(Gamma, f64),
    Weibull(Weibull, f64),
    Exponential {
        rate: f64,
    },
    Logistic {
        mean: f64,
        scale: f64,
    },
    StudentT(StudentsT),
    Pareto {
        location: f64,
        shape: f64,
    },
    MaxExtreme {
        mode: f64,
        scale: f64,
    },
    MinExtreme {
        mode: f64,
        scale: f64,
    },
    JohnsonSu {
        gamma: f64,
        delta: f64,
        xi: f64,
        lambda: f64,
    },
    Kde(Box<Kde>),
    Mixture(Box<Mixture>),
    Metalog(Box<Metalog>),
    Discrete(Box<DiscreteTable>),
    Custom(Box<Custom>),
}

/// Exact discrete distribution as a cumulative table over consecutive integers.
#[derive(Debug, Clone)]
struct DiscreteTable {
    start: i64,
    pmf: Vec<f64>,
    cdf: Vec<f64>,
}

impl DiscreteTable {
    fn build(
        kind: &'static str,
        start: i64,
        end: Option<i64>,
        pmf: impl Fn(i64) -> f64,
    ) -> Result<Self, DistError> {
        let mut p = Vec::new();
        let mut c = Vec::new();
        let mut acc = 0.0;
        let mut k = start;
        loop {
            let v = pmf(k);
            acc += v;
            p.push(v);
            c.push(acc);
            // Unbounded support: stop when the remaining mass is negligible, or when the
            // pmf is decreasing and tiny (summation rounding can keep `acc` just below 1).
            let decreasing = p.len() > 1 && v < p[p.len() - 2];
            if end.is_some_and(|e| k >= e)
                || (end.is_none() && (acc >= 1.0 - TABLE_TAIL || (decreasing && v < 1e-18)))
            {
                break;
            }
            if p.len() >= TABLE_MAX {
                return Err(DistError::Invalid {
                    kind,
                    message: format!("support too large (> {TABLE_MAX} values)"),
                });
            }
            k += 1;
        }
        // Normalize away rounding so the last entry is exactly 1.
        if acc > 0.0 {
            for v in &mut c {
                *v /= acc;
            }
        }
        Ok(DiscreteTable {
            start,
            pmf: p,
            cdf: c,
        })
    }

    fn ppf(&self, u: f64) -> f64 {
        let i = self.cdf.partition_point(|&c| c < u).min(self.cdf.len() - 1);
        (self.start + i as i64) as f64
    }

    fn cdf(&self, x: f64) -> f64 {
        let k = x.floor() as i64 - self.start;
        if k < 0 {
            0.0
        } else {
            self.cdf.get(k as usize).copied().unwrap_or(1.0)
        }
    }

    fn pmf(&self, x: f64) -> f64 {
        if x.fract() != 0.0 {
            return 0.0;
        }
        let k = x as i64 - self.start;
        if k < 0 {
            0.0
        } else {
            self.pmf.get(k as usize).copied().unwrap_or(0.0)
        }
    }

    fn moments(&self) -> (f64, f64) {
        let (mut m, mut m2) = (0.0, 0.0);
        let total: f64 = self.pmf.iter().sum();
        for (i, &p) in self.pmf.iter().enumerate() {
            let x = (self.start + i as i64) as f64;
            m += p * x;
            m2 += p * x * x;
        }
        let m = m / total;
        (m, m2 / total - m * m)
    }
}

/// Gaussian kernel density: an equal-weight mixture of normals with sd `h` at each point.
#[derive(Debug, Clone)]
struct Kde {
    /// Ascending, so points whose kernel is exactly 0 or 1 at `x` can be skipped.
    points: Vec<f64>,
    h: f64,
}

/// |z| beyond which a standard normal density underflows to 0 (and the cdf rounds to 0 below).
const KERNEL_REACH: f64 = 40.0;
/// z beyond which the standard normal cdf rounds to exactly 1.
const CDF_ONE: f64 = 9.0;

impl Kde {
    fn new(values: &[f64], bandwidth: Bandwidth) -> Result<Self, String> {
        if values.len() < 2 || values.iter().any(|v| !v.is_finite()) {
            return Err("needs at least 2 finite values".into());
        }
        let mut points = values.to_vec();
        points.sort_by(f64::total_cmp);
        let n = points.len() as f64;
        let h = match bandwidth {
            Bandwidth::Width(w) => w,
            Bandwidth::Rule(rule) => {
                let mean = points.iter().sum::<f64>() / n;
                let sd =
                    (points.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
                let factor = match rule {
                    BandwidthRule::Scott => n.powf(-0.2),
                    BandwidthRule::Silverman => (n * 3.0 / 4.0).powf(-0.2),
                };
                factor * sd
            }
        };
        if !(h > 0.0 && h.is_finite()) {
            return Err(format!("bandwidth must be > 0 (got {h})"));
        }
        Ok(Kde { points, h })
    }

    /// Index range of points with |x − p| / h < reach.
    fn near(&self, x: f64, below: f64, above: f64) -> (usize, usize) {
        let a = self.points.partition_point(|&p| p < x - below * self.h);
        let b = self.points.partition_point(|&p| p <= x + above * self.h);
        (a, b)
    }

    fn pdf(&self, x: f64) -> f64 {
        let (a, b) = self.near(x, KERNEL_REACH, KERNEL_REACH);
        let n = std_normal();
        let s: f64 = self.points[a..b]
            .iter()
            .map(|p| n.pdf((x - p) / self.h))
            .sum();
        s / (self.points.len() as f64 * self.h)
    }

    fn cdf(&self, x: f64) -> f64 {
        // Points more than CDF_ONE bandwidths below x contribute exactly 1.
        let (a, b) = self.near(x, CDF_ONE, KERNEL_REACH);
        let n = std_normal();
        let s: f64 = self.points[a..b]
            .iter()
            .map(|p| n.cdf((x - p) / self.h))
            .sum();
        (a as f64 + s) / self.points.len() as f64
    }

    fn ppf(&self, u: f64) -> f64 {
        // F lies between the kernels centred on the smallest and the largest point.
        let z = std_normal().inverse_cdf(u);
        let (lo, hi) = (self.points[0], self.points[self.points.len() - 1]);
        invert(
            |x| self.cdf(x),
            Some(&|x| self.pdf(x)),
            u,
            lo + self.h * z,
            hi + self.h * z,
        )
    }

    fn moments(&self) -> (f64, f64) {
        let n = self.points.len() as f64;
        let m = self.points.iter().sum::<f64>() / n;
        let v = self.points.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
        (m, v + self.h * self.h)
    }
}

/// Weighted mixture of distributions; quantiles by inverting the mixture cdf, so sampling by
/// quantile (and copulas) work as for any other distribution.
#[derive(Debug, Clone)]
struct Mixture {
    /// (normalized weight, component).
    parts: Vec<(f64, Dist)>,
    /// Every component continuous with a density / every component discrete.
    continuous: bool,
    discrete: bool,
}

impl Mixture {
    fn new(parts: Vec<(f64, Dist)>) -> Result<Self, String> {
        let total: f64 = parts.iter().map(|(w, _)| w).sum();
        if parts.is_empty() || !(total > 0.0 && total.is_finite()) {
            return Err("total weight must be > 0".into());
        }
        if parts.iter().any(|(w, _)| !(*w >= 0.0)) {
            return Err("weights must be >= 0".into());
        }
        let continuous = parts
            .iter()
            .all(|(_, d)| !d.is_discrete() && d.density(d.ppf(0.5)).is_some());
        let discrete = parts.iter().all(|(_, d)| d.is_discrete());
        Ok(Mixture {
            parts: parts.into_iter().map(|(w, d)| (w / total, d)).collect(),
            continuous,
            discrete,
        })
    }

    fn cdf(&self, x: f64) -> f64 {
        self.parts
            .iter()
            .map(|(w, d)| w * d.cdf(x))
            .sum::<f64>()
            .min(1.0)
    }

    fn density(&self, x: f64) -> Option<f64> {
        if !(self.continuous || self.discrete) {
            return None;
        }
        self.parts
            .iter()
            .map(|(w, d)| Some(w * d.density(x)?))
            .sum()
    }

    fn ppf(&self, u: f64) -> f64 {
        // F(x) ≤ u below the smallest component quantile and ≥ u at the largest.
        let (lo, hi) = self
            .parts
            .iter()
            .filter(|(w, _)| *w > 0.0)
            .map(|(_, d)| d.ppf(u))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| {
                (a.min(q), b.max(q))
            });
        if lo >= hi {
            return lo;
        }
        if self.discrete {
            // Smallest integer k with F(k) ≥ u.
            let (mut a, mut b) = (lo, hi);
            if self.cdf(a) >= u {
                return a;
            }
            while b - a > 1.0 {
                let m = (0.5 * (a + b)).floor();
                if self.cdf(m) >= u { b = m } else { a = m }
            }
            return b;
        }
        let pdf = |x: f64| self.density(x).unwrap_or(f64::NAN);
        invert(
            |x| self.cdf(x),
            self.continuous.then_some(&pdf as &dyn Fn(f64) -> f64),
            u,
            lo,
            hi,
        )
    }

    fn moments(&self) -> (f64, f64) {
        let (mut m, mut m2) = (0.0, 0.0);
        for (w, d) in &self.parts {
            let (dm, dv) = d.moments();
            m += w * dm;
            m2 += w * (dv + dm * dm);
        }
        (m, m2 - m * m)
    }
}

/// Smallest x in `[lo, hi]` with `cdf(x) ≥ u`, given `cdf(lo) ≤ u ≤ cdf(hi)`: Newton steps on
/// the density when they stay inside the bracket, bisection otherwise, down to adjacent floats.
/// Without a density (steps in the cdf) this is plain bisection and returns the upper end.
fn invert(
    cdf: impl Fn(f64) -> f64,
    pdf: Option<&dyn Fn(f64) -> f64>,
    u: f64,
    mut lo: f64,
    mut hi: f64,
) -> f64 {
    if cdf(lo) >= u {
        return lo;
    }
    let mut x = 0.5 * (lo + hi);
    for _ in 0..300 {
        let f = cdf(x) - u;
        if f >= 0.0 {
            hi = x;
        } else {
            lo = x;
        }
        let mid = 0.5 * (lo + hi);
        if mid <= lo || mid >= hi {
            break;
        }
        let newton = pdf.map(|p| x - f / p(x)).filter(|n| *n > lo && *n < hi);
        match newton {
            Some(n) if (n - x).abs() <= 2.0 * f64::EPSILON * x.abs() => return n,
            Some(n) => x = n,
            None => x = mid,
        }
    }
    hi
}

/// Crystal Ball "custom" distribution: weighted values and ranges.
///
/// Entries are kept in value order so the quantile function is monotone (required by Latin
/// hypercube stratification, rank correlation and percentile sweeps). Overlapping ranges fall
/// back to numeric inversion of the mixture CDF.
#[derive(Debug, Clone)]
struct Custom {
    entries: Vec<CustomEntry>,
    /// Cumulative normalized weights (in value order).
    cum: Vec<f64>,
    overlapping: bool,
}

fn entry_bounds(e: &CustomEntry) -> (f64, f64) {
    match e {
        CustomEntry::Value { value, .. } => (*value, *value),
        CustomEntry::Range { min, max, .. } => (*min, *max),
    }
}

impl Custom {
    fn new(entries: &[CustomEntry]) -> Result<Self, DistError> {
        let total: f64 = entries.iter().map(entry_weight).sum();
        if entries.is_empty() || !(total > 0.0) {
            return Err(DistError::Invalid {
                kind: "custom",
                message: "total weight must be > 0".into(),
            });
        }
        let mut sorted = entries.to_vec();
        sorted.sort_by(|a, b| {
            entry_bounds(a)
                .0
                .total_cmp(&entry_bounds(b).0)
                .then(entry_bounds(a).1.total_cmp(&entry_bounds(b).1))
        });
        // Overlap: an entry starts before the previous one ends (touching endpoints are fine).
        let overlapping = sorted
            .windows(2)
            .any(|w| entry_bounds(&w[1]).0 < entry_bounds(&w[0]).1);
        let mut acc = 0.0;
        let cum = sorted
            .iter()
            .map(|e| {
                acc += entry_weight(e) / total;
                acc
            })
            .collect();
        Ok(Custom {
            entries: sorted,
            cum,
            overlapping,
        })
    }

    fn ppf(&self, u: f64) -> f64 {
        if self.overlapping {
            return self.ppf_numeric(u);
        }
        let i = self.cum.partition_point(|&c| c < u).min(self.cum.len() - 1);
        let lo = if i == 0 { 0.0 } else { self.cum[i - 1] };
        let v = ((u - lo) / (self.cum[i] - lo)).clamp(0.0, 1.0);
        match &self.entries[i] {
            CustomEntry::Value { value, .. } => *value,
            CustomEntry::Range {
                min,
                max,
                step: None,
                ..
            } => min + v * (max - min),
            CustomEntry::Range {
                min,
                max,
                step: Some(s),
                ..
            } => {
                let n = ((max - min) / s).floor() + 1.0;
                min + (v * n).floor().min(n - 1.0) * s
            }
        }
    }

    /// Smallest x with F(x) ≥ u, by bisection on the (monotone) mixture CDF.
    fn ppf_numeric(&self, u: f64) -> f64 {
        let (mut lo, mut hi) =
            self.entries
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), e| {
                    let (a, b) = entry_bounds(e);
                    (lo.min(a), hi.max(b))
                });
        if self.cdf(lo) >= u {
            return lo;
        }
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if self.cdf(mid) >= u {
                hi = mid
            } else {
                lo = mid
            }
        }
        // Snap to an exact point value or step when the answer sits on one.
        for e in &self.entries {
            if let CustomEntry::Value { value, .. } = e
                && (value - hi).abs() <= 1e-9 * value.abs().max(1.0)
            {
                return *value;
            }
        }
        hi
    }

    fn cdf(&self, x: f64) -> f64 {
        let mut acc = 0.0;
        for (i, e) in self.entries.iter().enumerate() {
            let w = self.cum[i] - if i == 0 { 0.0 } else { self.cum[i - 1] };
            acc += w * match e {
                CustomEntry::Value { value, .. } => f64::from(u8::from(*value <= x)),
                CustomEntry::Range {
                    min,
                    max,
                    step: None,
                    ..
                } => ((x - min) / (max - min)).clamp(0.0, 1.0),
                CustomEntry::Range {
                    min,
                    max,
                    step: Some(s),
                    ..
                } => {
                    let n = ((max - min) / s).floor() + 1.0;
                    (((x - min) / s).floor() + 1.0).clamp(0.0, n) / n
                }
            };
        }
        acc.min(1.0)
    }

    fn moments(&self) -> (f64, f64) {
        let (mut m, mut m2) = (0.0, 0.0);
        for (i, e) in self.entries.iter().enumerate() {
            let w = self.cum[i] - if i == 0 { 0.0 } else { self.cum[i - 1] };
            let (em, em2) = match e {
                CustomEntry::Value { value, .. } => (*value, value * value),
                CustomEntry::Range {
                    min,
                    max,
                    step: None,
                    ..
                } => ((min + max) / 2.0, (min * min + min * max + max * max) / 3.0),
                CustomEntry::Range {
                    min,
                    max,
                    step: Some(s),
                    ..
                } => {
                    let n = ((max - min) / s).floor() as i64 + 1;
                    let vals = (0..n).map(|k| min + k as f64 * s);
                    let (a, b) = vals.fold((0.0, 0.0), |(a, b), v| (a + v, b + v * v));
                    (a / n as f64, b / n as f64)
                }
            };
            m += w * em;
            m2 += w * em2;
        }
        (m, m2 - m * m)
    }
}

fn entry_weight(e: &CustomEntry) -> f64 {
    match e {
        CustomEntry::Value { weight, .. } | CustomEntry::Range { weight, .. } => *weight,
    }
}

fn invalid(kind: &'static str, e: impl std::fmt::Display) -> DistError {
    DistError::Invalid {
        kind,
        message: e.to_string(),
    }
}

fn as_count(kind: &'static str, x: f64) -> Result<u64, DistError> {
    if x >= 0.0 && x.fract() == 0.0 && x < 9.0e15 {
        Ok(x as u64)
    } else {
        Err(invalid(
            kind,
            format!("expected a non-negative integer, got {x}"),
        ))
    }
}

impl Dist {
    /// Build from a model distribution whose parameters are all literals.
    pub fn from_model(d: &Distribution, truncate: Option<&Bounds>) -> Result<Dist, DistError> {
        let mut values = Vec::new();
        for (field, p) in d.params() {
            match p {
                Param::Number(v) => values.push(*v),
                Param::Expr(_) => {
                    return Err(DistError::Unresolved {
                        kind: d.kind(),
                        field,
                    });
                }
            }
        }
        Dist::with_params(d, &values, truncate)
    }

    /// Build from a model distribution with explicit numeric values for `d.params()`
    /// (in the same order). Used when parameters are expressions evaluated per trial.
    pub fn with_params(
        d: &Distribution,
        v: &[f64],
        truncate: Option<&Bounds>,
    ) -> Result<Dist, DistError> {
        use Distribution as D;
        let kind = d.kind();
        let shape = match d {
            D::Normal { .. } => {
                Shape::Normal(Normal::new(v[0], v[1]).map_err(|x| invalid(kind, x))?)
            }
            D::Triangular { .. } => {
                let (a, c, b) = (v[0], v[1], v[2]);
                if !(a < b && a <= c && c <= b) {
                    return Err(invalid(kind, "require min <= mode <= max and min < max"));
                }
                Shape::Triangular(
                    Triangular::new(a, b, c).map_err(|x| invalid(kind, x))?,
                    [a, c, b],
                )
            }
            D::Uniform { .. } => {
                if !(v[0] < v[1]) {
                    return Err(invalid(kind, "require min < max"));
                }
                Shape::Uniform { a: v[0], b: v[1] }
            }
            D::Lognormal { .. } => {
                let (mean, sd) = (v[0], v[1]);
                if !(mean > 0.0 && sd > 0.0) {
                    return Err(invalid(kind, "require mean > 0 and sd > 0"));
                }
                let s2 = (1.0 + (sd / mean).powi(2)).ln();
                Shape::LogNormal(
                    LogNormal::new(mean.ln() - s2 / 2.0, s2.sqrt())
                        .map_err(|x| invalid(kind, x))?,
                    mean,
                    sd,
                )
            }
            D::Beta { .. } => {
                if !(v[2] < v[3]) {
                    return Err(invalid(kind, "require min < max"));
                }
                Shape::Beta(
                    Beta::new(v[0], v[1]).map_err(|x| invalid(kind, x))?,
                    v[2],
                    v[3] - v[2],
                )
            }
            D::BetaPert { .. } => {
                let (a, c, b) = (v[0], v[1], v[2]);
                if !(a < b && a <= c && c <= b) {
                    return Err(invalid(kind, "require min <= mode <= max and min < max"));
                }
                let alpha = 1.0 + 4.0 * (c - a) / (b - a);
                let beta = 1.0 + 4.0 * (b - c) / (b - a);
                Shape::Beta(
                    Beta::new(alpha, beta).map_err(|x| invalid(kind, x))?,
                    a,
                    b - a,
                )
            }
            D::Gamma { .. } => {
                if !(v[1] > 0.0) {
                    return Err(invalid(kind, "require scale > 0"));
                }
                Shape::Gamma(
                    Gamma::new(v[0], 1.0 / v[1]).map_err(|x| invalid(kind, x))?,
                    v[2],
                )
            }
            D::Weibull { .. } => Shape::Weibull(
                Weibull::new(v[0], v[1]).map_err(|x| invalid(kind, x))?,
                v[2],
            ),
            D::Exponential { .. } => {
                if !(v[0] > 0.0 && v[0].is_finite()) {
                    return Err(invalid(kind, "require rate > 0"));
                }
                Shape::Exponential { rate: v[0] }
            }
            D::Logistic { .. } => {
                if !(v[1] > 0.0) {
                    return Err(invalid(kind, "require scale > 0"));
                }
                Shape::Logistic {
                    mean: v[0],
                    scale: v[1],
                }
            }
            D::StudentT { .. } => {
                Shape::StudentT(StudentsT::new(v[0], v[1], v[2]).map_err(|x| invalid(kind, x))?)
            }
            D::Pareto { .. } => {
                if !(v[0] > 0.0 && v[1] > 0.0) {
                    return Err(invalid(kind, "require location > 0 and shape > 0"));
                }
                Shape::Pareto {
                    location: v[0],
                    shape: v[1],
                }
            }
            D::MaxExtreme { .. } | D::MinExtreme { .. } => {
                if !(v[1] > 0.0) {
                    return Err(invalid(kind, "require scale > 0"));
                }
                if matches!(d, D::MaxExtreme { .. }) {
                    Shape::MaxExtreme {
                        mode: v[0],
                        scale: v[1],
                    }
                } else {
                    Shape::MinExtreme {
                        mode: v[0],
                        scale: v[1],
                    }
                }
            }
            D::JohnsonSu { .. } => {
                if !(v[1] > 0.0 && v[3] > 0.0 && v.iter().all(|x| x.is_finite())) {
                    return Err(invalid(
                        kind,
                        "require finite parameters, delta > 0 and lambda > 0",
                    ));
                }
                Shape::JohnsonSu {
                    gamma: v[0],
                    delta: v[1],
                    xi: v[2],
                    lambda: v[3],
                }
            }
            D::Kde {
                data,
                values,
                bandwidth,
            } => {
                if let (Some(n), true) = (data, values.is_empty()) {
                    return Err(invalid(
                        kind,
                        format!("load the values of data entry '{n}' before building"),
                    ));
                }
                Shape::Kde(Box::new(
                    Kde::new(values, *bandwidth).map_err(|m| invalid(kind, m))?,
                ))
            }
            D::Mixture { components } => {
                let mut parts = Vec::with_capacity(components.len());
                let mut at = 0;
                for c in components {
                    if matches!(c.dist, D::Mixture { .. }) {
                        return Err(invalid(kind, "a component cannot be a mixture"));
                    }
                    let k = c.dist.params().len();
                    parts.push((c.weight, Dist::with_params(&c.dist, &v[at..at + k], None)?));
                    at += k;
                }
                Shape::Mixture(Box::new(Mixture::new(parts).map_err(|m| invalid(kind, m))?))
            }
            D::Metalog {
                quantiles,
                lower,
                upper,
                terms,
            } => Shape::Metalog(Box::new(
                Metalog::fit(quantiles, *lower, *upper, *terms).map_err(|x| invalid(kind, x))?,
            )),
            D::Binomial { .. } => {
                let n = as_count(kind, v[1])?;
                let b = Binomial::new(v[0], n).map_err(|x| invalid(kind, x))?;
                table(kind, 0, Some(n as i64), |k| b.pmf(k as u64))?
            }
            D::Poisson { .. } => {
                let p = Poisson::new(v[0]).map_err(|x| invalid(kind, x))?;
                table(kind, 0, None, |k| p.pmf(k as u64))?
            }
            D::Geometric { .. } => {
                // statrs Geometric counts trials to the first success (support 1, 2, …).
                let g = Geometric::new(v[0]).map_err(|x| invalid(kind, x))?;
                table(kind, 1, None, |k| g.pmf(k as u64))?
            }
            D::Hypergeometric { .. } => {
                let (succ, draws, pop) = (
                    as_count(kind, v[0])?,
                    as_count(kind, v[1])?,
                    as_count(kind, v[2])?,
                );
                let h = Hypergeometric::new(pop, succ, draws).map_err(|x| invalid(kind, x))?;
                let lo = (draws + succ).saturating_sub(pop) as i64;
                table(kind, lo, Some(draws.min(succ) as i64), |k| h.pmf(k as u64))?
            }
            D::NegativeBinomial { .. } => {
                // Trials until the r-th success = r + failures (statrs counts failures).
                let r = as_count(kind, v[1])?;
                let nb = NegativeBinomial::new(r as f64, v[0]).map_err(|x| invalid(kind, x))?;
                table(kind, r as i64, None, |k| nb.pmf((k - r as i64) as u64))?
            }
            D::UniformDiscrete { .. } => {
                let (a, b) = (v[0], v[1]);
                if !(a.fract() == 0.0 && b.fract() == 0.0 && a <= b) {
                    return Err(invalid(kind, "require integers min <= max"));
                }
                let n = b - a + 1.0;
                table(kind, a as i64, Some(b as i64), |_| 1.0 / n)?
            }
            D::YesNo { .. } => {
                let p = v[0];
                if !(0.0..=1.0).contains(&p) {
                    return Err(invalid(kind, "require 0 <= p <= 1"));
                }
                table(kind, 0, Some(1), |k| if k == 1 { p } else { 1.0 - p })?
            }
            D::Custom { entries } => Shape::Custom(Box::new(Custom::new(entries)?)),
        };
        let mut dist = Dist {
            kind,
            shape,
            trunc: None,
        };
        if let Some(t) = truncate {
            dist = dist.truncated(t.min, t.max)?;
        }
        Ok(dist)
    }

    /// Restrict to `[min, max]` (either side optional).
    pub fn truncated(mut self, min: Option<f64>, max: Option<f64>) -> Result<Dist, DistError> {
        let lo = min.unwrap_or(f64::NEG_INFINITY);
        let hi = max.unwrap_or(f64::INFINITY);
        self.trunc = None;
        let f_lo = if lo.is_finite() {
            if self.is_discrete() {
                self.cdf(lo.ceil() - 1.0)
            } else {
                self.cdf(lo)
            }
        } else {
            0.0
        };
        let f_hi = if hi.is_finite() {
            self.cdf(if self.is_discrete() { hi.floor() } else { hi })
        } else {
            1.0
        };
        if !(f_hi > f_lo) {
            return Err(DistError::EmptyTruncation { min: lo, max: hi });
        }
        self.trunc = Some(Trunc { lo, hi, f_lo, f_hi });
        Ok(self)
    }

    pub fn kind(&self) -> &'static str {
        self.kind
    }

    pub fn is_discrete(&self) -> bool {
        match &self.shape {
            Shape::Discrete(_) => true,
            Shape::Mixture(m) => m.discrete,
            _ => false,
        }
    }

    /// Inverse CDF for `u` in (0, 1), respecting truncation.
    #[inline]
    pub fn ppf(&self, u: f64) -> f64 {
        match self.trunc {
            None => self.raw_ppf(u),
            Some(t) => self
                .raw_ppf(t.f_lo + u * (t.f_hi - t.f_lo))
                .clamp(t.lo, t.hi),
        }
    }

    pub fn cdf(&self, x: f64) -> f64 {
        match self.trunc {
            None => self.raw_cdf(x),
            Some(t) if x < t.lo => 0.0,
            Some(t) if x >= t.hi => 1.0,
            Some(t) => ((self.raw_cdf(x) - t.f_lo) / (t.f_hi - t.f_lo)).clamp(0.0, 1.0),
        }
    }

    /// Density (continuous) or probability mass (discrete). `None` when undefined (custom).
    pub fn density(&self, x: f64) -> Option<f64> {
        let raw = self.raw_density(x)?;
        Some(match self.trunc {
            None => raw,
            Some(t) if x < t.lo || x > t.hi => 0.0,
            Some(t) => raw / (t.f_hi - t.f_lo),
        })
    }

    pub fn mean(&self) -> f64 {
        self.moments().0
    }

    pub fn variance(&self) -> f64 {
        self.moments().1
    }

    /// (mean, variance). Closed form where available; numeric integration of the quantile
    /// function for truncated, metalog and other cases.
    pub fn moments(&self) -> (f64, f64) {
        if self.trunc.is_some() {
            return self.numeric_moments();
        }
        match &self.shape {
            Shape::Normal(n) => (
                n.mean().unwrap_or(f64::NAN),
                n.variance().unwrap_or(f64::NAN),
            ),
            Shape::Triangular(_, [a, c, b]) => (
                (a + b + c) / 3.0,
                (a * a + b * b + c * c - a * b - a * c - b * c) / 18.0,
            ),
            Shape::Uniform { a, b } => ((a + b) / 2.0, (b - a).powi(2) / 12.0),
            Shape::LogNormal(_, m, s) => (*m, s * s),
            Shape::Beta(be, loc, sc) => {
                let (a, b) = (be.shape_a(), be.shape_b());
                (
                    loc + sc * a / (a + b),
                    sc * sc * a * b / ((a + b).powi(2) * (a + b + 1.0)),
                )
            }
            Shape::Gamma(g, loc) => {
                let (k, th) = (g.shape(), 1.0 / g.rate());
                (loc + k * th, k * th * th)
            }
            Shape::Weibull(w, loc) => {
                let (k, l) = (w.shape(), w.scale());
                let g1 = gamma_fn(1.0 + 1.0 / k);
                (loc + l * g1, l * l * (gamma_fn(1.0 + 2.0 / k) - g1 * g1))
            }
            Shape::Exponential { rate } => (1.0 / rate, 1.0 / (rate * rate)),
            Shape::Logistic { mean, scale } => {
                (*mean, (scale * std::f64::consts::PI).powi(2) / 3.0)
            }
            Shape::StudentT(t) => {
                let (nu, s) = (t.freedom(), t.scale());
                let mean = if nu > 1.0 { t.location() } else { f64::NAN };
                let var = if nu > 2.0 {
                    s * s * nu / (nu - 2.0)
                } else if nu > 1.0 {
                    f64::INFINITY
                } else {
                    f64::NAN
                };
                (mean, var)
            }
            Shape::Pareto {
                location: m,
                shape: a,
            } => {
                let mean = if *a > 1.0 {
                    a * m / (a - 1.0)
                } else {
                    f64::INFINITY
                };
                let var = if *a > 2.0 {
                    m * m * a / ((a - 1.0).powi(2) * (a - 2.0))
                } else {
                    f64::INFINITY
                };
                (mean, var)
            }
            Shape::MaxExtreme { mode, scale } => (mode + EULER_GAMMA * scale, gumbel_var(*scale)),
            Shape::MinExtreme { mode, scale } => (mode - EULER_GAMMA * scale, gumbel_var(*scale)),
            Shape::JohnsonSu {
                gamma,
                delta,
                xi,
                lambda,
            } => {
                let w = (1.0 / (delta * delta)).exp();
                let r = gamma / delta;
                (
                    xi - lambda * w.sqrt() * r.sinh(),
                    lambda * lambda / 2.0 * (w - 1.0) * (w * (2.0 * r).cosh() + 1.0),
                )
            }
            Shape::Kde(k) => k.moments(),
            Shape::Mixture(m) => m.moments(),
            Shape::Discrete(t) => t.moments(),
            Shape::Custom(c) => c.moments(),
            Shape::Metalog(_) => self.numeric_moments(),
        }
    }

    fn numeric_moments(&self) -> (f64, f64) {
        if let (Shape::Discrete(t), Some(tr)) = (&self.shape, self.trunc) {
            // Exact: renormalize the table mass inside the truncation.
            let (mut w, mut m, mut m2) = (0.0, 0.0, 0.0);
            for (i, &p) in t.pmf.iter().enumerate() {
                let x = (t.start + i as i64) as f64;
                if x >= tr.lo && x <= tr.hi {
                    w += p;
                    m += p * x;
                    m2 += p * x * x;
                }
            }
            let m = m / w;
            return (m, m2 / w - m * m);
        }
        // Midpoint rule on the quantile function, with tail refinement.
        let n = 200_000;
        let (mut m, mut m2) = (0.0, 0.0);
        for i in 0..n {
            let x = self.ppf((i as f64 + 0.5) / n as f64);
            m += x;
            m2 += x * x;
        }
        let m = m / n as f64;
        (m, m2 / n as f64 - m * m)
    }

    fn raw_ppf(&self, u: f64) -> f64 {
        match &self.shape {
            Shape::Normal(n) => n.inverse_cdf(u),
            Shape::Triangular(t, _) => t.inverse_cdf(u),
            Shape::Uniform { a, b } => a + u * (b - a),
            Shape::LogNormal(l, _, _) => l.inverse_cdf(u),
            Shape::Beta(b, loc, sc) => loc + sc * b.inverse_cdf(u),
            Shape::Gamma(g, loc) => loc + g.inverse_cdf(u),
            Shape::Weibull(w, loc) => loc + w.inverse_cdf(u),
            Shape::Exponential { rate } => -(-u).ln_1p() / rate,
            Shape::Logistic { mean, scale } => mean + scale * (u / (1.0 - u)).ln(),
            Shape::StudentT(t) => t.inverse_cdf(u),
            Shape::Pareto { location, shape } => location * (1.0 - u).powf(-1.0 / shape),
            Shape::MaxExtreme { mode, scale } => mode - scale * (-u.ln()).ln(),
            Shape::MinExtreme { mode, scale } => mode + scale * (-(-u).ln_1p()).ln(),
            Shape::JohnsonSu {
                gamma,
                delta,
                xi,
                lambda,
            } => xi + lambda * ((std_normal().inverse_cdf(u) - gamma) / delta).sinh(),
            Shape::Kde(k) => k.ppf(u),
            Shape::Mixture(m) => m.ppf(u),
            Shape::Metalog(m) => m.ppf(u),
            Shape::Discrete(t) => t.ppf(u),
            Shape::Custom(c) => c.ppf(u),
        }
    }

    fn raw_cdf(&self, x: f64) -> f64 {
        match &self.shape {
            Shape::Normal(n) => n.cdf(x),
            Shape::Triangular(t, _) => t.cdf(x),
            Shape::Uniform { a, b } => ((x - a) / (b - a)).clamp(0.0, 1.0),
            Shape::LogNormal(l, _, _) => l.cdf(x),
            Shape::Beta(b, loc, sc) => b.cdf(((x - loc) / sc).clamp(0.0, 1.0)),
            Shape::Gamma(g, loc) => g.cdf((x - loc).max(0.0)),
            Shape::Weibull(w, loc) => w.cdf((x - loc).max(0.0)),
            Shape::Exponential { rate } => {
                if x <= 0.0 {
                    0.0
                } else {
                    -(-rate * x).exp_m1()
                }
            }
            Shape::Logistic { mean, scale } => 1.0 / (1.0 + (-(x - mean) / scale).exp()),
            Shape::StudentT(t) => t.cdf(x),
            Shape::Pareto { location, shape } => {
                if x < *location {
                    0.0
                } else {
                    1.0 - (location / x).powf(*shape)
                }
            }
            Shape::MaxExtreme { mode, scale } => (-(-(x - mode) / scale).exp()).exp(),
            Shape::MinExtreme { mode, scale } => -(-((x - mode) / scale).exp()).exp_m1(),
            Shape::JohnsonSu {
                gamma,
                delta,
                xi,
                lambda,
            } => std_normal().cdf(gamma + delta * ((x - xi) / lambda).asinh()),
            Shape::Kde(k) => k.cdf(x),
            Shape::Mixture(m) => m.cdf(x),
            Shape::Metalog(m) => m.cdf(x),
            Shape::Discrete(t) => t.cdf(x),
            Shape::Custom(c) => c.cdf(x),
        }
    }

    fn raw_density(&self, x: f64) -> Option<f64> {
        Some(match &self.shape {
            Shape::Normal(n) => n.pdf(x),
            Shape::Triangular(t, _) => t.pdf(x),
            Shape::Uniform { a, b } => {
                if (*a..=*b).contains(&x) {
                    1.0 / (b - a)
                } else {
                    0.0
                }
            }
            Shape::LogNormal(l, _, _) => l.pdf(x),
            Shape::Beta(b, loc, sc) => {
                let z = (x - loc) / sc;
                if (0.0..=1.0).contains(&z) {
                    b.pdf(z) / sc
                } else {
                    0.0
                }
            }
            Shape::Gamma(g, loc) => {
                if x < *loc {
                    0.0
                } else {
                    g.pdf(x - loc)
                }
            }
            Shape::Weibull(w, loc) => {
                if x < *loc {
                    0.0
                } else {
                    w.pdf(x - loc)
                }
            }
            Shape::Exponential { rate } => {
                if x < 0.0 {
                    0.0
                } else {
                    rate * (-rate * x).exp()
                }
            }
            Shape::Logistic { mean, scale } => {
                let z = (-(x - mean) / scale).exp();
                z / (scale * (1.0 + z).powi(2))
            }
            Shape::StudentT(t) => t.pdf(x),
            Shape::Pareto { location, shape } => {
                if x < *location {
                    0.0
                } else {
                    shape * location.powf(*shape) / x.powf(shape + 1.0)
                }
            }
            Shape::MaxExtreme { mode, scale } => {
                let z = (x - mode) / scale;
                (-(z + (-z).exp())).exp() / scale
            }
            Shape::MinExtreme { mode, scale } => {
                let z = (x - mode) / scale;
                (z - z.exp()).exp() / scale
            }
            Shape::JohnsonSu {
                gamma,
                delta,
                xi,
                lambda,
            } => {
                let z = (x - xi) / lambda;
                delta / (lambda * z.hypot(1.0)) * std_normal().pdf(gamma + delta * z.asinh())
            }
            Shape::Kde(k) => k.pdf(x),
            Shape::Mixture(m) => return m.density(x),
            Shape::Metalog(m) => m.pdf(x),
            Shape::Discrete(t) => t.pmf(x),
            Shape::Custom(_) => return None,
        })
    }
}

fn std_normal() -> Normal {
    Normal::standard()
}

fn gumbel_var(scale: f64) -> f64 {
    (std::f64::consts::PI * scale).powi(2) / 6.0
}

fn table(
    kind: &'static str,
    start: i64,
    end: Option<i64>,
    pmf: impl Fn(i64) -> f64,
) -> Result<Shape, DistError> {
    Ok(Shape::Discrete(Box::new(DiscreteTable::build(
        kind, start, end, pmf,
    )?)))
}
