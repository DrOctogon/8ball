# `settings`

How a run samples: number of trials, sampling method, seed, an optional precision stop and iterative calculation for circular formulas.

## Fields

One block of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `trials` | integer ≥ 0 | default `1000` | Number of trials (Crystal Ball default: 1000). |
| `sampling` | `monte_carlo` \| `latin_hypercube` \| `sobol` | default `"monte_carlo"` |  |
| `seed` | integer ≥ 0 | optional | Base seed. When absent a seed is drawn and recorded in the run receipt. |
| `precision` | `Precision` (nullable) | optional |  |
| `iteration` | `Iteration` (nullable) | optional | Iterative calculation: when set, formulas may form circular references, solved per trial by fixed-point iteration. Without it a circular reference is an error. |

### `Precision`

Precision control: stop early once confidence intervals are tight enough.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `confidence` | number | default `0.95` |  |
| `targets` | list of `PrecisionTarget` | required |  |

### `Iteration`

Excel's iterative calculation settings (names and defaults as in Excel's options).

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `max_iterations` | integer ≥ 0 | default `100` | Sweeps over a circular reference before giving up (Excel default: 100). |
| `max_change` | number | default `0.001` | Converged when no member changes by more than this between sweeps (Excel default: 0.001). |
| `initial` | map of name → number | optional | Start values of circular-reference members by formula name (others start at 0), e.g. a workbook's last calculated values, as Excel iterates from them. |

## Validation codes

| Code | Meaning |
|---|---|
| `E009` | Bad setting: `trials` below 1, `max_iterations` 0, `max_change` negative or not finite, an `initial` key that is not a formula or not finite, a precision `confidence` outside (0, 1), an unknown precision output, missing or non-positive half widths, a percentile target without `p` in (0, 1). |
| `I101` | Note: a circular reference is solved by iteration (with `iteration` set). |

## Example

```yaml
schema: 8ball/v0
name: Settings example
settings:
  trials: 5000
  sampling: latin_hypercube
  seed: 42
assumptions:
  demand: { dist: { type: normal, mean: 100, sd: 10 } }
outputs:
  demand: {}
```

See also: circular references in the [model format](../../../specs/tech-architecture/model-format.md#formula-language).
