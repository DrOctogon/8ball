//! Model types. These are the canonical definition of the `.8ball.yaml` format;
//! the JSON Schema is generated from them (see [`crate::json_schema`]).

use indexmap::IndexMap;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::dist::Distribution;

/// Current model schema identifier.
pub const SCHEMA_V0: &str = "8ball/v0";

/// Ordered map used for every named collection so YAML round-trips preserve author order.
pub type NamedMap<T> = IndexMap<String, T>;

/// A complete 8ball model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Model {
    /// Format identifier. Must be `8ball/v0`.
    pub schema: String,
    /// Human-readable model name.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<Units>,
    #[serde(default)]
    pub settings: Settings,
    /// Multi-period axis (DCFs, budgets, cohorts). Absent = single-period model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeline: Option<Timeline>,
    /// Deterministic constants.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub inputs: NamedMap<InputValue>,
    /// Uncertain inputs (Crystal Ball "assumptions").
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub assumptions: NamedMap<Assumption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlations: Option<Correlations>,
    /// Excel-compatible expressions over named nodes.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub formulas: NamedMap<String>,
    /// Tracked results (Crystal Ball "forecasts"). Keys must name an existing node.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub outputs: NamedMap<Output>,
    /// Optimization decision variables.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub decisions: NamedMap<Decision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optimize: Option<Optimize>,
    /// Decision tree rolled back by `8ball tree` (decision, chance and end nodes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision_tree: Option<DecisionTree>,
    /// Tabular data sources (paths relative to the model file).
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub data: NamedMap<DataSource>,
    /// Time-series forecast definitions (Predictor equivalent).
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub forecasts: NamedMap<ForecastSpec>,
    /// Estimates from sales history (price elasticity, promotion lift), run on a data entry when
    /// the model runs; `from_estimate` assumptions sample their coefficients.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub estimates: NamedMap<EstimateSpec>,
    /// Named variants of the model: overrides of input values and assumption distributions,
    /// run with common random numbers by `8ball scenarios` (see [`crate::scenario`]).
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub scenarios: NamedMap<Scenario>,
    /// Optional spreadsheet view mapping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<Grid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

/// A named scenario: the base model with some input values and assumption distributions replaced.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// New values of existing inputs.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub inputs: NamedMap<InputValue>,
    /// Overrides of existing assumptions.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub assumptions: NamedMap<AssumptionOverride>,
}

/// How a scenario changes an assumption: a replacement distribution and/or some parameters of its
/// distribution (or process). `truncate`, `per_period` and correlations are kept.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssumptionOverride {
    /// Replaces the assumption's `dist`, `from_forecast`, `from_estimate` or `process`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dist: Option<Distribution>,
    /// Parameters by name (e.g. `mean`, `sd`); the others keep their values.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub params: NamedMap<Param>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Units {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
}

/// Time axis for multi-period models. Formulas that reference per-period values are
/// evaluated once per period; `PREV(x, initial)` reads the previous period and `PERIOD()`
/// is the 1-based period number. Inside aggregates (SUM, NPV, IRR, …) a per-period name means
/// the whole row of periods, like a spreadsheet range.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Timeline {
    pub periods: u32,
    /// Label of the first period, e.g. 2027 (labels then count up by `step`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    /// Explicit period labels (overrides start/step), e.g. ["Q1", "Q2", …].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
}

impl Timeline {
    pub fn label(&self, t: usize) -> String {
        if let Some(l) = self.labels.get(t) {
            return l.clone();
        }
        match self.start {
            Some(s) => {
                let v = s + self.step.unwrap_or(1.0) * t as f64;
                if v.fract() == 0.0 {
                    format!("{}", v as i64)
                } else {
                    format!("{v}")
                }
            }
            None => format!("{}", t + 1),
        }
    }
}

/// Simulation run settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Number of trials (Crystal Ball default: 1000).
    #[serde(default = "default_trials")]
    pub trials: u64,
    #[serde(default)]
    pub sampling: Sampling,
    /// Base seed. When absent a seed is drawn and recorded in the run receipt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub precision: Option<Precision>,
    /// Iterative calculation: when set, formulas may form circular references, solved per trial
    /// by fixed-point iteration. Without it a circular reference is an error.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iteration: Option<Iteration>,
}

fn default_trials() -> u64 {
    1000
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            trials: default_trials(),
            sampling: Sampling::default(),
            seed: None,
            precision: None,
            iteration: None,
        }
    }
}

/// Excel's iterative calculation settings (names and defaults as in Excel's options).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Iteration {
    /// Sweeps over a circular reference before giving up (Excel default: 100).
    #[serde(default = "default_max_iterations")]
    pub max_iterations: u32,
    /// Converged when no member changes by more than this between sweeps (Excel default: 0.001).
    #[serde(default = "default_max_change")]
    pub max_change: f64,
    /// Start values of circular-reference members by formula name (others start at 0), e.g. a
    /// workbook's last calculated values, as Excel iterates from them.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub initial: std::collections::BTreeMap<String, f64>,
}

fn default_max_iterations() -> u32 {
    100
}

fn default_max_change() -> f64 {
    0.001
}

impl Default for Iteration {
    fn default() -> Self {
        Self {
            max_iterations: default_max_iterations(),
            max_change: default_max_change(),
            initial: std::collections::BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Sampling {
    #[default]
    MonteCarlo,
    LatinHypercube,
    Sobol,
}

/// Precision control: stop early once confidence intervals are tight enough.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Precision {
    #[serde(default = "default_confidence")]
    pub confidence: f64,
    pub targets: Vec<PrecisionTarget>,
}

fn default_confidence() -> f64 {
    0.95
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PrecisionTarget {
    pub output: String,
    pub stat: PrecisionStat,
    /// Required for `percentile` (0 < p < 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub absolute_half_width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative_half_width: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PrecisionStat {
    Mean,
    Std,
    Percentile,
}

/// A deterministic input constant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum InputValue {
    Bool(bool),
    Number(f64),
    Vector(Vec<f64>),
    /// Rows of numbers (all the same length), e.g. a lookup table for VLOOKUP/HLOOKUP.
    Table(Vec<Vec<f64>>),
    /// A lookup table whose cells are numbers, names of other nodes (formulas, inputs,
    /// assumptions, decisions), read per trial, or text (`{ text: "…" }`): rows of the same
    /// length.
    RefTable(Vec<Vec<TableCell>>),
    Text(String),
}

/// A cell of a [`InputValue::RefTable`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum TableCell {
    Number(f64),
    /// Name of a node whose value fills the cell.
    Node(String),
    /// A text constant (`{ text: "Q1 2024" }`), returned or matched by INDEX, MATCH, VLOOKUP
    /// and HLOOKUP; a plain string is a node name.
    Text {
        text: String,
    },
}

/// A distribution parameter: a literal number or an expression over other nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Param {
    Number(f64),
    Expr(String),
}

impl Param {
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Param::Number(v) => Some(*v),
            Param::Expr(_) => None,
        }
    }
}

impl From<f64> for Param {
    fn from(v: f64) -> Self {
        Param::Number(v)
    }
}

/// An uncertain input. Exactly one of `dist`, `from_forecast`, `from_estimate` or `process` must
/// be set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Assumption {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dist: Option<Distribution>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncate: Option<Bounds>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_forecast: Option<FromForecast>,
    /// A coefficient of an `estimates` entry, drawn from its sampling distribution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_estimate: Option<FromEstimate>,
    /// With a timeline: draw independently in every period (default: one draw per trial).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub per_period: bool,
    /// A path over the timeline (one step per period).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process: Option<Process>,
}

impl Assumption {
    /// How it is drawn, e.g. `normal(mean 15000, sd 1000)` or `forecast sales_fc`.
    pub fn describe(&self) -> String {
        match (
            &self.dist,
            &self.process,
            &self.from_forecast,
            &self.from_estimate,
        ) {
            (Some(d), ..) => d.describe(),
            (None, Some(p), ..) => p.describe(),
            (None, None, Some(f), _) => format!("forecast {}", f.forecast),
            (None, None, None, Some(e)) => format!("estimate {}.{}", e.estimate, e.parameter),
            _ => "no distribution".into(),
        }
    }

    /// Takes a new value every period: `per_period` draws and processes.
    pub fn is_per_period(&self) -> bool {
        self.per_period || self.process.is_some()
    }
}

/// A stochastic process. Parameters are per period; one period is one step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Process {
    /// Geometric Brownian motion: E[x_t] = start · e^(drift·t).
    Gbm {
        start: Param,
        drift: Param,
        volatility: Param,
    },
    /// Ornstein–Uhlenbeck (exact transition): reverts to `mean` at rate `speed` per period.
    MeanReverting {
        start: Param,
        mean: Param,
        speed: Param,
        volatility: Param,
    },
    /// Merton jump diffusion: GBM plus Poisson(`jump_rate`) jumps in the log, each
    /// Normal(`jump_mean`, `jump_sd`); drift is compensated so E[x_t] = start · e^(drift·t).
    JumpDiffusion {
        start: Param,
        drift: Param,
        volatility: Param,
        jump_rate: Param,
        jump_mean: Param,
        jump_sd: Param,
    },
}

impl Process {
    /// Short description, e.g. `GBM process, per period(start 100, drift 0.01, …)`.
    pub fn describe(&self) -> String {
        let kind = match self.kind() {
            "gbm" => "GBM",
            "mean_reverting" => "mean-reverting",
            _ => "jump-diffusion",
        };
        format!(
            "{kind} process, per period({})",
            crate::dist::params_text(serde_json::to_value(self).expect("process serializes"))
        )
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Process::Gbm { .. } => "gbm",
            Process::MeanReverting { .. } => "mean_reverting",
            Process::JumpDiffusion { .. } => "jump_diffusion",
        }
    }

    /// Parameters in a fixed order (the runner and the formula compiler rely on it).
    pub fn params(&self) -> Vec<(&'static str, &Param)> {
        match self {
            Process::Gbm {
                start,
                drift,
                volatility,
            } => vec![
                ("start", start),
                ("drift", drift),
                ("volatility", volatility),
            ],
            Process::MeanReverting {
                start,
                mean,
                speed,
                volatility,
            } => vec![
                ("start", start),
                ("mean", mean),
                ("speed", speed),
                ("volatility", volatility),
            ],
            Process::JumpDiffusion {
                start,
                drift,
                volatility,
                jump_rate,
                jump_mean,
                jump_sd,
            } => vec![
                ("start", start),
                ("drift", drift),
                ("volatility", volatility),
                ("jump_rate", jump_rate),
                ("jump_mean", jump_mean),
                ("jump_sd", jump_sd),
            ],
        }
    }

    /// Problems with literal parameters: `(field, message)`.
    pub fn param_issues(&self) -> Vec<(&'static str, &'static str)> {
        let multiplicative = !matches!(self, Process::MeanReverting { .. });
        self.params()
            .into_iter()
            .filter_map(|(k, p)| {
                let v = p.as_number()?;
                match k {
                    "start" if multiplicative && v <= 0.0 => {
                        Some((k, "must be > 0 (the process is multiplicative)"))
                    }
                    "volatility" | "jump_sd" | "jump_rate" if v < 0.0 => Some((k, "must be >= 0")),
                    "speed" if v <= 0.0 => Some((k, "must be > 0")),
                    _ => None,
                }
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bounds {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FromForecast {
    pub forecast: String,
    #[serde(default)]
    pub aggregate: ForecastAggregate,
    /// 1-based period when `aggregate` is `period`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<u32>,
}

/// `{estimate, parameter, dist}`: the estimate's `parameter` (`elasticity` or a coefficient
/// term of an elasticity estimate; `average_lift` or `average_dip` of a lift estimate) as
/// Normal(estimate, standard error) or Student t(estimate, standard error, residual df).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FromEstimate {
    pub estimate: String,
    pub parameter: String,
    #[serde(default)]
    pub dist: EstimateDist,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstimateDist {
    #[default]
    Normal,
    T,
}

/// An estimate on a data entry's sales history (rows in time order).
/// `elasticity`: OLS of ln(units) on ln(price) and the optional promotion flag, promotion depth,
/// seasonality dummies and holiday flag. `lift`: OLS baseline of units on the trend, seasonality
/// and holidays, fitted to the periods that are neither promoted nor within `dip_periods`
/// after a promotion; lift and post-promotion dip are measured against it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EstimateSpec {
    pub kind: EstimateKind,
    /// Name of a `data` entry.
    pub data: String,
    /// Units sold column.
    pub units: String,
    /// Price column (elasticity).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<String>,
    /// Promotion flag column (non-zero = promoted); required for lift.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promotion: Option<String>,
    /// Promotion depth column, e.g. 0.2 for 20% off (elasticity).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<String>,
    /// Date column (default: the data entry's `time`, else the first column of dates).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    #[serde(default, skip_serializing_if = "Seasonality::is_none")]
    pub seasonality: Seasonality,
    /// Data entry of holiday dates: a 0/1 `holiday` term for the periods that contain one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holidays: Option<String>,
    /// Lift: a linear trend in the baseline (default true).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub trend: bool,
    /// Lift: periods after each promotion measured as the post-promotion (pantry-loading) dip.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub dip_periods: u32,
}

fn is_true(b: &bool) -> bool {
    *b
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstimateKind {
    Elasticity,
    Lift,
}

/// Seasonal dummies: calendar month or ISO week of the year of each period's date.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Seasonality {
    #[default]
    None,
    Month,
    Week,
}

impl Seasonality {
    pub fn is_none(&self) -> bool {
        *self == Seasonality::None
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ForecastAggregate {
    #[default]
    Sum,
    Mean,
    Last,
    Period,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Correlations {
    #[serde(default)]
    pub method: CorrelationMethod,
    /// `[assumption_a, assumption_b, coefficient]` with coefficient in [-1, 1].
    pub pairs: Vec<(String, String, f64)>,
    /// Degrees of freedom for `t_copula`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dof: Option<f64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CorrelationMethod {
    #[default]
    ImanConover,
    GaussianCopula,
    TCopula,
    ClaytonCopula,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Output {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<OutputFormat>,
    /// Default certainty range shown in the UI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certainty: Option<Bounds>,
    /// Process-capability specification limits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spec: Option<SpecLimits>,
    /// Report tail risk (VaR, CVaR; max drawdown for per-period outputs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk: Option<Risk>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Risk {
    /// Confidence level, strictly between 0 and 1.
    #[serde(default = "default_confidence")]
    pub confidence: f64,
    /// Which tail is bad: `lower` for profit-like outputs, `upper` for cost-like outputs.
    #[serde(default, skip_serializing_if = "is_default")]
    pub tail: Tail,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tail {
    #[default]
    Lower,
    Upper,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OutputFormat {
    Number,
    Currency,
    Percent,
    Integer,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SpecLimits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lsl: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usl: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<f64>,
}

/// Optimization decision variable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Decision {
    Continuous {
        min: f64,
        max: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        initial: Option<f64>,
    },
    Integer {
        min: i64,
        max: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        initial: Option<i64>,
    },
    Discrete {
        values: Vec<f64>,
    },
    Categorical {
        values: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Optimize {
    pub objectives: Vec<Objective>,
    /// Expressions over decision variables, e.g. `marketing * 1000 <= 8000`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<String>,
    /// Chance constraints on output statistics.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requirements: Vec<Requirement>,
    #[serde(default)]
    pub algorithm: Algorithm,
    /// Trials per candidate; `None` = adaptive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trials_per_candidate: Option<u64>,
    /// Total simulated candidates, shared by all islands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_candidates: Option<u64>,
    /// Independent CMA-ES populations searched in lockstep with ring migration; `None` = 1.
    /// Single-objective CMA-ES only; other methods ignore it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub islands: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Objective {
    Maximize(StatRef),
    Minimize(StatRef),
}

impl Objective {
    pub fn stat(&self) -> &StatRef {
        match self {
            Objective::Maximize(s) | Objective::Minimize(s) => s,
        }
    }
}

/// A statistic of an output distribution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StatRef {
    pub output: String,
    pub stat: StatKind,
    /// Probability for `percentile` (0 < p < 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p: Option<f64>,
    /// Threshold for `prob_above` / `prob_below`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StatKind {
    Mean,
    Median,
    Std,
    Variance,
    Min,
    Max,
    Percentile,
    ProbAbove,
    ProbBelow,
    /// Process capability index (needs the output's `spec` limits).
    Cpk,
    /// Sigma level Z = Φ⁻¹(1 − p), with p the normal-theory share outside the spec limits.
    ZTotal,
    /// Observed defects per million trials outside the spec limits.
    DefectsPpm,
    /// Conditional VaR (expected shortfall), at the confidence and tail of the output's `risk`.
    Cvar,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub output: String,
    pub stat: StatKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
    pub op: CompareOp,
    pub value: f64,
}

impl Requirement {
    pub fn stat_ref(&self) -> StatRef {
        StatRef {
            output: self.output.clone(),
            stat: self.stat,
            p: self.p,
            threshold: self.threshold,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CompareOp {
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Algorithm {
    #[default]
    Auto,
    CmaEs,
    Nsga2,
    Bayes,
}

/// A decision tree: decision nodes choose an option, chance nodes branch with probabilities,
/// end nodes pay off. Payoffs and probabilities are numbers or expressions over model nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DecisionTree {
    /// Name of the first node.
    pub root: String,
    /// How a decision node compares its options (default `expected_value`).
    #[serde(default, skip_serializing_if = "is_default")]
    pub criterion: TreeCriterion,
    pub nodes: NamedMap<TreeNode>,
}

impl DecisionTree {
    /// Every payoff and probability written as an expression, with its model path.
    pub fn expressions(&self) -> Vec<(String, &str)> {
        let mut out = Vec::new();
        for (name, node) in &self.nodes {
            match node {
                TreeNode::End {
                    payoff: Param::Expr(src),
                } => {
                    out.push((
                        format!("decision_tree.nodes.{name}.end.payoff"),
                        src.as_str(),
                    ));
                }
                TreeNode::Chance { branches } => {
                    for (i, b) in branches.iter().enumerate() {
                        if let Param::Expr(src) = &b.p {
                            out.push((
                                format!("decision_tree.nodes.{name}.chance.branches.{i}.p"),
                                src.as_str(),
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }
}

/// Rollback criterion. Payoffs are maximized.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum TreeCriterion {
    #[default]
    ExpectedValue,
    /// Exponential utility u(x) = -exp(-x / risk_tolerance); the value is the certainty
    /// equivalent -risk_tolerance * ln E[exp(-x / risk_tolerance)].
    CertaintyEquivalent { risk_tolerance: f64 },
    /// Conditional value at risk: the mean of the worst `alpha` share of outcomes (0 < alpha <= 1).
    Cvar { alpha: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum TreeNode {
    /// Option label → child node.
    Decision {
        options: NamedMap<String>,
    },
    Chance {
        branches: Vec<TreeBranch>,
    },
    End {
        payoff: Param,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TreeBranch {
    /// Probability (0 to 1); a chance node's branches sum to 1.
    pub p: Param,
    pub child: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DataSource {
    /// Path relative to the model file (CSV, TSV, XLSX, ODS, JSON, Parquet, Arrow, SQLite, DuckDB).
    pub source: String,
    /// Optional table/sheet name for multi-table sources.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
    /// Time column for time series.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    /// Value column for time series.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Connector request this entry is fetched with, e.g. `{source: fred, series: CPIAUCSL}`.
    /// `source` is then the snapshot: `8ball data refresh` rewrites it (and its
    /// `<source>.meta.json`); runs only read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(schema_with = "fetch_request_schema")]
    pub fetch: Option<serde_json::Value>,
    /// Warn when the snapshot is older than this (default: twice the source's update cadence).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_age_days: Option<u32>,
    /// Units of the values (overrides the connector's), e.g. `percent`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<String>,
    /// Seasonal adjustment (overrides the connector's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adjustment: Option<Adjustment>,
    /// Currency of the values (overrides the connector's), e.g. `USD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Observation frequency (overrides the connector's), e.g. `monthly`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frequency: Option<String>,
    /// Downsample the series to calendar periods when it is read (forecast series and regressors).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resample: Option<Resample>,
    /// Preparation steps, applied in order after the file (or fetch snapshot) is read and
    /// before `resample`. The file itself is never changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prepare: Vec<PrepareStep>,
}

/// One data preparation step, e.g. `{filter: {expr: units > 0}}` or `{select: [month, sales]}`.
/// Expressions are 8ball formulas evaluated row by row over the columns (by name).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PrepareStep {
    /// New (or replaced) column `name` from a formula, e.g. `(price - cost) / price`.
    /// Results that are not finite numbers are missing.
    Compute {
        name: String,
        expr: String,
    },
    Recode(Recode),
    Filter(Filter),
    /// Stable sort by one or more columns; missing values last, numbers before text.
    Sort {
        by: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        descending: bool,
    },
    /// One row per distinct combination of `by` (first-seen order; missing is a group of its
    /// own), with `columns: {out: {column, how}}`. Missing values are skipped.
    Aggregate {
        by: Vec<String>,
        columns: IndexMap<String, AggregateColumn>,
    },
    /// Long to wide: one column per distinct value of `names_from` holding `values_from`, one
    /// row per distinct `id`. Other columns are dropped.
    PivotWider {
        id: ColumnNames,
        names_from: String,
        values_from: String,
    },
    /// Wide to long: each of `columns` (default: every column not in `id`) becomes rows of
    /// `names_to` (the column name) and `values_to`, column by column.
    PivotLonger {
        id: ColumnNames,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        columns: Option<Vec<String>>,
        names_to: String,
        values_to: String,
    },
    /// `{old: new}`.
    Rename(IndexMap<String, String>),
    /// Keep these columns, in this order.
    Select(Vec<String>),
    /// Drop rows with a missing value in any of `columns` (default: any column).
    DropMissing {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        columns: Option<Vec<String>>,
    },
    FillMissing(FillMissing),
}

impl PrepareStep {
    pub fn kind(&self) -> &'static str {
        match self {
            PrepareStep::Compute { .. } => "compute",
            PrepareStep::Recode(_) => "recode",
            PrepareStep::Filter(_) => "filter",
            PrepareStep::Sort { .. } => "sort",
            PrepareStep::Aggregate { .. } => "aggregate",
            PrepareStep::PivotWider { .. } => "pivot_wider",
            PrepareStep::PivotLonger { .. } => "pivot_longer",
            PrepareStep::Rename(_) => "rename",
            PrepareStep::Select(_) => "select",
            PrepareStep::DropMissing { .. } => "drop_missing",
            PrepareStep::FillMissing(_) => "fill_missing",
        }
    }
}

/// A cell value written by a step: a number or text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum PrepareValue {
    Number(f64),
    Text(String),
}

/// One column name or a list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ColumnNames {
    One(String),
    Many(Vec<String>),
}

impl ColumnNames {
    pub fn names(&self) -> &[String] {
        match self {
            ColumnNames::One(n) => std::slice::from_ref(n),
            ColumnNames::Many(l) => l,
        }
    }
}

/// Replace values of `column` by `map` (`{old: new}`, matched on the cell's text) or by `bins`
/// (edges; a value in `(edge[i], edge[i+1]]` gets `labels[i]`). Values not matched get
/// `default` if given; otherwise a map keeps them and bins make them missing. Missing values
/// stay missing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Recode {
    pub column: String,
    /// Column to write (default: replace `column`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<IndexMap<String, PrepareValue>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bins: Option<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<PrepareValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<PrepareValue>,
}

/// Keep the rows where `expr` is true (non-zero; missing is false), or where the text of
/// `column` `equals` a value, is `in` a list or is `not_in` it (exact; missing never matches).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equals: Option<PrepareValue>,
    #[serde(rename = "in", default, skip_serializing_if = "Option::is_none")]
    pub one_of: Option<Vec<PrepareValue>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_in: Option<Vec<PrepareValue>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AggregateColumn {
    pub column: String,
    pub how: AggregateHow,
}

/// `count` counts non-missing values; `first`/`last` are the first/last non-missing value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AggregateHow {
    Sum,
    Mean,
    Min,
    Max,
    Count,
    First,
    Last,
    Median,
}

/// Fill missing values of `column` with `value`, or by `method`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FillMissing {
    pub column: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<PrepareValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<FillMethod>,
}

/// `previous` carries the last value forward, `next` the next one back; `mean` is the mean of
/// the column's values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FillMethod {
    Previous,
    Next,
    Mean,
}

/// Calendar downsampling of a dated series, e.g. `{to: monthly, how: mean}`. Weeks are labelled
/// by their last day, months, quarters and years by their first day; periods without values
/// are missing. Upsampling is refused.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Resample {
    pub to: ResampleFrequency,
    pub how: ResampleHow,
    /// Last day of a week (weekly only; default `sun`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub week_end: Option<Weekday>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ResampleFrequency {
    Daily,
    Weekly,
    Monthly,
    Quarterly,
    Yearly,
}

/// How the values of one period combine (missing values are skipped).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ResampleHow {
    Sum,
    Mean,
    Last,
    First,
    Max,
    Min,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Weekday {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

// The request type lives in eightball-connectors (network code the model crate must not depend
// on); the schema only fixes its shape: an object tagged by `source`.
fn fetch_request_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "type": "object",
        "required": ["source"],
        "properties": { "source": { "type": "string" } }
    })
}

/// Seasonal adjustment of a series.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Adjustment {
    /// Seasonally adjusted.
    Sa,
    /// Not seasonally adjusted.
    Nsa,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForecastSpec {
    /// Name of a `data` entry.
    pub series: String,
    pub horizon: u32,
    #[serde(default)]
    pub methods: MethodSelection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validation: Option<Validation>,
    #[serde(default)]
    pub metric: ErrorMetric,
    /// Prediction interval coverage, e.g. 0.9.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval: Option<f64>,
    /// Fixed ARIMA orders, or how automatic order selection searches (default: automatic,
    /// exact search).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arima: Option<ArimaOrder>,
    /// Independent variables for multiple linear regression or regression with ARIMA errors
    /// (Predictor's X's). Each is forecast with its own best method; the regression competes
    /// with the other methods.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regressors: Vec<RegressorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regression: Option<RegressionSettings>,
    /// Known events (promotions, strikes, holidays): excluded from fitting, and their
    /// average effect added back where they recur in the forecast.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<EventSpec>,
    /// Data entries (with a `time` column) whose dated rows are event occurrences, e.g. fetched
    /// holidays: one event per entry, named after it, in the period that contains each date
    /// (daily data: that date). Rows with a value of 0 and dates outside the history and
    /// horizon are ignored; several dates in one period are one occurrence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events_from: Option<EventsFrom>,
    /// Forecast one node of a hierarchy built from long-format leaf data: every level is
    /// forecast, joint paths are simulated and reconciled, and this node's paths are used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hierarchy: Option<HierarchySpec>,
    /// Foundation model run for `chronos_bolt` (default `chronos-bolt-tiny`). `chronos-2-small`
    /// takes `regressors` as known-future covariates: the data rows after the last value of
    /// `series` must give their values for the whole horizon (at most 672).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chronos_model: Option<ChronosModel>,
}

/// One data entry name or a list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum EventsFrom {
    One(String),
    Many(Vec<String>),
}

impl EventsFrom {
    pub fn names(&self) -> &[String] {
        match self {
            EventsFrom::One(n) => std::slice::from_ref(n),
            EventsFrom::Many(l) => l,
        }
    }
}

/// Pinned Chronos ONNX export; weights download on first use (`8ball models install`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ChronosModel {
    /// Chronos-Bolt Tiny (~35 MB), the default.
    ChronosBoltTiny,
    /// Chronos-Bolt Small (~191 MB).
    ChronosBoltSmall,
    /// Chronos-2 Small (~114 MB) with known-future covariates; horizon at most 672.
    #[serde(rename = "chronos-2-small")]
    Chronos2Small,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HierarchySpec {
    /// Node whose reconciled paths back the assumption (e.g. `total`, `north`, `region=north`).
    pub node: String,
    /// Leaf id column; used with `edges`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Parent/child edges: inline `[{parent, child}]` or a JSON/CSV file relative to the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edges: Option<HierarchyEdges>,
    /// Key columns that identify a leaf (instead of `id` + `edges`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
    /// With `keys`: aggregate every key combination (grouped) instead of nesting them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub crossed: bool,
    #[serde(default)]
    pub method: ReconcileMethod,
    /// Middle-out anchor depth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    /// Constrain reconciled forecasts and paths to be ≥ 0 (demand, counts).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub non_negative: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum HierarchyEdges {
    File(String),
    Inline(Vec<HierarchyEdge>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HierarchyEdge {
    pub parent: String,
    pub child: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReconcileMethod {
    BottomUp,
    TopDown,
    MiddleOut,
    Ols,
    WlsStruct,
    WlsVar,
    #[default]
    MintShrink,
}

/// A period: a time label from the data (`2024-11-01`, `2024-11`) or a 1-based period number
/// (a number that equals a label, like `2024` in yearly data, means that label).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum PeriodRef {
    Number(u32),
    Label(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EventSpec {
    pub name: String,
    /// First (or only) occurrence.
    pub start: PeriodRef,
    /// Periods one occurrence lasts (default 1).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub duration: u32,
    /// Repeat every this many periods (into the forecast too).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<u32>,
    /// Further occurrences at irregular times (may be in the forecast horizon).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dates: Vec<PeriodRef>,
}

fn one() -> u32 {
    1
}

fn is_one(v: &u32) -> bool {
    *v == 1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RegressorSpec {
    /// Name of a `data` entry: used row for row when its labels are the dependent series' (or
    /// either has no time column), else joined by date (latest value on or before each period).
    pub series: String,
    /// Periods by which this variable leads the dependent one.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lag: u32,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum RegressionSelection {
    #[default]
    Standard,
    Forward,
    Iterative,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RegressionSettings {
    #[serde(default)]
    pub selection: RegressionSelection,
    /// Include an intercept (default true).
    #[serde(default = "yes")]
    pub constant: bool,
}

fn yes() -> bool {
    true
}

/// ARIMA(p,d,q)(P,D,Q) orders (the seasonal period comes from the data), or without `order`
/// the automatic search mode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArimaOrder {
    /// `[p, d, q]`; omit to choose orders automatically.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<[u32; 3]>,
    /// `[P, D, Q]` (default none).
    #[serde(default)]
    pub seasonal: [u32; 3],
    /// Mean (no differencing) or drift (one difference) term.
    #[serde(default)]
    pub constant: bool,
    /// Automatic selection only (without `order`).
    #[serde(default, skip_serializing_if = "is_default")]
    pub search: ArimaSearch,
}

/// How automatic ARIMA order selection confirms its approximate (CSS) search.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArimaSearch {
    /// Refit the two best candidates by exact maximum likelihood.
    #[default]
    Exact,
    /// Refit only the best candidate: faster, but the chosen order can differ from `exact`.
    Fast,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum MethodSelection {
    Auto(AutoKeyword),
    List(Vec<ForecastMethod>),
}

impl Default for MethodSelection {
    fn default() -> Self {
        MethodSelection::Auto(AutoKeyword::Auto)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AutoKeyword {
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ForecastMethod {
    SingleMovingAverage,
    DoubleMovingAverage,
    SingleExponentialSmoothing,
    DoubleExponentialSmoothing,
    DampedTrend,
    SeasonalAdditive,
    SeasonalMultiplicative,
    HoltWintersAdditive,
    HoltWintersMultiplicative,
    DampedTrendAdditive,
    DampedTrendMultiplicative,
    Arima,
    Sarima,
    MultipleLinearRegression,
    /// Regression on the `regressors` with ARIMA errors (automatic order, or `arima.order`).
    RegressionArima,
    ChronosBolt,
    Croston,
    Sba,
    Tsb,
    /// Constant mean with GARCH(1,1) volatility (return series).
    Garch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Validation {
    pub kind: ValidationKind,
    /// Periods held out (`rolling_windows`: the backtest length).
    pub size: u32,
    /// `rolling_windows` only: periods between forecast origins (default 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stride: Option<u32>,
    /// `holdout` and `rolling_windows` on a FRED-backed series: fit each window on the values
    /// as published on its cut-off date (ALFRED vintages, fetched by `8ball data refresh`)
    /// instead of today's revised values.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vintages: bool,
}

impl Validation {
    /// First held-out period of each backtest window over `n` periods: the last `size` periods
    /// every `stride` (`rolling_windows`), or `n - size` (`holdout`); none for other kinds.
    pub fn origins(&self, n: usize) -> Vec<usize> {
        let size = (self.size as usize).min(n);
        match self.kind {
            ValidationKind::Holdout => vec![n - size],
            ValidationKind::RollingWindows => (n - size..n)
                .step_by(self.stride.unwrap_or(1).max(1) as usize)
                .collect(),
            _ => vec![],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ValidationKind {
    Holdout,
    SimpleLead,
    WeightedLead,
    RollingOrigin,
    /// Expanding-window refits over the last `size` periods; also measures how often the
    /// intervals covered the held-out values and calibrates them (split-conformal).
    RollingWindows,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorMetric {
    #[default]
    Rmse,
    Mad,
    Mape,
    Mase,
    Crps,
    Wape,
    Smape,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Grid {
    pub sheet: String,
    /// A1 cell reference → node name.
    #[serde(default)]
    pub cells: NamedMap<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    /// `human` or `agent:<name>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_by: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}
