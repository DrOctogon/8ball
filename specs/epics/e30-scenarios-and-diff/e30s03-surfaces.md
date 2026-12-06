# Story e30s03: Scenarios and diff on every surface

**type:** feat · **risk:** P2 (5 BCP, MCP, Python, R, desktop) · **context:** mcp, py, r, desktop

**Context:** Every capability is reachable from the model file, CLI, MCP, Python, R and desktop (v5 constraint).

## Requirements

#### ADDED: MCP

- `run_scenarios` (model or path, `trials`, `seed`, `sampling`, `decisions`): the scenarios with their
  descriptions and overrides in words, the common `seed`, and the e25 `comparison` (base first).
- `diff_models` (`old_path` or `old_model`, `new_path` or `new_model`): `counts` and `changes` as `8ball diff --json`.
- `run_simulation` and `write_report` take `scenario`; `write_report` with `scenarios: true` writes the scenario
  report (`pdf` and/or `xlsx`).

#### ADDED: Python

`Model.run(scenario=...)`, `Model.scenarios(trials=, seed=, sampling=)`, `Model.report(..., scenarios=True)`
and `eightball.diff(old, new)` (a `Model`, a path or model text each). The MCP parity test lists both tools.

#### ADDED: R

`eb_run(model, scenario = )`, `eb_scenarios(model, ...)` (a data frame of the comparison plus the raw JSON),
`eb_report(model, file, scenarios = TRUE)` (PDF/xlsx by extension) and `eb_diff(old, new)` (data frame of
changes), with Rd pages and testthat tests.

#### ADDED: Desktop

- **Decisions → Scenarios**: list of scenarios with add, rename, delete and description; per scenario, input
  overrides (a field per input, blank = base value) and assumption overrides (parameters, blank = base value,
  or a replacement distribution through the distribution editor); **Compare scenarios** runs `run_scenarios`
  (trials and seed from Run settings) and shows the comparison table (one per output, differences beyond
  Monte Carlo error flagged), reusing the History compare table; **Export PDF…** / **Export workbook…** of the
  scenario report (native save dialog).
- **History → Diff with…**: pick another model file (native dialog; a path field in the dev bridge) and show
  `diff_models` of it against the current model in sentences.
- Playwright tests with axe checks for both; the dark-theme axe sweep covers the Scenarios view.

## Steps

See `e30s03-tasks.yaml`.

## Acceptance

- MCP and Python tests: scenarios comparison equals the CLI's; diff equals `8ball diff --json`.
- R tests run when R and the binary are available.
- Playwright: edit a scenario in the view, compare, the bear scenario's mean flagged; History diff lists the
  added scenarios; no serious axe findings.

## Out of scope

- Scenario editing of formulas, decisions and settings (not in the format, e30s01).
