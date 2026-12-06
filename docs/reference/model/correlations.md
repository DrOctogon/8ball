# `correlations`

Rank correlations between assumptions, applied with a copula. Per-period and process assumptions are correlated within each period.

## Fields

One block of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `method` | `iman_conover` \| `gaussian_copula` \| `t_copula` \| `clayton_copula` | default `"iman_conover"` |  |
| `pairs` | list of list of values | required | `[assumption_a, assumption_b, coefficient]` with coefficient in [-1, 1]. |
| `dof` | number | optional | Degrees of freedom for `t_copula`. |

## Validation codes

| Code | Meaning |
|---|---|
| `E008` | Unknown assumption, an assumption correlated with itself, a coefficient outside [-1, 1], a duplicate pair, `dof` ≤ 0. |
| `W003` | `dof` is set but the method is not `t_copula`. |
| `W106` | Two assumptions are correlated so strongly that they move almost as one. |

## Example

```yaml
schema: 8ball/v0
name: Correlations example
assumptions:
  oil: { dist: { type: normal, mean: 80, sd: 10 } }
  freight: { dist: { type: normal, mean: 20, sd: 3 } }
correlations:
  pairs: [[oil, freight, 0.6]]
formulas:
  cost: oil + freight
outputs:
  cost: {}
```
