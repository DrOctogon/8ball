//! # eightball-stats
//!
//! Counter-based RNG (Philox4x32-10), uniform sampling (MC / LHS / scrambled Sobol),
//! the distribution gallery behind a single inverse-CDF interface, and descriptive statistics.

pub mod dist;
pub mod metalog;
pub mod rng;
pub mod sampling;
pub mod summary;

pub use dist::{Dist, DistError};
pub use sampling::UniformSource;
pub use summary::{Summary, certainty, max_drawdown, percentile, sort_finite, tail_risk};
pub mod cpg;
pub mod fit;
pub mod inference;
pub mod regress;
pub mod studentized_range;
