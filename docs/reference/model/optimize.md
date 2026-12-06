# `optimize`

What `8ball optimize` and `8ball frontier` look for: objectives, constraints on decisions, chance requirements on outputs, the algorithm and its budget.

## Fields

One block of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `objectives` | list of `Objective` | required |  |
| `constraints` | list of string | optional | Expressions over decision variables, e.g. `marketing * 1000 <= 8000`. |
| `requirements` | list of `Requirement` | optional | Chance constraints on output statistics. |
| `algorithm` | `auto` \| `cma_es` \| `nsga2` \| `bayes` | default `"auto"` |  |
| `trials_per_candidate` | integer ≥ 0 | optional | Trials per candidate; `None` = adaptive. |
| `max_candidates` | integer ≥ 0 | optional | Total simulated candidates, shared by all islands. |
| `islands` | integer ≥ 0 | optional | Independent CMA-ES populations searched in lockstep with ring migration; `None` = 1. Single-objective CMA-ES only; other methods ignore it. |

### `Objective`

- `maximize`: `maximize`
- `minimize`: `minimize`

### `Requirement`

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `output` | string | required |  |
| `stat` | `mean` \| `median` \| `std` \| `variance` \| `min` \| `max` \| `percentile` \| `prob_above` \| `prob_below` \| `cpk` \| `z_total` \| `defects_ppm` \| `cvar` | required |  |
| `p` | number | optional |  |
| `threshold` | number | optional |  |
| `op` | `lt` \| `le` \| `gt` \| `ge` | required |  |
| `value` | number | required |  |

## Validation codes

| Code | Meaning |
|---|---|
| `E011` | No decisions or no objectives, an unknown output, a percentile without `p`, `prob_above`/`prob_below` without `threshold`, `cvar` without `risk` on the output, capability statistics without spec limits, an empty constraint, `trials_per_candidate` or `islands` below 1. |
| `W005` | `islands` with an algorithm that ignores them, or several objectives with `cma_es`. |

## Example

```yaml
schema: 8ball/v0
name: Optimize example
decisions:
  order_qty: { type: integer, min: 0, max: 200 }
assumptions:
  demand: { dist: { type: normal, mean: 120, sd: 30 } }
formulas:
  profit: 5 * MIN(order_qty, demand) - 2 * order_qty
outputs:
  profit: { risk: { confidence: 0.95 } }
optimize:
  objectives: [{ maximize: { output: profit, stat: mean } }]
  requirements: [{ output: profit, stat: cvar, op: ge, value: -50 }]
  max_candidates: 50
```

See also: [CVaR in optimization](../../guide/decide.md#tail-risk-var-cvar-and-max-drawdown), [islands](../../guide/decide.md#parallel-cma-es-islands), [optimization example](../../../specs/tech-architecture/model-format.md#optimization-example).
