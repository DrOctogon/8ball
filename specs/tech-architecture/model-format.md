# Model Format (`.8ball.yaml`) — Draft v0

Source of truth for every model. Human-readable, git-diffable, agent-writable, validated by a JSON Schema generated from Rust types (`eightball-model`, via `schemars`).

## Example (Futura Apartments-style)

```yaml
schema: 8ball/v0
name: Futura Apartments
description: Purchase decision for a 30-unit apartment complex.
units: { currency: USD }

settings:
  trials: 10000
  sampling: latin_hypercube   # monte_carlo | latin_hypercube | sobol
  seed: 999
  precision:                  # optional precision control
    confidence: 0.95
    targets:
      - { output: profit, stat: mean, relative_half_width: 0.01 }

inputs:                       # deterministic constants
  rent_per_unit: 500
  units: 30
  operating_cost: 15000

assumptions:                  # uncertain inputs
  units_rented:
    dist: { type: uniform_discrete, min: 20, max: 30 }
  rent_per_unit_actual:
    dist: { type: triangular, min: 450, mode: 500, max: 550 }
  operating_cost_actual:
    dist: { type: normal, mean: 15000, sd: 1500 }
    truncate: { min: 0 }

correlations:
  method: iman_conover        # iman_conover | gaussian_copula | t_copula | clayton_copula
  pairs:
    - [units_rented, rent_per_unit_actual, -0.6]

formulas:                     # Excel-compatible expressions over named nodes
  revenue: units_rented * rent_per_unit_actual
  profit: revenue - operating_cost_actual

outputs:
  profit:
    label: Net Profit
    format: currency
    certainty: { min: 0 }     # default certainty range shown in UI
    spec: { lsl: null, usl: null, target: null }   # process capability (optional)

decisions: {}                 # optimization decision variables (see below)
optimize: null

grid:                         # optional spreadsheet view mapping
  sheet: Model
  cells:
    B4: rent_per_unit
    B5: units_rented
    B8: profit

meta:
  created_by: human           # human | agent:<name>
  tags: [real-estate, template]
```

## Optimization block

```yaml
decisions:
  price:      { type: continuous, min: 400, max: 700, step: 5 }
  marketing:  { type: integer, min: 0, max: 10 }
optimize:
  objectives:
    - { maximize: { output: profit, stat: mean } }
    - { minimize: { output: profit, stat: std } }      # >1 objective → Pareto (NSGA-II)
  constraints:
    - "marketing * 1000 <= 8000"
  requirements:                                         # chance constraints on outputs
    - { output: profit, stat: percentile, p: 0.05, op: ge, value: 0 }
  algorithm: auto            # auto | cma_es | nsga2 | bayes
  trials_per_candidate: auto
```

## Forecast-backed assumption

```yaml
data:
  sales_history: { source: data/sales.parquet, time: month, value: units }
forecasts:
  sales_fc:
    series: sales_history
    horizon: 12
    methods: auto            # or explicit list: [holt_winters_mult, sarima, chronos_bolt]
    validation: { kind: holdout, size: 12 }
    metric: rmse
assumptions:
  next_year_sales:
    from_forecast: { forecast: sales_fc, aggregate: sum }   # stochastic paths → MC samples
```

## Timeline (multi-period models)

```yaml
timeline: { periods: 5, start: 2027 }      # or labels: [Q1, Q2, Q3, Q4]
assumptions:
  growth: { dist: { type: normal, mean: 0.3, sd: 0.08 }, per_period: true }   # fresh draw each period
  churn:  { dist: { type: beta_pert, min: 0.05, mode: 0.08, max: 0.15 } }       # one draw per trial
formulas:
  arr: PREV(arr, 10) * (1 + growth - churn)   # PREV(name, initial): previous period's value
  margin: MIN(0.35, -0.1 + 0.06 * PERIOD())   # PERIOD(): 1-based period number
  fcf: arr * margin
  ev: NPV(0.10, fcf)                          # inside aggregates a per-period name is the whole row
```

Rules:
- A formula is **per-period** if it uses a per-period name element-wise, or uses `PREV` / `PERIOD`. It is evaluated once per period.
- Inside aggregates (SUM, AVERAGE, MIN, MAX, PRODUCT, COUNT, MEDIAN, SUMPRODUCT, NPV, IRR, INDEX), a per-period name means **the whole row**, as with a spreadsheet range. Such formulas are evaluated after the period loop. To take an element-wise maximum inside a per-period formula, write `IF(x > 0, x, 0)` rather than `MAX(x, 0)`.
- A per-period formula cannot aggregate whole per-period rows (`share: r / SUM(r)` is error E025). Move the aggregate into its own formula; per-period formulas can't read it, because it depends on future periods.
- Per-period outputs report statistics for every period (fan chart). The headline statistics and the sensitivity analysis use the final period, and per-period assumptions enter sensitivity as their mean over periods.
- Not yet supported: correlating `per_period` assumptions, and Sobol attribution for them.

## Formula language

- Excel-compatible syntax and function names (SUM, IF, MAX, MIN, NPV, IRR, PMT, ROUND, LN, EXP, ABS, AND/OR, INDEX/lookup subset, etc.), plus vectors for time-indexed rows (`cashflow[t]`).
- Write formulas in YAML block style (`name: expr` on its own line). Inside a flow mapping `{ a: IF(x, 1, 0) }` the commas split the value, so quote it: `{ a: "IF(x, 1, 0)" }`.
- Names, not cell addresses, are canonical; the grid maps cells ↔ names.
- Statically typed (number, bool, text, vector); errors surfaced by the linter.

## Run receipt (`runs/<run-id>/receipt.json`)

```json
{
  "run_id": "01J…",
  "model_sha256": "…",
  "engine_version": "1.0.0-rc.1",
  "platform": "aarch64-apple-darwin",
  "rng": "philox4x32-10",
  "seed": 999,
  "trials": 10000,
  "sampling": "latin_hypercube",
  "block_size": 4096,
  "started_at": "…",
  "duration_ms": 412,
  "outputs_sha256": { "profit": "…" }
}
```

## Open questions

- Multi-file models (shared libraries of assumptions)? Proposed: `imports:` later.
- Time-indexed models: see `specs/archive/spikes/SPIKE-periods-axis.md` (`timeline:` proposal).
