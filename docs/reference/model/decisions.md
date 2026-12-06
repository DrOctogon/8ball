# `decisions`

Decision variables for `8ball optimize`, `frontier` and `decision-table`. Each has a `type` and its range or values.

## Fields

A map from a name to an entry of the form below.

Optimization decision variable.

- `continuous`: `min`, `max`, `step`, `initial`
- `integer`: `min`, `max`, `step`, `initial`
- `discrete`: `values`
- `categorical`: `values`

## Validation codes

| Code | Meaning |
|---|---|
| `E010` | `min` ≥ `max`, `step` ≤ 0, `initial` outside [min, max], fewer than 2 values, duplicate values. |

## Example

```yaml
schema: 8ball/v0
name: Decisions example
decisions:
  order_qty: { type: integer, min: 0, max: 200, initial: 100 }
assumptions:
  demand: { dist: { type: normal, mean: 120, sd: 30 } }
formulas:
  profit: 5 * MIN(order_qty, demand) - 2 * order_qty
outputs:
  profit: {}
```

See also: [decide](../../guide/decide.md).
