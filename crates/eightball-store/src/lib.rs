//! # eightball-store
//!
//! Local, git-like model history (snapshots, branches, recorded runs), structural model
//! diffs, result diffs, side-by-side run comparison, scenario runs with common random numbers,
//! and attribution of result changes to individual model edits.

pub mod compare;
pub mod diff;
pub mod history;
pub mod scenarios;

pub use compare::{Comparison, compare, load_run, record_from_result_json};
pub use diff::{Change, ChangeKind, Explanation, explain, model_diff, result_diff};
pub use history::{Entry, History, OutputSummary, RunRecord, StoreError};
pub use scenarios::{ScenarioComparison, ScenarioRun, run_scenarios};
