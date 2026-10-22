//! # eightball-store
//!
//! Local, git-like model history (snapshots, branches, recorded runs), structural model
//! diffs, result diffs, and attribution of result changes to individual model edits.

pub mod diff;
pub mod history;

pub use diff::{Change, ChangeKind, Explanation, explain, model_diff, result_diff};
pub use history::{Entry, History, OutputSummary, RunRecord, StoreError};
