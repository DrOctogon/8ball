# Story e35s04: Decisions → Value of information

**type:** feat · **risk:** P3 (2 BCP, desktop) · **context:** desktop

**Context:** specs/parity.yaml listed the desktop as a gap for this capability (follow-up after e31).

## Requirements

#### ADDED: Desktop

**Decisions → Value of information**: output, maximize or minimize its mean, grid levels per continuous decision, trials and seed; EVPI in the output's units, the expected value of each decision alternative (best marked), and EVPPI per assumption with its share of EVPI (what to research first). Models without decisions get an empty state that explains why.

- Same engine code as the CLI and MCP: MCP `value_of_information` (`8ball voi`) through `engine_call`.
- Plain-language labels, an empty state that says what to do, a `?` help that names the guide page,
  every control reachable by keyboard, errors shown in a `role="alert"` banner.

## Steps

See `e35s04-tasks.yaml`.

## Acceptance

- Playwright drives the view through the dev bridge and checks its result; no serious axe findings in the
  light theme, and the dark-theme sweep covers the view.
- specs/parity.yaml lists the desktop entry instead of the gap; docs/parity.md regenerated.
