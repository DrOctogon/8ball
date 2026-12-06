# `estimates`

Price elasticity or promotion lift estimated from a data entry each time the model runs. `from_estimate` assumptions draw from them.

## Fields

A map from a name to an entry of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `kind` | `elasticity` \| `lift` | required |  |
| `data` | string | required | Name of a `data` entry. |
| `units` | string | required | Units sold column. |
| `price` | string | optional | Price column (elasticity). |
| `promotion` | string | optional | Promotion flag column (non-zero = promoted); required for lift. |
| `depth` | string | optional | Promotion depth column, e.g. 0.2 for 20% off (elasticity). |
| `time` | string | optional | Date column (default: the data entry's `time`, else the first column of dates). |
| `seasonality` | `none` \| `month` \| `week` | optional |  |
| `holidays` | string | optional | Data entry of holiday dates: a 0/1 `holiday` term for the periods that contain one. |
| `trend` | boolean | optional | Lift: a linear trend in the baseline (default true). |
| `dip_periods` | integer ≥ 0 | optional | Lift: periods after each promotion measured as the post-promotion (pantry-loading) dip. |

## Validation codes

| Code | Meaning |
|---|---|
| `E012` | Unknown data or holidays entry, `price` missing for elasticity or `promotion` missing for lift, a field of the other kind, an unknown `from_estimate` parameter. |
| `E006` | `dist` together with `from_estimate` on an assumption. |

## Example

```yaml
schema: 8ball/v0
name: Estimates example
data:
  sales: { source: data/beauty-mascara-weekly-sales.csv, time: week }
estimates:
  mascara: { kind: elasticity, data: sales, units: units, price: price, promotion: promotion }
assumptions:
  elasticity: { from_estimate: { estimate: mascara, parameter: elasticity } }
outputs:
  elasticity: {}
```

See also: [price elasticity and promotion lift](../../guide/analyse.md#price-elasticity-and-promotion-lift).
