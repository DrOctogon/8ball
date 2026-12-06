# `outputs`

Tracked results (Crystal Ball "forecasts"). Each key names an existing input, assumption, formula or decision.

## Fields

A map from a name to an entry of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `label` | string | optional |  |
| `format` | `number` \| `currency` \| `percent` \| `integer` (nullable) | optional |  |
| `certainty` | `Bounds` (nullable) | optional | Default certainty range shown in the UI. |
| `spec` | `SpecLimits` (nullable) | optional | Process-capability specification limits. |
| `risk` | `Risk` (nullable) | optional | Report tail risk (VaR, CVaR; max drawdown for per-period outputs). |

### `Bounds`

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `min` | number | optional |  |
| `max` | number | optional |  |

### `SpecLimits`

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `lsl` | number | optional |  |
| `usl` | number | optional |  |
| `target` | number | optional |  |

### `Risk`

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `confidence` | number | default `0.95` | Confidence level, strictly between 0 and 1. |
| `tail` | `lower` \| `upper` | optional | Which tail is bad: `lower` for profit-like outputs, `upper` for cost-like outputs. |

## Validation codes

| Code | Meaning |
|---|---|
| `E004` | The key names no node; certainty `min` > `max`; risk `confidence` outside (0, 1); `lsl` ≥ `usl`. |
| `W001` | The model has no outputs (and no decision tree). |
| `W004` | Spec `target` outside [lsl, usl]. |
| `W103` | The output does not depend on any assumption. |

## Example

```yaml
schema: 8ball/v0
name: Outputs example
assumptions:
  profit: { dist: { type: normal, mean: 100, sd: 30 } }
outputs:
  profit:
    format: currency
    certainty: { min: 0 }
    risk: { confidence: 0.95 }
```

See also: [tail risk](../../guide/decide.md#tail-risk-var-cvar-and-max-drawdown), [outputs.*.risk](../../../specs/tech-architecture/model-format.md#tail-risk-outputsrisk).
