# Model file reference

One page per top-level section of a model file (`.8ball.yaml`, schema `8ball/v0`). Each page lists the fields with their types and defaults, the validation codes that apply, and a minimal model that passes `8ball validate --strict`. The field tables follow `schema/8ball-v0.schema.json`; a test fails when the schema has a section without a page.

| Section | Page |
|---|---|
| `schema` | [header.md](header.md) |
| `name` | [header.md](header.md) |
| `description` | [header.md](header.md) |
| `units` | [units.md](units.md) |
| `settings` | [settings.md](settings.md) |
| `timeline` | [timeline.md](timeline.md) |
| `inputs` | [inputs.md](inputs.md) |
| `assumptions` | [assumptions.md](assumptions.md) |
| `correlations` | [correlations.md](correlations.md) |
| `formulas` | [formulas.md](formulas.md) |
| `outputs` | [outputs.md](outputs.md) |
| `decisions` | [decisions.md](decisions.md) |
| `optimize` | [optimize.md](optimize.md) |
| `decision_tree` | [decision_tree.md](decision_tree.md) |
| `data` | [data.md](data.md) |
| `forecasts` | [forecasts.md](forecasts.md) |
| `estimates` | [estimates.md](estimates.md) |
| `scenarios` | [scenarios.md](scenarios.md) |
| `grid` | [grid.md](grid.md) |
| `meta` | [meta.md](meta.md) |

## Codes for every section

| Code | Meaning |
|---|---|
| `E002` | Invalid name: use letters, digits and `_`, start with a letter or `_`; not an A1 cell reference such as `AB12`, not `TRUE` or `FALSE`. |
| `E003` | A name is already defined in another section (names are case-insensitive). |

`8ball validate MODEL` prints errors (`E…`, exit 1), warnings (`W…`) and notes (`I…`); `--strict` also fails on warnings. The examples and rules are explained in the [user guide](../../guide/README.md) and the [model format](../../../specs/tech-architecture/model-format.md).
