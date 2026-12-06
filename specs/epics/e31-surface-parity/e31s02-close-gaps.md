# Story e31s02: Close the gaps the registry reveals

**type:** feat · **risk:** P2 (5 BCP, R, Python, MCP) · **context:** r, py, mcp

**Context:** The registry of e31s01 records the missing surfaces as `gap:`. The R package wraps eight
commands (run, report HTML, scenarios, diff, optimize, forecast, validate, template); the v3-v4 commands and
most analyses are missing. Python and MCP have small gaps (resampling a series, previewing a model's data
entry from Python).

## Requirements

#### ADDED: R

Wrappers in the `eb_*` style (`eb_exec` + JSON to data frames and lists, `raw` kept), each with a hand-written
Rd page and a testthat test (skipped without the binary, as today):

- reports: `eb_report(model, file)` writes PDF or Excel by the file's extension (`.pdf`, `.xlsx`), HTML
  otherwise;
- data: `eb_fetch`, `eb_data_refresh`, `eb_data_sources`, `eb_data_resample`, `eb_data_prepare`,
  `eb_data_preview`;
- statistics: `eb_test`, `eb_regress`, `eb_fit`, `eb_classify`, `eb_estimate_elasticity`, `eb_estimate_lift`;
- analyses: `eb_tornado`, `eb_sensitivity`, `eb_frontier`, `eb_decision_table`, `eb_sim2d`, `eb_discover`,
  `eb_bootstrap`, `eb_voi`, `eb_tree`;
- forecasting: `eb_reconcile`, `eb_forecast_hierarchy`;
- `eb_import_excel`, `eb_compare`, `eb_replay`, `eb_schema`.

Data arguments take a file path, a data frame or a numeric vector (written to a temporary CSV), as
`eb_forecast` does. No new R dependencies.

#### ADDED: MCP and Python

- MCP `resample_data` (`file`, `sheet`, `time`, `value`, `to`, `how`, `week_end`) returning the series as
  `8ball data resample --json`; Python `eightball.resample(path, to, how, ...)`; the MCP parity test lists it.
- Python `Model.preview_data(entry, steps=None, rows=None)` (MCP `prepare_data` with `entry`), as
  `8ball data preview`.

#### Recorded, not built

Desktop views for fit, scenario discovery, bootstrap, value of information, resampling and elicitation, and
elicitation on MCP/Python, stay `gap:` in the registry with the follow-up named.

## Steps

See `e31s02-tasks.yaml`.

## Acceptance

- `R CMD check` passes with every new wrapper tested; the registry lists the R entry points and the parity
  check passes.
- MCP and Python tests: `resample_data` equals `8ball data resample --json`; `preview_data` equals
  `8ball data preview --json`.

## Out of scope

- New desktop views (follow-ups recorded in the registry).
- R wrappers for machine setup and servers (keychain, model weights, MCP server, LAN sharing, history), which
  are `n/a` with a reason.
