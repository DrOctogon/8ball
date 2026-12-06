# `units`

Model-wide units. Today only the currency used to format `format: currency` outputs.

## Fields

One block of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `currency` | string | optional |  |

## Validation codes

None specific to this section.

## Example

```yaml
schema: 8ball/v0
name: Units example
units: { currency: EUR }
inputs: { price: 12 }
assumptions:
  volume: { dist: { type: normal, mean: 100, sd: 10 } }
formulas:
  revenue: price * volume
outputs:
  revenue: { format: currency }
```

See also: [outputs](outputs.md).
