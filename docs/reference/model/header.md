# `schema`, `name` and `description`

Every model file starts with its format identifier and a name. The description is optional.

## Fields

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `schema` | string | required | Format identifier. Must be `8ball/v0`. |
| `name` | string | required | Human-readable model name. Must not be empty. |
| `description` | string | optional | Free text shown in reports. |

## Validation codes

| Code | Meaning |
|---|---|
| `E001` | `schema` is not `8ball/v0`, or `name` is empty. |

## Example

```yaml
schema: 8ball/v0
name: Header example
description: The smallest useful model.
assumptions:
  demand: { dist: { type: normal, mean: 100, sd: 10 } }
outputs:
  demand: {}
```

The JSON schema of the whole file is `schema/8ball-v0.schema.json` (`8ball schema` prints it).
