//! Run a model's base and every scenario with common random numbers, and compare them with the
//! run comparison ([`crate::compare`]), the base first.

use eightball_model::{Model, scenario};
use eightball_sim::{RunOptions, SimError, SimResult, run, run_scenario};
use serde::Serialize;

use crate::compare::{Comparison, compare};
use crate::history::RunRecord;

/// The base model or one scenario, with the model that ran and its result.
#[derive(Debug, Clone, Serialize)]
pub struct ScenarioRun {
    /// [`scenario::BASE`] for the base model.
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The overrides in words (empty for the base).
    pub overrides: Vec<String>,
    #[serde(skip)]
    pub model: Model,
    #[serde(skip)]
    pub result: SimResult,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScenarioComparison {
    /// Seed, trials and sampling shared by every run (common random numbers).
    pub seed: u64,
    pub trials: u64,
    pub sampling: eightball_model::Sampling,
    /// The base first, then the scenarios in model order.
    pub scenarios: Vec<ScenarioRun>,
    pub comparison: Comparison,
}

/// Run the base model and each scenario with the same seed, trials, sampling and decisions. Without
/// a seed in `opts` or the model, the base run draws one and the scenarios reuse it.
pub fn run_scenarios(model: &Model, opts: &RunOptions) -> Result<ScenarioComparison, SimError> {
    let base = run(model, opts)?;
    let same = RunOptions {
        trials: opts.trials,
        seed: Some(base.receipt.seed),
        sampling: opts.sampling,
        decisions: opts.decisions.clone(),
        cancel: opts.cancel,
        base_dir: opts.base_dir.clone(),
        ..Default::default()
    };
    let mut runs = vec![ScenarioRun {
        name: scenario::BASE.into(),
        description: model.description.clone(),
        overrides: vec![],
        model: model.clone(),
        result: base,
    }];
    for (name, s) in &model.scenarios {
        let (m, result) = run_scenario(model, name, &same)?;
        runs.push(ScenarioRun {
            name: name.clone(),
            description: s.description.clone(),
            overrides: scenario::describe(model, s),
            model: m,
            result,
        });
    }
    let records: Vec<(String, RunRecord)> = runs
        .iter()
        .map(|r| (r.name.clone(), RunRecord::from_result(&r.result)))
        .collect();
    let rc = &runs[0].result.receipt;
    Ok(ScenarioComparison {
        seed: rc.seed,
        trials: rc.trials_run,
        sampling: rc.sampling,
        comparison: compare(&records),
        scenarios: runs,
    })
}
