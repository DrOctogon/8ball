# Story e01s02: Max drawdown for per-period outputs

**type:** feat · **risk:** P1 (3 BCP) · **context:** domain

**Context:** For an output that varies over the period timeline (cash balance, cumulative profit, price), analysts ask "how far could it fall from a peak?". A per-period output that declares `risk:` also gets the distribution of maximum drawdown across trials.

## Requirements

#### ADDED: Max drawdown per trial
For each trial's path over the periods, max drawdown is the largest decline from a running peak to a later value: `max over t of (max(x[0..=t]) − x[t])`, in the output's units (absolute, not a percentage). It is 0 for a path that never falls.

#### ADDED: Reported as a distribution across trials
Result field `risk.max_drawdown: { mean, p50, p95, p99 }`, present only when the output declares `risk:` and is per-period. Trials whose path contains NaN are excluded.

#### ADDED: Every interface shows it
CLI text and `--json`, HTML report, MCP, Python (`OutputStats.max_drawdown`), desktop Results view.

## Decisions (user-approved 2026-12-01)

5. Absolute decline in output units; percentages are undefined when paths cross zero. Gated on `risk:` like VaR, so existing results are unchanged.

## Zoom-out

Same modules and contracts as e01s01; additionally `runner::period_stats` receives row-major `trials × periods` values, which is the input here.

## Steps

See `e01s02-tasks.yaml`.

## Verification Script

1. Copy `templates/saas-dcf.8ball.yaml`, add `risk: {}` to a per-period output.
2. `8ball run model.8ball.yaml` — the output block shows a `max drawdown` line with mean, P50, P95 and P99, all ≥ 0 and non-decreasing P50 ≤ P95 ≤ P99.
3. `--json` — `risk.max_drawdown` is present on that output and absent on scalar outputs.
4. Desktop run shows the same numbers.

## Acceptance

- Per-path drawdown matches the NumPy reference (`max(maximum.accumulate(x) − x)`) on fixture paths to 1e-12.
- A deterministic rising path reports 0; a known path reports the hand-computed value.
- Project gates pass.

## Out of scope

- Percentage drawdown, drawdown duration, time-to-recovery, per-period drawdown charts.

## Risks

- Memory: uses the per-period matrix already held for fan statistics; no new allocation beyond one value per trial.
