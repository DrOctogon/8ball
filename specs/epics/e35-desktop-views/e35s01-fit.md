# Story e35s01: Results → Fit to data

**type:** feat · **risk:** P3 (2 BCP, desktop) · **context:** desktop

**Context:** specs/parity.yaml listed the desktop as a gap for this capability (follow-up after e31).

## Requirements

#### ADDED: Desktop

**Results → Fit to data**: a data file (Browse… in the app, a path field in the dev bridge), an optional column, the ranking (Anderson–Darling, Kolmogorov–Smirnov, AIC, BIC); a table of the ranked fits (distribution, parameters, AD, KS, AIC, BIC) then the kernel density; **Use for assumption** replaces a chosen assumption's distribution with the selected fit.

- Same engine code as the CLI and MCP: MCP `fit_distribution` (`8ball fit`) through the app's `engine_call`.
- Plain-language labels, an empty state that says what to do, a `?` help that names the guide page,
  every control reachable by keyboard, errors shown in a `role="alert"` banner.

## Steps

See `e35s01-tasks.yaml`.

## Acceptance

- Playwright drives the view through the dev bridge and checks its result; no serious axe findings in the
  light theme, and the dark-theme sweep covers the view.
- specs/parity.yaml lists the desktop entry instead of the gap; docs/parity.md regenerated.
