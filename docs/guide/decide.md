# Decide

Optimize decisions, sweep them, roll back decision trees and compare scenarios.

## Decision table and 2D simulation

```sh run
8ball decision-table templates/inventory-order.8ball.yaml --vars order_qty,express_option --output profit --points 5
8ball sim2d templates/futura-apartments.8ball.yaml --uncertain units_rented --outer 50 --inner 1000
```

The decision table runs every cell with the same seed. 2D simulation fixes the named *uncertainty* assumptions per outer draw and simulates the rest, so you can see how much the answer moves because of what you do not know.

Desktop: **Decisions → Decision table · 2D** sweeps one or two of the model's decisions (output, statistic, values per decision, trials, seed), colours the cells and marks the best one; below it, tick the uncertainty assumptions (the rest are variability) and set outer draws and inner trials to see P5/P50/P95 across outer draws of the inner mean, P5 and P95. Runs show a busy state (no progress stream).

## Tail risk: VaR, CVaR and max drawdown

Add `risk` to any output:

```yaml snippet
outputs:
  profit: { format: currency, risk: { confidence: 0.95 } }        # low values are bad
  cost:   { format: currency, risk: { confidence: 0.99, tail: upper } }  # high values are bad
```

`8ball run` then prints, for example, `VaR 95% (lower tail) = 67.29 · CVaR = 58.70`: in 95% of trials profit is at least 67.29, and in the worst 5% it averages 58.70. Both are in the output's units (not a positive loss amount). The same numbers appear in `--json`, the HTML report, MCP `run_simulation`, Python (`r["profit"].var`, `.cvar`) and the desktop **Results → Distribution** view. Outputs without `risk` are unchanged. Results are checked against the `empyrical` library (`oracles/gen_risk.py`).

CVaR can also drive optimization. With `risk` on the output, use `stat: cvar` as an objective, a requirement, or both:

```yaml snippet
optimize:
  objectives:
    - { maximize: { output: ret, stat: mean } }
    - { maximize: { output: ret, stat: cvar } }   # two objectives → mean-CVaR efficient frontier
  # or one objective with a floor on tail risk:
  # requirements: [{ output: ret, stat: cvar, op: ge, value: -5 }]
```

`8ball optimize` then prints the Pareto front, and `8ball decision-table --stat cvar` tabulates CVaR over a grid. Optima are checked against analytic answers. Tail statistics are noisy: prefer at least a few thousand `trials_per_candidate`.

For an output that varies over the timeline (a cash balance, a price), `risk` also reports max drawdown: the largest fall from a peak to a later period within one trial, as an absolute amount. It starts from the first period's value (a starting value before period 1 is not part of the path) and always measures falls, also for `tail: upper` outputs. `run` prints `max drawdown: mean … · P50 … · P95 … · P99 …` across trials; Python exposes `r["cash"].max_drawdown`. Percentage drawdown is not reported because paths can cross zero.

## Efficient frontier

`8ball frontier` shows the trade-off between two objectives as feasible, non-dominated points:

```sh run
8ball frontier templates/cvar-allocation.8ball.yaml --points 10 --html frontier.html
```

It optimizes each objective alone to find the range of the second, then optimizes the first under evenly spaced bounds on the second (epsilon-constraint) and drops infeasible and dominated points. The second objective is the model's second objective or, when there is one objective, the first requirement's statistic (`ge`/`gt` → maximize, `le`/`lt` → minimize). That requirement is replaced by the swept bound and its own value is swept too, so the frontier contains the model's current answer; other requirements and constraints apply to every point. Each point gets a seed derived from the run seed, so a sweep is reproducible. `--max-candidates` is per point (default 100) and `--trials` as in `optimize`. On `cvar-allocation` the point at CVaR ≥ −5 puts ≈ 0.636 in the risky asset (analytic 0.635). `--html` writes a self-contained page with an inline SVG chart; `--json` prints the points.

## Parallel CMA-ES islands

Single-objective CMA-ES evaluates one small generation at a time (4 + 3 ln n candidates), which leaves most cores idle. `islands: N` runs N independent CMA-ES populations in lockstep:

```yaml snippet
optimize:
  objectives: [{ maximize: { output: profit, stat: mean } }]
  islands: 4
```

or `8ball optimize MODEL --islands 4`. Every round simulates all islands' candidates as one parallel batch. Island 0 starts at the decisions' initial values, the others at random points from their own seeded random streams. Every 10 generations, each island's best point so far replaces the worst point of the next island's generation (a ring), with its step capped as for injected solutions. Each island restarts with a larger population as plain CMA-ES does. `max_candidates` is the total across islands (default 300), so each island gets about 1/N of it. The search runs one round at a time on fixed seeds, so a seed gives the same candidates and best solution with 1 thread or 10. Without `islands`, or with `islands: 1`, results are bit-identical to earlier versions. NSGA-II, Bayesian optimization and grid search ignore the setting and print a warning. In the desktop **Decisions → Optimize** view, the **Islands** field writes `optimize.islands` (1 removes it) and both **Optimize** and **Frontier** use it.

On a heavily loaded 10-core M4 (load average ≈ 90), at 300 candidates, four islands cut `cvar-allocation` from 1.26 s to 0.69 s and `segment-pricing` from about 0.70 s to 0.38 s (both about 1.8× faster). Both found the analytic optimum within the test tolerances.

## Decision trees

A model's `decision_tree` section describes staged choices: decision nodes choose an option, chance nodes branch with probabilities, end nodes pay off. `8ball tree` rolls it back to the best option at every decision, with each node's value and probability on the optimal path, the probabilities at which the policy changes, and the expected value of perfect information. Full syntax and rules: [model format](../../specs/tech-architecture/model-format.md#decision-tree-decision_tree).

```yaml skip nodes elided (…); the whole tree is templates/product-launch-decision-tree.8ball.yaml
decision_tree:
  root: plan
  criterion: expected_value   # { certainty_equivalent: { risk_tolerance: 1000 } } | { cvar: { alpha: 0.1 } }
  nodes:
    plan:
      decision:
        options: { test market first: test, launch now: market, license: licensed }
    market:
      chance:
        branches:
          - { p: prior_strong, child: strong }
          - { p: prior_moderate, child: moderate }
          - { p: prior_weak, child: weak }
    strong: { end: { payoff: profit_strong } }
    …
```

```sh run
8ball tree templates/product-launch-decision-tree.8ball.yaml
# => decision tree · expected value · value 352.5000 · expected value 352.5000
# policy:
#   plan: test market first
#   after_positive: launch
#   after_negative: license
# …
#   P(market → strong) = 0.3000: policy holds from 0.0000 to 0.3820
#     at 0.382031: plan: test market first → launch now; after_positive: launch → (not reached); …
# EVPI (outcome known before the first decision):
#   market                                254.2500
```

- **Criterion.** Expected value; a certainty equivalent with exponential utility (risk tolerance R: the value is −R ln E[exp(−X/R)]); or CVaR, the mean of the worst `alpha` share of outcomes. Payoffs are maximized.
- **Simulated payoffs and probabilities.** A payoff or probability can be a formula over the model (`profit_strong - test_cost`). Formulas that vary across trials are simulated with the model (`--trials`, `--seed`): probabilities enter at their mean, payoffs trial by trial, so the certainty equivalent and CVaR see the whole simulated distribution while expected value uses the payoff means. The root value comes with its Monte Carlo standard error. Probabilities that are formulas of fixed inputs (Bayes' rule in the template) are exact.
- **Break-even probabilities.** Each branch probability is swept from 0 to 1 with its siblings rescaled in proportion; the output lists the probabilities at which the optimal policy changes and how.
- **EVPI.** Per chance node, the value of knowing its outcome before the first decision; overall, of knowing every chance outcome, taken as independent. When the same uncertainty appears in several nodes (the market before and after a test), the overall figure overstates it: use the per-node values.
- **Templates.** `product-launch-decision-tree` (test market, launch now or license; Bayes-updated probabilities; checked by hand in its header) and `product-launch-decision-tree-simulated` (the same tree with simulated launch profits under a certainty equivalent).
- **Checks.** Rollback, policy, path probabilities, EVPI and break-even points match hand-solved fixtures as exact rationals (to 1e-9), including a textbook-style oil-wildcatter tree (drill, do not drill, or seismic test first: EV 22.5 with the test, EVPI 35 without it); simulated trees match the simulation means and the closed forms for normal payoffs (CE = μ − σ²/2R, CVaR of a normal) within Monte Carlo error (`crates/eightball-opt/tests/tree.rs`).
- **Desktop.** **Decisions → Tree** edits the tree (root, criterion, nodes and their options, branches, probabilities and payoffs; add and remove nodes) and rolls it back after every edit: the outlined tree shows each node's value with the optimal path highlighted and ★ on the chosen options, followed by the break-even and EVPI tables. A model without a tree offers a starter tree.

## Named scenarios

A model's `scenarios` section keeps variants of the model (a downturn, a price rise) in the same file instead of copies of it. Each scenario names the inputs and assumptions it changes; everything else is the base model's. Full rules: [model format](../../specs/tech-architecture/model-format.md#scenarios-scenarios).

```yaml snippet
scenarios:
  bear:
    description: New business grows more slowly and more customers churn.
    assumptions:
      new_business_growth:
        params: { mean: 0.20 }                                     # only the mean changes
      churn:
        dist: { type: beta_pert, min: 0.08, mode: 0.12, max: 0.20 }  # a new distribution
  higher_discount_rate:
    inputs:
      discount_rate: 0.12
```

```sh run
8ball scenarios templates/saas-dcf-scenarios.8ball.yaml --seed 1
# => SaaS DCF scenarios · 4 runs with common random numbers: seed 1, 10000 trials each
#
# bear — New business grows more slowly and more customers churn.
#   assumption new_business_growth (normal): mean 0.3 → 0.2
#   assumption churn: beta pert(min 0.05, mode 0.08, max 0.15) → beta pert(min 0.08, mode 0.12, max 0.2)
# …
# enterprise_value
#                                          [1]                       [2]  …
#   mean                                 49.64          27.27 (−22.37) *  …
8ball run templates/saas-dcf-scenarios.8ball.yaml --scenario bear --seed 1
8ball scenarios templates/saas-dcf-scenarios.8ball.yaml --pdf scenarios.pdf --xlsx scenarios.xlsx
```

- **Common random numbers.** `8ball scenarios` runs the base model and every scenario with the same seed (`--seed`, else the model's, else one drawn for all runs), trials and sampling. Each assumption draws from a random stream keyed by its name, and overrides never add or remove assumptions, so every run sees the same random numbers: differences between scenarios come from the overrides, not from sampling noise. A scenario's results are bit-identical to a run of the model edited by hand, and the base model's to the model without `scenarios` (`crates/eightball-store/tests/scenarios.rs`: Monte Carlo, Latin hypercube and Sobol; correlated, per-period and process assumptions).
- **Comparison.** The output is `8ball compare`'s ([compare scenarios](share-and-report.md#compare-scenarios)) with the base as the baseline: a difference marked `*` is beyond Monte Carlo error. That test treats the runs as independent; with common random numbers it is conservative, so a flagged difference is real and some real ones stay unflagged. `--json` adds each scenario's description and overrides in words.
- **One scenario.** `8ball run MODEL --scenario NAME` (with `--json`, `--out`, `--record`) and `8ball report MODEL --scenario NAME` run a single scenario; its receipt names the scenario, and `8ball replay` applies it again.
- **Reports.** `--pdf` writes the scenarios with their overrides, a comparison table per output, then each run's output sections as in the PDF report; `--xlsx` writes sheets Scenarios, Comparison (one row per output, statistic and run: value, difference from the base, its standard error and whether it is beyond Monte Carlo error), one statistics sheet per run (`1 base`, `2 bear`, …, as the report's Outputs sheet) and Run. `oracles/check_reports.py` re-reads both and matches every statistic to separate `run --scenario` runs.
- **Checks.** Unknown or reserved names are `E026` (`base` labels the base run), overrides that do not fit their assumption are `E027`, and a scenario that makes the model invalid reports the error at `scenarios.<name>.…`.
- **Template.** `saas-dcf-scenarios`: the SaaS DCF with bear, bull and higher-discount-rate scenarios.
- **Other surfaces.** MCP `run_scenarios` returns what `scenarios --json` prints; `run_simulation` and `write_report` take `scenario`, and `write_report` with `scenarios: true` writes the scenario PDF and/or workbook. Python: `Model.scenarios(trials=, seed=, sampling=)`, `Model.run(scenario=...)`, `Model.report(pdf=..., xlsx=..., scenarios=True)`. R: `eb_scenarios(model, seed = 1)` (a `comparison` data frame with one row per output, statistic and scenario), `eb_run(model, scenario = "bear")`, `eb_report(model, file, scenario = "bear")`.
- **Desktop.** **Decisions → Scenarios** lists the scenarios; add, rename (Enter) and delete them, give a description, override numeric inputs (blank keeps the base value), set assumption parameters (blank keeps the base parameter) or replace a distribution with the distribution editor (**Reset** removes the override). Edits are written to the model's `scenarios` section; lists, tables and text inputs are edited in the YAML. **Compare scenarios** runs the base and every scenario with the trials and seed of **Run settings** and shows one comparison table per output with the scenarios as columns; **Export PDF…** and **Export workbook…** write the scenario report.

## Scenario discovery

Which combinations of assumptions lead to a bad (or good) outcome? `8ball discover MODEL --output OUT --below X` (or `--above`), MCP `scenario_discovery` and Python `Model.discover` run PRIM: they shrink the ranges of the assumptions step by step towards the trials where the outcome happens and report each box's coverage (the share of those trials inside it) and density (how often the outcome happens inside it), with a suggested box of at most 3 restricted assumptions.

In the desktop app, **Decisions → Scenario discovery** asks for the output, below or above which threshold the outcome is interesting, the minimum coverage and the trials, and shows the suggested ranges in a sentence and the whole trajectory as a table.

## Value of information

What would it be worth to learn an uncertain quantity before deciding? `8ball voi MODEL --output OUT`, MCP `value_of_information` and Python `Model.value_of_information` compare the model's decision alternatives (continuous decisions on a grid of `levels` points) on the output's mean and report EVPI, the value of knowing every assumption, and EVPPI per assumption with its share of EVPI: research the assumption with the largest EVPPI first, and never pay more than EVPI.

In the desktop app, **Decisions → Value of information** asks for the output, whether to maximize or minimize its mean, the grid levels and the trials, and shows EVPI, EVPPI per assumption and each alternative's expected value with the best one marked. A model without decisions shows why there is nothing to compare. **Decisions → Tree** shows the EVPI of decision trees.
