//! # eightball-sim
//!
//! Monte Carlo runner: sampling (MC / LHS / Sobol), correlation (Iman–Conover, copulas),
//! vectorized model evaluation, results (statistics, certainty, capability, sensitivity),
//! precision control and reproducible run receipts.

pub mod analysis;
pub mod correlate;
pub mod linalg;
pub mod runner;

pub use runner::{
    AssumptionResult, OutputResult, PERCENTILES, Progress, Receipt, RunOptions, SimError,
    SimResult, StopReason, run,
};
