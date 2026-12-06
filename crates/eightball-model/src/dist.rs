//! Probability distribution definitions (Crystal Ball gallery parity + extensions).
//!
//! Every numeric parameter is a [`Param`], so it may be a literal or an expression
//! referencing other nodes (Crystal Ball allows cell references in parameters).
//! Literal parameters are range-checked by [`Distribution::param_issues`].

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::types::Param;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Distribution {
    // ---- continuous ----
    Normal {
        mean: Param,
        sd: Param,
    },
    Triangular {
        min: Param,
        mode: Param,
        max: Param,
    },
    Uniform {
        min: Param,
        max: Param,
    },
    /// Parameterized by the arithmetic mean and standard deviation (Crystal Ball default).
    Lognormal {
        mean: Param,
        sd: Param,
    },
    Beta {
        alpha: Param,
        beta: Param,
        #[serde(default = "zero")]
        min: Param,
        #[serde(default = "one")]
        max: Param,
    },
    BetaPert {
        min: Param,
        mode: Param,
        max: Param,
    },
    Gamma {
        shape: Param,
        scale: Param,
        #[serde(default = "zero")]
        location: Param,
    },
    Weibull {
        shape: Param,
        scale: Param,
        #[serde(default = "zero")]
        location: Param,
    },
    Exponential {
        rate: Param,
    },
    Logistic {
        mean: Param,
        scale: Param,
    },
    StudentT {
        midpoint: Param,
        scale: Param,
        dof: Param,
    },
    Pareto {
        location: Param,
        shape: Param,
    },
    /// Gumbel (largest extreme value).
    MaxExtreme {
        mode: Param,
        scale: Param,
    },
    /// Gumbel (smallest extreme value).
    MinExtreme {
        mode: Param,
        scale: Param,
    },
    /// Johnson SU (unbounded): `gamma + delta·asinh((x − xi)/lambda)` is standard normal.
    /// Same parameters as SciPy's `johnsonsu(a=gamma, b=delta, loc=xi, scale=lambda)`.
    JohnsonSu {
        gamma: Param,
        delta: Param,
        xi: Param,
        lambda: Param,
    },
    /// Gaussian kernel density over observed values: the `value` column of a `data` entry
    /// (after its `resample`) or literal `values` (exactly one of the two).
    Kde {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        data: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        values: Vec<f64>,
        #[serde(default, skip_serializing_if = "Bandwidth::is_default")]
        bandwidth: Bandwidth,
    },
    /// Metalog fitted through quantile pairs `[p, x]` (used by expert elicitation).
    Metalog {
        quantiles: Vec<(f64, f64)>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lower: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        upper: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        terms: Option<u8>,
    },
    // ---- discrete ----
    Binomial {
        p: Param,
        trials: Param,
    },
    Poisson {
        rate: Param,
    },
    Geometric {
        p: Param,
    },
    Hypergeometric {
        successes: Param,
        draws: Param,
        population: Param,
    },
    NegativeBinomial {
        p: Param,
        successes: Param,
    },
    UniformDiscrete {
        min: Param,
        max: Param,
    },
    YesNo {
        p: Param,
    },
    /// Weighted mixture: a draw comes from component i with probability weight_i / Σ weights.
    /// Components are any non-mixture distribution (parameters may be expressions).
    Mixture {
        components: Vec<MixtureComponent>,
    },
    // ---- custom ----
    /// Mixture of weighted discrete values and continuous/discrete ranges.
    Custom {
        entries: Vec<CustomEntry>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MixtureComponent {
    /// Relative weight (normalized over the components).
    pub weight: f64,
    pub dist: Distribution,
}

/// Kernel bandwidth: a rule (SciPy's factors times the sample standard deviation) or the
/// kernel's standard deviation in the data's units (SciPy's `bw_method` = width / sd(ddof=1)).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Bandwidth {
    Rule(BandwidthRule),
    Width(f64),
}

impl Default for Bandwidth {
    fn default() -> Self {
        Bandwidth::Rule(BandwidthRule::Scott)
    }
}

impl Bandwidth {
    fn is_default(&self) -> bool {
        *self == Bandwidth::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BandwidthRule {
    /// n^(-1/5) × sd.
    Scott,
    /// (3n/4)^(-1/5) × sd.
    Silverman,
}

/// KDE value counts above this make inverse-CDF sampling slow (each draw evaluates every point).
pub const KDE_LARGE: usize = 5000;

fn zero() -> Param {
    Param::Number(0.0)
}
fn one() -> Param {
    Param::Number(1.0)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum CustomEntry {
    Value {
        value: f64,
        weight: f64,
    },
    Range {
        min: f64,
        max: f64,
        weight: f64,
        /// When set, the range is discrete with this step.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<f64>,
    },
}

/// A parameter problem: (field name, message).
pub type ParamIssue = (&'static str, String);

/// `k v, k v` of a serialized distribution or process (without its `type`), integral numbers
/// without a decimal point.
pub(crate) fn params_text(v: serde_json::Value) -> String {
    let v = crate::io::presentable_value(v);
    let params: Vec<String> = v
        .as_object()
        .map(|o| {
            o.iter()
                .filter(|(k, _)| *k != "type")
                .map(|(k, v)| {
                    format!(
                        "{k} {}",
                        v.as_str().map_or_else(|| v.to_string(), String::from)
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    params.join(", ")
}

impl Distribution {
    /// Short description, e.g. `normal(mean 15000, sd 1000)`.
    pub fn describe(&self) -> String {
        format!(
            "{}({})",
            self.kind().replace('_', " "),
            params_text(serde_json::to_value(self).expect("dist serializes"))
        )
    }

    /// Gallery name in snake_case (matches the YAML `type` tag).
    pub fn kind(&self) -> &'static str {
        use Distribution::*;
        match self {
            Normal { .. } => "normal",
            Triangular { .. } => "triangular",
            Uniform { .. } => "uniform",
            Lognormal { .. } => "lognormal",
            Beta { .. } => "beta",
            BetaPert { .. } => "beta_pert",
            Gamma { .. } => "gamma",
            Weibull { .. } => "weibull",
            Exponential { .. } => "exponential",
            Logistic { .. } => "logistic",
            StudentT { .. } => "student_t",
            Pareto { .. } => "pareto",
            MaxExtreme { .. } => "max_extreme",
            MinExtreme { .. } => "min_extreme",
            JohnsonSu { .. } => "johnson_su",
            Kde { .. } => "kde",
            Mixture { .. } => "mixture",
            Metalog { .. } => "metalog",
            Binomial { .. } => "binomial",
            Poisson { .. } => "poisson",
            Geometric { .. } => "geometric",
            Hypergeometric { .. } => "hypergeometric",
            NegativeBinomial { .. } => "negative_binomial",
            UniformDiscrete { .. } => "uniform_discrete",
            YesNo { .. } => "yes_no",
            Custom { .. } => "custom",
        }
    }

    pub fn is_discrete(&self) -> bool {
        use Distribution::*;
        if let Mixture { components } = self {
            return !components.is_empty() && components.iter().all(|c| c.dist.is_discrete());
        }
        matches!(
            self,
            Binomial { .. }
                | Poisson { .. }
                | Geometric { .. }
                | Hypergeometric { .. }
                | NegativeBinomial { .. }
                | UniformDiscrete { .. }
                | YesNo { .. }
        )
    }

    /// Every parameter as `(field, param)`, for reference extraction and checks. A mixture
    /// lists its components' parameters in order.
    pub fn params(&self) -> Vec<(&'static str, &Param)> {
        use Distribution::*;
        match self {
            Mixture { components } => components.iter().flat_map(|c| c.dist.params()).collect(),
            Normal { mean, sd } | Lognormal { mean, sd } => vec![("mean", mean), ("sd", sd)],
            Triangular { min, mode, max } | BetaPert { min, mode, max } => {
                vec![("min", min), ("mode", mode), ("max", max)]
            }
            Uniform { min, max } | UniformDiscrete { min, max } => vec![("min", min), ("max", max)],
            Beta {
                alpha,
                beta,
                min,
                max,
            } => {
                vec![("alpha", alpha), ("beta", beta), ("min", min), ("max", max)]
            }
            Gamma {
                shape,
                scale,
                location,
            }
            | Weibull {
                shape,
                scale,
                location,
            } => {
                vec![("shape", shape), ("scale", scale), ("location", location)]
            }
            Exponential { rate } | Poisson { rate } => vec![("rate", rate)],
            Logistic { mean, scale } => vec![("mean", mean), ("scale", scale)],
            StudentT {
                midpoint,
                scale,
                dof,
            } => {
                vec![("midpoint", midpoint), ("scale", scale), ("dof", dof)]
            }
            Pareto { location, shape } => vec![("location", location), ("shape", shape)],
            MaxExtreme { mode, scale } | MinExtreme { mode, scale } => {
                vec![("mode", mode), ("scale", scale)]
            }
            JohnsonSu {
                gamma,
                delta,
                xi,
                lambda,
            } => vec![
                ("gamma", gamma),
                ("delta", delta),
                ("xi", xi),
                ("lambda", lambda),
            ],
            Binomial { p, trials } => vec![("p", p), ("trials", trials)],
            Geometric { p } | YesNo { p } => vec![("p", p)],
            Hypergeometric {
                successes,
                draws,
                population,
            } => vec![
                ("successes", successes),
                ("draws", draws),
                ("population", population),
            ],
            NegativeBinomial { p, successes } => vec![("p", p), ("successes", successes)],
            Metalog { .. } | Custom { .. } | Kde { .. } => vec![],
        }
    }

    /// Range checks on literal parameters. Expression parameters are checked at run time.
    pub fn param_issues(&self) -> Vec<ParamIssue> {
        use Distribution::*;
        let mut out: Vec<ParamIssue> = Vec::new();
        let n = |p: &Param| p.as_number();

        let positive = |field: &'static str, p: &Param, out: &mut Vec<ParamIssue>| {
            if let Some(v) = n(p)
                && (!(v > 0.0) || !v.is_finite())
            {
                out.push((field, format!("must be > 0 (got {v})")));
            }
        };
        let probability =
            |field: &'static str, p: &Param, out: &mut Vec<ParamIssue>, open: bool| {
                if let Some(v) = n(p) {
                    let ok = if open {
                        v > 0.0 && v < 1.0
                    } else {
                        (0.0..=1.0).contains(&v)
                    };
                    if !ok {
                        let range = if open { "(0, 1)" } else { "[0, 1]" };
                        out.push((field, format!("must be in {range} (got {v})")));
                    }
                }
            };
        let integer = |field: &'static str, p: &Param, min: f64, out: &mut Vec<ParamIssue>| {
            if let Some(v) = n(p)
                && (v.fract() != 0.0 || v < min)
            {
                out.push((field, format!("must be an integer >= {min} (got {v})")));
            }
        };
        let ordered = |a: (&'static str, &Param),
                       b: (&'static str, &Param),
                       strict: bool,
                       out: &mut Vec<ParamIssue>| {
            if let (Some(x), Some(y)) = (n(a.1), n(b.1)) {
                let bad = if strict { x >= y } else { x > y };
                if bad {
                    let op = if strict { "<" } else { "<=" };
                    out.push((
                        b.0,
                        format!("{} must be {op} {} (got {x} and {y})", a.0, b.0),
                    ));
                }
            }
        };

        match self {
            Normal { sd, .. } => positive("sd", sd, &mut out),
            Lognormal { mean, sd } => {
                positive("mean", mean, &mut out);
                positive("sd", sd, &mut out);
            }
            Triangular { min, mode, max } | BetaPert { min, mode, max } => {
                ordered(("min", min), ("max", max), true, &mut out);
                ordered(("min", min), ("mode", mode), false, &mut out);
                ordered(("mode", mode), ("max", max), false, &mut out);
            }
            Uniform { min, max } => ordered(("min", min), ("max", max), true, &mut out),
            UniformDiscrete { min, max } => {
                integer("min", min, f64::MIN, &mut out);
                integer("max", max, f64::MIN, &mut out);
                ordered(("min", min), ("max", max), false, &mut out);
            }
            Beta {
                alpha,
                beta,
                min,
                max,
            } => {
                positive("alpha", alpha, &mut out);
                positive("beta", beta, &mut out);
                ordered(("min", min), ("max", max), true, &mut out);
            }
            Gamma { shape, scale, .. } | Weibull { shape, scale, .. } => {
                positive("shape", shape, &mut out);
                positive("scale", scale, &mut out);
            }
            Exponential { rate } | Poisson { rate } => positive("rate", rate, &mut out),
            Logistic { scale, .. } | MaxExtreme { scale, .. } | MinExtreme { scale, .. } => {
                positive("scale", scale, &mut out)
            }
            StudentT { scale, dof, .. } => {
                positive("scale", scale, &mut out);
                positive("dof", dof, &mut out);
            }
            Pareto { location, shape } => {
                positive("location", location, &mut out);
                positive("shape", shape, &mut out);
            }
            JohnsonSu { delta, lambda, .. } => {
                positive("delta", delta, &mut out);
                positive("lambda", lambda, &mut out);
            }
            Binomial { p, trials } => {
                probability("p", p, &mut out, false);
                integer("trials", trials, 1.0, &mut out);
            }
            Geometric { p } => probability("p", p, &mut out, true),
            NegativeBinomial { p, successes } => {
                probability("p", p, &mut out, true);
                integer("successes", successes, 1.0, &mut out);
            }
            YesNo { p } => probability("p", p, &mut out, false),
            Hypergeometric {
                successes,
                draws,
                population,
            } => {
                integer("successes", successes, 0.0, &mut out);
                integer("draws", draws, 1.0, &mut out);
                integer("population", population, 1.0, &mut out);
                ordered(
                    ("successes", successes),
                    ("population", population),
                    false,
                    &mut out,
                );
                ordered(
                    ("draws", draws),
                    ("population", population),
                    false,
                    &mut out,
                );
            }
            Metalog {
                quantiles,
                lower,
                upper,
                terms,
            } => {
                if quantiles.len() < 2 {
                    out.push(("quantiles", "needs at least 2 [p, x] pairs".into()));
                }
                let mut last: Option<(f64, f64)> = None;
                for &(p, x) in quantiles {
                    if !(p > 0.0 && p < 1.0) {
                        out.push(("quantiles", format!("p must be in (0, 1) (got {p})")));
                    }
                    if let Some((lp, lx)) = last
                        && (p <= lp || x <= lx)
                    {
                        out.push((
                            "quantiles",
                            "pairs must be strictly increasing in p and x".into(),
                        ));
                    }
                    last = Some((p, x));
                }
                if let (Some(l), Some(u)) = (lower, upper)
                    && l >= u
                {
                    out.push(("upper", format!("lower must be < upper (got {l} and {u})")));
                }
                if let Some(t) = terms
                    && (*t < 2 || usize::from(*t) > quantiles.len())
                {
                    out.push((
                        "terms",
                        format!("must be in 2..=number of quantiles (got {t})"),
                    ));
                }
            }
            Kde {
                data,
                values,
                bandwidth,
            } => {
                match (data, values.is_empty()) {
                    (Some(_), false) => {
                        out.push(("values", "set either 'data' or 'values', not both".into()))
                    }
                    (None, true) => out.push(("values", "set 'data' or 'values'".into())),
                    _ => {}
                }
                if data.is_none() {
                    if values.len() < 2 {
                        out.push(("values", "needs at least 2 values".into()));
                    } else if values.iter().any(|v| !v.is_finite()) {
                        out.push(("values", "values must be finite".into()));
                    } else if matches!(bandwidth, Bandwidth::Rule(_))
                        && values.iter().all(|v| *v == values[0])
                    {
                        out.push((
                            "bandwidth",
                            "all values are equal; give the bandwidth as a number".into(),
                        ));
                    }
                }
                if let Bandwidth::Width(w) = bandwidth
                    && !(*w > 0.0 && w.is_finite())
                {
                    out.push(("bandwidth", format!("must be > 0 (got {w})")));
                }
            }
            Mixture { components } => {
                if components.is_empty() {
                    out.push(("components", "needs at least one component".into()));
                }
                let mut total = 0.0;
                for (i, c) in components.iter().enumerate() {
                    if !(c.weight >= 0.0 && c.weight.is_finite()) {
                        out.push((
                            "components",
                            format!("component {i}: weight must be >= 0 (got {})", c.weight),
                        ));
                    } else {
                        total += c.weight;
                    }
                    if matches!(c.dist, Mixture { .. }) {
                        out.push((
                            "components",
                            format!("component {i}: a component cannot be a mixture"),
                        ));
                        continue;
                    }
                    for (field, msg) in c.dist.param_issues() {
                        out.push((
                            "components",
                            format!("component {i} ({}) {field}: {msg}", c.dist.kind()),
                        ));
                    }
                }
                if !components.is_empty() && !(total > 0.0) {
                    out.push(("components", "total weight must be > 0".into()));
                }
            }
            Custom { entries } => {
                if entries.is_empty() {
                    out.push(("entries", "needs at least one entry".into()));
                }
                let mut total = 0.0;
                for e in entries {
                    let w = match e {
                        CustomEntry::Value { weight, .. } => *weight,
                        CustomEntry::Range {
                            min,
                            max,
                            weight,
                            step,
                        } => {
                            if min >= max {
                                out.push((
                                    "entries",
                                    format!("range min must be < max (got {min} and {max})"),
                                ));
                            }
                            if let Some(s) = step
                                && *s <= 0.0
                            {
                                out.push(("entries", format!("range step must be > 0 (got {s})")));
                            }
                            *weight
                        }
                    };
                    if !(w >= 0.0) {
                        out.push(("entries", format!("weights must be >= 0 (got {w})")));
                    }
                    total += w;
                }
                if !entries.is_empty() && !(total > 0.0) {
                    out.push(("entries", "total weight must be > 0".into()));
                }
            }
        }
        out
    }
}
