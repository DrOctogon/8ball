//! # eightball-sim
//!
//! Monte Carlo runner: sampling (MC / LHS / Sobol), correlation (Iman–Conover, copulas),
//! vectorized model evaluation, results (statistics, certainty, capability, sensitivity),
//! precision control and reproducible run receipts.

pub mod analysis;
pub mod bootstrap;
pub mod correlate;
pub mod estimates;
pub mod forecasting;
pub mod linalg;
pub mod lint;
pub mod prim;
pub mod runner;
pub mod sobol;
pub mod tornado;

pub use runner::{
    AssumptionResult, Drawdown, Histogram, OutputResult, PERCENTILES, PeriodStats, Progress,
    Receipt, RiskResult, RunOptions, SimError, SimResult, StopReason, TextCategory, TextResult,
    histogram, run, run_scenario,
};
