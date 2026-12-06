# Story e30s02: Semantic model diff

**type:** feat · **risk:** P2 (3 BCP, store + CLI) · **context:** store, cli

**Context:** `8ball history diff` already lists per-node changes between history entries, as dotted JSON
paths. Reviewers of two model files (a colleague's copy, last quarter's version) need the same diff between
any two files, in sentences, covering every section.

## Requirements

#### ADDED: `8ball diff OLD NEW [--json]`

- Compares two model files (YAML, JSON or encrypted `.age`) semantically: formatting, comments and key order
  do not count. One line per change, `+` added, `−` removed, `~` changed, in plain language:
  - inputs: `Input rent_per_unit: 500 → 550`, `New input vacancy = 0.05`, `Removed input fee (was 20)`;
  - assumptions: distribution and parameters — `Assumption churn (beta pert): max 0.15 → 0.2`, or with a new
    family `Assumption churn: beta pert(min 0.05, mode 0.08, max 0.15) → triangular(…)`; truncation, label,
    per-period and process changes as `field: old → new`;
  - formulas (`Formula profit: revenue - costs → revenue - costs - tax`), outputs, decisions, forecasts,
    estimates, scenarios (`New scenario downturn (2 overrides)`);
  - settings one per field (`Setting trials: 1000 → 5000`);
  - data entries including `fetch` and each `prepare` step (`Data entry sales: prepare.2: (added) {…}`);
  - every other top-level field (name, description, timeline, correlations, optimize, decision tree, grid, meta).
- `--json`: `{ "old", "new", "counts": { "added", "removed", "changed" }, "changes": [{ "path", "kind",
  "section", "name", "summary", "detail" }] }`. `path`/`kind`/`detail` are the existing `history diff` fields.
- One diff engine: `eightball_store::model_diff` gains `section`, `name` and `summary`, recurses into lists
  element by element, and treats `settings`, `scenarios` and `estimates` per entry; `history diff` and the
  desktop History panel use it unchanged.

## Steps

See `e30s02-tasks.yaml`.

## Verification Script

1. `8ball diff templates/saas-dcf.8ball.yaml templates/saas-dcf-scenarios.8ball.yaml` lists the added scenarios
   (and the name/description/meta changes) and nothing else.
2. `8ball diff A B --json` on the fixture pair lists every change.

## Acceptance

- Fixture pairs (`crates/eightball-store/tests/fixtures/diff-*.8ball.yaml`) cover every section listed above
  and the test asserts the full list of summaries; identical models (reformatted) give no changes.

## Out of scope

- Line-level text diffs of formulas; three-way merge.

## Risks

- Long values are shortened to 60 characters in summaries; `--json` keeps the leaf detail.
