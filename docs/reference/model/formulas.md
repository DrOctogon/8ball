# `formulas`

Excel-compatible expressions over named nodes. Each entry is a formula text; the function list is in [spreadsheet functions](../../guide/build-a-model.md#spreadsheet-functions).

## Fields

A map from a name to an entry of the form below.

Each entry is a string.

## Validation codes

| Code | Meaning |
|---|---|
| `E020` | Syntax error, an empty expression, an error literal. |
| `E021` | Unknown name, or a cell reference not mapped to a node. |
| `E022` | Circular reference without iterative calculation (or through a distribution parameter or per period). |
| `E023` | Unsupported function or construct; wrong `PREV`/`PERIOD` arguments. |
| `E023` | Also: a `TEXT` format outside the supported subset, or not a text literal. |
| `E024` | Wrong argument shape or kind: ranges of different sizes, unsorted constant lookup ranges, an index outside a constant range, text criteria. |
| `E025` | A per-period formula aggregates whole per-period rows. |
| `E028` | Mixed types: text where a number is needed (arithmetic, a numeric function, `<`/`>`), `=`/`<>` between text and a number, branches of `IF`/`IFS`/`CHOOSE`/`IFERROR`/`IFNA` of both kinds, text per period or in `PREV`, text as a distribution parameter. |
| `I101` | A circular reference solved by iteration. |
| `W102` | The formula is not used and is not an output. |

## Example

```yaml
schema: 8ball/v0
name: Formulas example
inputs: { rate: 0.1 }
assumptions:
  sales: { dist: { type: lognormal, mean: 100, sd: 20 } }
formulas:
  tax: IF(sales > 120, sales * rate, 0)
  net: ROUND(sales - tax, 2)
outputs:
  net: {}
```

See also: [formula language](../../../specs/tech-architecture/model-format.md#formula-language).
