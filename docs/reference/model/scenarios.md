# `scenarios`

Named variants of the model: new input values and assumption overrides, run with common random numbers by `8ball scenarios`.

## Fields

A map from a name to an entry of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `description` | string | optional |  |
| `inputs` | map of name → `InputValue` | optional | New values of existing inputs. |
| `assumptions` | map of name → `AssumptionOverride` | optional | Overrides of existing assumptions. |

### `InputValue`

A deterministic input constant.

- : 
- : 
- : 
- :  — Rows of numbers (all the same length), e.g. a lookup table for VLOOKUP/HLOOKUP.
- :  — A lookup table whose cells are numbers or names of other nodes (formulas, inputs, assumptions, decisions), read per trial: rows of the same length.
- : 

### `AssumptionOverride`

How a scenario changes an assumption: a replacement distribution and/or some parameters of its distribution (or process). `truncate`, `per_period` and correlations are kept.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `dist` | `Distribution` (nullable) | optional | Replaces the assumption's `dist`, `from_forecast`, `from_estimate` or `process`. |
| `params` | map of name → `Param` | optional | Parameters by name (e.g. `mean`, `sd`); the others keep their values. |

## Validation codes

| Code | Meaning |
|---|---|
| `E026` | An empty name or `base`, an override of a name that is not an input or assumption, an unknown scenario name. |
| `E027` | An override with neither `dist` nor `params`, an unknown parameter, `params` on an assumption without parameters. |

## Example

```yaml
schema: 8ball/v0
name: Scenarios example
inputs: { price: 10 }
assumptions:
  units: { dist: { type: normal, mean: 100, sd: 10 } }
formulas:
  revenue: price * units
outputs:
  revenue: {}
scenarios:
  downturn:
    description: Fewer units at a lower price.
    inputs: { price: 9 }
    assumptions:
      units: { params: { mean: 80 } }
```

See also: [named scenarios](../../guide/decide.md#named-scenarios), [model format](../../../specs/tech-architecture/model-format.md#scenarios-scenarios).
