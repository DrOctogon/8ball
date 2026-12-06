# Writing 8ball models (YAML, schema 8ball/v0)

A model is one YAML document. Names are lower_snake_case identifiers and must not look like
spreadsheet cells (use `q_1`, not `q1`). Every name is unique across inputs, assumptions,
formulas and decisions.

```yaml
schema: 8ball/v0
name: Short title
description: One sentence.
units: { currency: USD }          # optional
settings: { trials: 10000, seed: 1, sampling: latin_hypercube }   # monte_carlo | latin_hypercube | sobol
inputs:            # known constants (numbers, lists of numbers)
  price: 25
  fixed_cost: 15000
assumptions:       # uncertain inputs
  units_sold:
    label: Units sold in year 1
    dist: { type: triangular, min: 800, mode: 1200, max: 2000 }
    truncate: { min: 0 }          # optional
formulas:          # Excel-like expressions over names
  revenue: units_sold * price
  profit: revenue - fixed_cost
outputs:           # what to report (formulas or assumptions)
  profit: { label: Profit, format: currency, certainty: { min: 0 } }
```

Distributions (`dist.type` and parameters; parameters may be numbers or expressions):
normal {mean, sd} · triangular {min, mode, max} · uniform {min, max} ·
lognormal {mean, sd} (arithmetic mean and sd) · beta_pert {min, mode, max} ·
beta {alpha, beta, min, max} · gamma {shape, scale, location} · weibull {shape, scale, location} ·
exponential {rate} · logistic {mean, scale} · student_t {midpoint, scale, dof} ·
pareto {location, shape} · max_extreme {mode, scale} · min_extreme {mode, scale} ·
johnson_su {gamma, delta, xi, lambda} (unbounded, skewed, heavy tails) ·
binomial {p, trials} · poisson {rate} · geometric {p} · negative_binomial {p, successes} ·
hypergeometric {successes, draws, population} · uniform_discrete {min, max} · yes_no {p} ·
metalog {quantiles: [[0.1, x10], [0.5, x50], [0.9, x90]], lower?, upper?} ·
custom {entries: [{value, weight} | {min, max, weight}]} ·
kde {data: <data entry> | values: [..], bandwidth?: scott | silverman | <kernel sd>} (smooth density from observed values) ·
mixture {components: [{weight, dist: {...}}, ...]} (weighted blend; components are not mixtures)

Formula functions: arithmetic + - * / ^, comparisons, IF, IFS, AND, OR, NOT, MIN, MAX, SUM,
AVERAGE, PRODUCT, COUNT, MEDIAN, SUMPRODUCT, STDEV, STDEV.S, STDEV.P, INDEX, CHOOSE, ABS, SQRT,
EXP, LN, LOG, LOG10, POWER, ROUND, ROUNDUP, ROUNDDOWN, INT, MOD, CEILING, FLOOR, NPV, IRR, PMT, PV,
FV, NPER, NORMSDIST, NORM.S.DIST, NA, IFNA. MATCH(key, range, [0|1|-1]) and INDEX(table, row, col)
work on list/table inputs. Dates are Excel serial numbers: YEAR, MONTH, DAY, DATE, EDATE, EOMONTH,
DAYS, WEEKDAY, NETWORKDAYS(start, end, [holidays list]). VLOOKUP/HLOOKUP(key, table, column, [approximate]) read a table
input written as rows (`rates: [[0, 0.1], [100, 0.2]]`); approximate match needs the first column
sorted ascending. SUMIF, SUMIFS, COUNTIF, COUNTIFS, AVERAGEIFS, MINIFS, MAXIFS take list/table
inputs or per-period values as ranges and numeric criteria: `SUMIFS(cash, year, ">=2029")`,
`COUNTIF(sales, ">" & floor)` (no text criteria).

Multi-period models: `timeline: { periods: 5, start: 2027 }`; formulas are evaluated per period;
`PREV(x, initial)` is last period's value, `PERIOD()` the period number; `NPV(rate, cash_flow)`
uses the whole row. Assumptions with `per_period: true` are redrawn each period.

Optimization (optional): decisions + optimize.
```yaml
decisions:
  order_qty: { type: integer, min: 100, max: 1000, step: 10 }
  supplier: { type: categorical, values: [local, overseas] }   # 1-based index in formulas
optimize:
  objectives: [{ maximize: { output: profit, stat: mean } }]    # stats: mean, median, std, percentile (p), prob_above/prob_below (threshold)
  constraints: ["order_qty * unit_cost <= 50000"]
  requirements: [{ output: profit, stat: prob_below, threshold: 0, op: le, value: 0.05 }]
```

Rules: every name used in a formula must be defined; no circular formulas; outputs must name
existing nodes; choose distributions whose ranges make physical sense (no negative prices or
counts — use triangular/lognormal/beta_pert or `truncate`).
