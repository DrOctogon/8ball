# Story e35s03: Decisions → Scenario discovery

**type:** feat · **risk:** P3 (2 BCP, desktop) · **context:** desktop

**Context:** specs/parity.yaml listed the desktop as a gap for this capability (follow-up after e31).

## Requirements

#### ADDED: Desktop

**Decisions → Scenario discovery**: output, the outcome of interest (below or above a threshold), minimum coverage, trials and seed; the base rate, the suggested box as sentences (assumption between min and max) with coverage and density, and the trajectory table (coverage vs density per box).

- Same engine code as the CLI and MCP: MCP `scenario_discovery` (`8ball discover`) through `engine_call`.
- Plain-language labels, an empty state that says what to do, a `?` help that names the guide page,
  every control reachable by keyboard, errors shown in a `role="alert"` banner.

## Steps

See `e35s03-tasks.yaml`.

## Acceptance

- Playwright drives the view through the dev bridge and checks its result; no serious axe findings in the
  light theme, and the dark-theme sweep covers the view.
- specs/parity.yaml lists the desktop entry instead of the gap; docs/parity.md regenerated.
