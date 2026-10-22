# Spike: IronCalc as formula front end (ADR-0004)

Date: 2026-10-22 · Crate: `ironcalc_base` 0.9.1 · License: MIT OR Apache-2.0 · Dependency tree: 48 crates

## What was tested
`new_parser_english(sheets, defined_names, tables).parse(formula, ctx)` with 8ball node
names registered as defined names.

| Input | Result |
|---|---|
| `units_rented * rent_per_unit - operating_costs` | `OpSumKind{Minus, OpProductKind{Times, DefinedNameKind, DefinedNameKind}, DefinedNameKind}` |
| `IF(revenue > 0, NPV(0.08, revenue, revenue), MAX(1, 2))` | `FunctionKind{If, …}` with typed `Npv`, `Max` function ids |
| `undefined_thing + 1` | `NamedVariableKind{"undefined_thing"}` (unknown names are distinguishable) |
| `1 +* 2` | `ParseErrorKind{message: "Unexpected token: 'PRODUCT'", position: 0}` |

The first parse took about 110 µs and later ones about 5 to 20 µs, which is negligible because each formula is parsed once.

## Findings
- The parser is public and returns a plain AST (`Node`) with Excel's operator precedence, about 475 functions as an enum, ranges, arrays and comparisons.
- The evaluator is per-cell and per-model (scalar). It can't run vectorized over trials, so it doesn't meet the performance goal.
- Error `position` is often 0, so the linter will need its own error spans.
- The crate is pre-1.0 and its API may change.

## Decision
Use **IronCalc's lexer and parser only**, and lower its `Node` AST into 8ball's own typed
columnar IR inside `eightball-formula`. Our evaluator then implements a curated set of
functions over trial vectors. Pin `ironcalc_base = "=0.9.1"` and keep it behind the
`eightball-formula` crate boundary so it can be swapped for a hand-written parser if needed.
IronCalc's scalar evaluator stays available for free-form grid scratch cells later.
