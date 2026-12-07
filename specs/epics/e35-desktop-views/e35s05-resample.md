# Story e35s05: Data → Resample

**type:** feat · **risk:** P3 (2 BCP, desktop) · **context:** desktop

**Context:** specs/parity.yaml listed the desktop as a gap for this capability (follow-up after e31).

## Requirements

#### ADDED: Desktop

**Data → Resample**: a data file and optional sheet, time and value columns, the target period (daily, weekly, monthly, quarterly, yearly), how to combine values (sum, mean, last, first, max, min) and the week's last day for weekly periods; a chart and a table of the resampled series (periods without values shown as missing), and **Export CSV…** (native save dialog; the CSV of `8ball data resample --out`).

- Same engine code as the CLI and MCP: MCP `resample_data` (`8ball data resample`) through `engine_call`.
- Plain-language labels, an empty state that says what to do, a `?` help that names the guide page,
  every control reachable by keyboard, errors shown in a `role="alert"` banner.

## Steps

See `e35s05-tasks.yaml`.

## Acceptance

- Playwright drives the view through the dev bridge and checks its result; no serious axe findings in the
  light theme, and the dark-theme sweep covers the view.
- specs/parity.yaml lists the desktop entry instead of the gap; docs/parity.md regenerated.
