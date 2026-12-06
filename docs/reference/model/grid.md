# `grid`

An optional spreadsheet view: maps A1 cells of one sheet to node names. Formulas can then use those cell references.

## Fields

One block of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `sheet` | string | required |  |
| `cells` | map of name → string | default `{}` | A1 cell reference → node name. |

## Validation codes

| Code | Meaning |
|---|---|
| `E013` | An invalid cell reference or an unknown node. |
| `W007` | A node mapped to more than one cell. |

## Example

```yaml
schema: 8ball/v0
name: Grid example
inputs: { rent: 500 }
assumptions:
  units: { dist: { type: uniform_discrete, min: 30, max: 40 } }
formulas:
  revenue: C4 * C5
outputs:
  revenue: {}
grid:
  sheet: Model
  cells: { C4: rent, C5: units, C6: revenue }
```
