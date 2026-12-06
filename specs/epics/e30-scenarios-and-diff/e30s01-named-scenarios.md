# Story e30s01: Named scenarios in the model file

**type:** feat · **risk:** P1 (5 BCP, model format + engine entry points + reports) · **context:** model, sim, store, cli, report

**Context:** Analysts copy a model to try a downturn or a price rise and then compare the copies by hand. A
`scenarios:` section keeps those variants in one file as overrides of the base, and `8ball scenarios` runs the
base and every scenario with common random numbers and compares them with the e25 comparison and reports.

## Requirements

#### ADDED: `scenarios:` model section

```yaml
scenarios:
  downturn:                          # scenario name: any non-empty text except "base"
    description: Occupancy falls and costs rise
    inputs:                          # input name -> new value (any input value)
      rent_per_unit: 480
    assumptions:                     # assumption name -> override
      units_rented:
        dist: { type: uniform_discrete, min: 25, max: 35 }   # replaces how it is drawn
      operating_costs:
        params: { mean: 16000 }      # replaces some parameters of its distribution or process
```

- `inputs`: an existing input's new value (number, boolean, list, table or text).
- `assumptions.<name>.dist`: a distribution that replaces the assumption's `dist`, `from_forecast`,
  `from_estimate` or `process`; `truncate`, `per_period` and correlations are kept.
- `assumptions.<name>.params`: parameters of the assumption's distribution (or process) by name, numbers or
  expressions; the others keep their base values. With `dist` too, they apply to the new distribution.
- Applying a scenario is a pure model edit: the base model with the overrides written in and no `scenarios`
  section. Overrides never add or remove assumptions, so names, order and random streams are unchanged.

#### ADDED: Validation codes (next free numbers after E025)

- `E026` scenario names and references: an empty name or `base` (reserved for the base run), an override of a
  name that is not an input (`inputs`) or not an assumption (`assumptions`), and an unknown scenario asked for
  on the command line or in a tool call.
- `E027` an override that does not fit its target: neither `dist` nor `params`, a parameter the distribution
  or process does not have, `params` on a `from_forecast`/`from_estimate` assumption (without `dist`).
- A scenario whose applied model has errors the base model has not (e.g. `params: { sd: -1 }`) reports them
  with their own codes at `scenarios.<name>.<path>`.

#### ADDED: Runs

- `8ball run MODEL --scenario NAME` runs one scenario (with `--json`, `--out`, `--record`); the receipt
  records `scenario` and `8ball replay` re-applies it.
- `8ball scenarios MODEL [--trials N] [--seed S] [--sampling M] [--json] [--pdf OUT] [--xlsx OUT]` runs the base
  and every scenario with the same seed (drawn once when neither the model nor `--seed` gives one), trials and
  sampling: common random numbers, since every assumption's stream is keyed by its name (`rng::stream_id`) and
  its Sobol dimension by its position, both unchanged by overrides. It prints each scenario's overrides in
  words and the e25 comparison (`eightball_store::compare`, base first): differences flagged beyond Monte Carlo
  error. `--pdf`/`--xlsx` write a scenario report reusing the e25 PDF and workbook code (comparison table, each
  run's output sections / statistics sheets).
- Library: `eightball_model::scenario::{apply, describe}`, `eightball_store::run_scenarios`,
  `eightball_report::{render_scenarios_pdf, render_scenarios_xlsx}`.

#### ADDED: Template

`templates/saas-dcf-scenarios.8ball.yaml`: the SaaS DCF with bear, bull and higher-discount-rate scenarios
(a new file, so `saas-dcf` stays bit-identical), registered in `eightball-templates` and the desktop gallery.

## Steps

See `e30s01-tasks.yaml`.

## Verification Script

1. `8ball scenarios templates/saas-dcf-scenarios.8ball.yaml --seed 1` lists the scenarios and flags the bear
   and bull enterprise-value means beyond Monte Carlo error.
2. `8ball run templates/saas-dcf-scenarios.8ball.yaml --scenario bear --seed 1 --json` equals (outputs_sha256)
   a run of the file with the bear overrides typed in by hand.
3. Every template: `8ball run --seed 7 --json` before and after the story; outputs identical.

## Acceptance

- Bit-identity tests: scenario = hand-edited model; base = model without `scenarios` (Monte Carlo, Latin
  hypercube and Sobol; one-draw and per-period assumptions; correlated assumptions).
- E026/E027 fixtures; `8ball validate --strict` passes for the new template; schema regenerated.
- The scenario PDF and workbook contain every compared statistic (text extraction / calamine in tests).

## Out of scope

- Scenario overrides of formulas, decisions, settings or correlations (settings must be common for common
  random numbers; formulas belong in the model). Paired (per-trial) significance tests for common random
  numbers: the e25 test is reused and is conservative for them.

## Risks

- Overriding an input with a value of another kind (number → table) can break formulas: caught when the
  scenario runs (formula compile), not by `validate` of the base model.
