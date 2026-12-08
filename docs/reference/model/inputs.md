# `inputs`

Deterministic constants: numbers, booleans, text, lists and tables. Formulas and distribution parameters read them by name.

## Fields

A map from a name to an entry of the form below.

A deterministic input constant.

- : 
- : 
- : 
- :  — Rows of numbers (all the same length), e.g. a lookup table for VLOOKUP/HLOOKUP.
- :  — A lookup table whose cells are numbers, names of other nodes (formulas, inputs, assumptions, decisions), read per trial, or text (`{ text: "…" }`): rows of the same length.
- : 

### `TableCell`

A cell of a [`InputValue::RefTable`].

- : 
- :  — Name of a node whose value fills the cell.
- `text` (string) — A text constant (`{ text: "Q1 2024" }`), returned or matched by INDEX, MATCH, VLOOKUP and HLOOKUP; a plain string is a node name.

Text cells: `MATCH`, `VLOOKUP` and `HLOOKUP` with a text key find the first text cell equal to it, ignoring case, with exact match only (`0` or `FALSE`; approximate match with a text key is error `E028`, and a key containing `*`, `?` or `~` finds nothing). A lookup whose returnable cells (the column or row a literal index picks, else every cell) are all text returns text; numbers and text among them is `E028`. Aggregates over a table read a text cell as an error.

## Validation codes

| Code | Meaning |
|---|---|
| `E002` | Invalid name: use letters, digits and `_`, start with a letter or `_`, not an A1 cell reference, not `TRUE`/`FALSE`. |
| `E003` | Name already used by another node (names are case-insensitive). |
| `E016` | A table with no rows or columns, rows of different lengths, or values that are not finite. |
| `E021` | A table cell names an unknown node. |
| `E024` | A table cell names a list, table or text. |
| `E025` | A table cell names a per-period value. |
| `W101` | The input is not used by any formula or distribution. |

## Example

```yaml
schema: 8ball/v0
name: Inputs example
inputs:
  price: 12
  regions: [10, 20, 30]
  rates: [[0, 0.1], [100, 0.2]]
  bands:
    - [0, { text: small }]
    - [100, { text: large }]
assumptions:
  units: { dist: { type: uniform, min: 0, max: 200 } }
formulas:
  rate: VLOOKUP(units, rates, 2)
  revenue: price * units * (1 - rate) + SUM(regions)
  band: VLOOKUP(units, bands, 2)
outputs:
  revenue: {}
  band: {}
```

See also: lookup tables in the [model format](../../../specs/tech-architecture/model-format.md#formula-language).
