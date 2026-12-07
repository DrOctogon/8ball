# Story e35s02: Results → Precision (bootstrap)

**type:** feat · **risk:** P3 (2 BCP, desktop) · **context:** desktop

**Context:** specs/parity.yaml listed the desktop as a gap for this capability (follow-up after e31).

## Requirements

#### ADDED: Desktop

**Results → Precision (bootstrap)**: output, method (resample one run's trials, or repeat the simulation with new seeds), samples, confidence, trials and seed (Run settings by default); a table per statistic (mean, median, std, P5, P95, min, max) of the estimate, standard error and confidence interval.

- Same engine code as the CLI and MCP: MCP `bootstrap` (`8ball bootstrap`) through `engine_call`.
- Plain-language labels, an empty state that says what to do, a `?` help that names the guide page,
  every control reachable by keyboard, errors shown in a `role="alert"` banner.

## Steps

See `e35s02-tasks.yaml`.

## Acceptance

- Playwright drives the view through the dev bridge and checks its result; no serious axe findings in the
  light theme, and the dark-theme sweep covers the view.
- specs/parity.yaml lists the desktop entry instead of the gap; docs/parity.md regenerated.
