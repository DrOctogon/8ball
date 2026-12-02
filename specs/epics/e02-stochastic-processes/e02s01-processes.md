# Story e02s01: Process assumptions

**type:** feat · **risk:** P0 (8 BCP, model-format and engine change) · **context:** domain

**Context:** Prices, rates and costs over a timeline are the most common hand-built construct in analyst Monte Carlo models, and the hand-built versions are easy to get wrong (missing the σ²/2 drift correction, Euler-stepping a mean-reverting rate). An assumption can now be a stochastic process whose value is a path over the model's periods.

## Requirements

#### ADDED: `process:` assumptions
An assumption sets exactly one of `dist`, `from_forecast` or `process`. A process needs a `timeline` and takes one value per period. Parameters are per period (one period = one step) and may be numbers or expressions, like distribution parameters.

| `type` | Parameters | Step from x to x' with a standard normal shock z |
|---|---|---|
| `gbm` | `start`, `drift`, `volatility` | x' = x · exp(drift − volatility²/2 + volatility·z) |
| `mean_reverting` | `start`, `mean`, `speed`, `volatility` | x' = mean + (x − mean)e^(−speed) + volatility·√((1 − e^(−2·speed))/(2·speed))·z |
| `jump_diffusion` | `start`, `drift`, `volatility`, `jump_rate`, `jump_mean`, `jump_sd` | x' = x · exp(drift − volatility²/2 − jump_rate·k + volatility·z + J), J = sum of N ~ Poisson(jump_rate) jumps each Normal(jump_mean, jump_sd), k = e^(jump_mean + jump_sd²/2) − 1 |

- `drift` is the expected growth rate per period: E[x_t] = start·e^(drift·t) for `gbm` and `jump_diffusion`.
- `mean_reverting` uses the exact Ornstein–Uhlenbeck transition, so any `speed` is valid.
- Period 1 holds the value after one step from `start` (the `PREV(x, start)` convention).

#### ADDED: Validation
- No timeline → `E014`. Both `process` and `dist`/`from_forecast` → `E006`. `truncate` with `process` → `E006`.
- Literal `volatility`, `jump_sd`, `jump_rate` < 0, `speed` ≤ 0, or `start` ≤ 0 for multiplicative processes → `E005`.

#### ADDED: Everywhere an assumption appears
Results (per-period fan statistics like other per-period values), HTML report assumption table, desktop model sheet (described, tagged "process"; edited as model text), MCP/Python via the model format.

## Decisions

- Per-period parameters, no `dt` field: one period is one step. Annual figures must be converted (monthly drift ≈ annual/12, volatility ≈ annual/√12). Documented.
- Exact discretization for all three types.
- The diffusion shock uses the model's sampling method (LHS/Sobol) per period, like `per_period` assumptions. Jump counts and sizes use independent Monte Carlo streams.

## Zoom-out

- `eightball-model::Assumption` — purpose: declares an uncertain input. Callers: validation, formula `Program::compile`, runner, report, desktop sheet, lint, tornado/Sobol/2D tools. Contract: `deny_unknown_fields`; exactly one source.
- `eightball-formula::Program` — purpose: compiles nodes, assigns phase (pre/periodic/post). Contract: per-period assumptions are `Phase::Periodic`; expression params are compiled per field.
- `eightball-sim::runner` — purpose: samples and evaluates blocks. Contract: results are a pure function of (seed, assumption, trial, period); existing models' outputs stay bit-identical.

No new dependencies.

## Steps

See `e02s01-tasks.yaml`.

## Verification Script

1. Model with `timeline: { periods: 12 }`, `price: { process: { type: gbm, start: 100, drift: 0.01, volatility: 0.05 } }`, output `price`.
2. `8ball run` — final-period mean ≈ 100·e^0.12 = 112.7; the per-period block shows a widening fan.
3. Remove `timeline` — `8ball validate` reports `E014`.
4. Open in the desktop app — the sheet shows "GBM process" and the run shows a fan chart.

## Acceptance

- GBM: mean and log-variance at period t match start·e^(drift·t) and volatility²·t (Monte Carlo error bounds).
- Mean-reverting: mean and variance match θ + (x₀ − θ)e^(−κt) and σ²(1 − e^(−2κt))/(2κ).
- Jump-diffusion: mean matches start·e^(drift·t); log-return variance per period matches volatility² + jump_rate·(jump_mean² + jump_sd²).
- Existing per-period templates produce bit-identical output hashes (seed 9, 3,000 trials).
- Project gates pass.

## Out of scope

- `dt` / annualized parameters, Heston and other stochastic-volatility models, multi-factor rate models, calibration of process parameters from data, desktop form editor for processes.

## Risks

- Users entering annual parameters with monthly periods — mitigated by docs and the `per period` wording in reports and the sheet.
