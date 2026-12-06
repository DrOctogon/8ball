# `timeline`

A multi-period axis (DCFs, budgets, cohorts). Without it a model is single-period. Formulas, assumptions with `per_period` and process assumptions then have one value per period.

## Fields

One block of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `periods` | integer ≥ 0 | required |  |
| `start` | number | optional | Label of the first period, e.g. 2027 (labels then count up by `step`). |
| `step` | number | optional |  |
| `labels` | list of string | optional | Explicit period labels (overrides start/step), e.g. ["Q1", "Q2", …]. |

## Validation codes

| Code | Meaning |
|---|---|
| `E014` | `periods` outside 1 to 10,000; `labels` not one per period; `per_period` or `process` on an assumption without a timeline. |
| `E025` | A per-period formula aggregates whole per-period rows, or a table cell names a per-period value. |

## Example

```yaml
schema: 8ball/v0
name: Timeline example
timeline: { periods: 5, start: 2027 }
inputs: { start_cash: 100 }
assumptions:
  growth: { dist: { type: uniform, min: 0.02, max: 0.08 }, per_period: true }
formulas:
  cash: IF(PERIOD() = 1, start_cash, PREV(cash) * (1 + growth))
outputs:
  cash: {}
```

See also: [timeline in the model format](../../../specs/tech-architecture/model-format.md#timeline-multi-period-models), [process assumptions](../../guide/build-a-model.md#price-and-rate-paths-process-assumptions).
