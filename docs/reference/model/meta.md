# `meta`

Free-form metadata: who created the model and tags. It does not change results.

## Fields

One block of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `created_by` | string | optional | `human` or `agent:<name>`. |
| `tags` | list of string | optional |  |

## Validation codes

None specific to this section.

## Example

```yaml
schema: 8ball/v0
name: Meta example
meta: { created_by: human, tags: [example] }
assumptions:
  demand: { dist: { type: normal, mean: 100, sd: 10 } }
outputs:
  demand: {}
```
