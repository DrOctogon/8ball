# Story e28s01: Conditional aggregates

**type:** feat · **risk:** P1 (5 BCP, engine + importer + fixtures) · **context:** formula engine, Excel import

**Context:** SUMIFS and its relatives gate about 1.48 million Ofgem formula cells with their
dependents (e15 spike, "Second sample"). An analyst writing a model by hand also wants
`SUMIFS(cost, year, ">=2027")` over list and table inputs.

## Requirements

#### ADDED: Engine functions
`SUMIF(range, criterion, [sum_range])`, `SUMIFS(sum_range, range1, criterion1, …)`,
`COUNTIF(range, criterion)`, `COUNTIFS(range1, criterion1, …)`,
`AVERAGEIFS(average_range, range1, criterion1, …)`, `MINIFS(min_range, range1, criterion1, …)`,
`MAXIFS(max_range, range1, criterion1, …)`.

- A range is a list input, a table input (cells row-major, also tables naming other nodes) or a
  per-period value (its row of periods). The ranges of one call have the same number of cells
  (`E024` when known at compile time, NaN otherwise).
- A criterion is a number or expression (equals), a text literal `"<op><number>"` with op one of
  `= <> < <= > >=` (`">=5"`, `"<>0"`, `"7"`), or `"<op>" & expression`; as in Excel the
  expression is turned into text and back, i.e. rounded to 15 significant digits. Other text
  criteria are `E024` (the engine is numeric).
- Numbers compare as LibreOffice compares them (equal within a relative 2⁻⁴⁸); NaN in a range
  (missing, an error) equals nothing, so it matches only `<>`; a NaN criterion gives NaN; a
  selected NaN value gives NaN.
- Nothing selected: SUMIFS/COUNTIFS 0, MINIFS/MAXIFS 0 (Excel), AVERAGEIFS NaN (#DIV/0!).

#### ADDED: Import
- Ranges must have one shape (SUMIF's `sum_range` is resized to its range's shape from its
  top-left cell, as Excel does); whole columns are clipped to the sheet's used area.
- A criterion whose outcome is known at import for every cell (constant criterion: literal,
  constant cell, `&` of constants; constant range cell) is evaluated at import with Excel's rules:
  numbers, text (case-insensitive; `*`, `?`, `~` wildcards), blank (`""`, `=`, `<>`); a blank
  criterion cell is 0. When every criterion is known, the call folds to `SUM`/`AVERAGE`/`MIN`/
  `MAX` of the selected numeric cells or a constant count; a text criterion makes the cell folded.
- Otherwise the call is the engine function over table inputs: criteria ranges keep blank and
  text cells as missing (a node `non_numeric_cell: NA()`), value ranges store them as 0 and a
  0/1 list input excludes them (and every criterion known at import) where the result depends on it.
- Refused ("criteria match not certain"): text that Excel may read as a number or date in a range
  with a numeric criterion, logical cells against criteria, a wildcard that could match a
  number's text (LibreOffice matches numbers, Excel only text), ordered text criteria
  (`">abc"`), text criteria on formula cells, a numeric criterion text that Excel may parse as a
  date, percent or currency. Formula cells holding text in a range: "text value".

## Steps

See `e28s01-tasks.yaml`.

## Verification Script

1. `cargo test -p eightball-formula --test excel_functions` (engine vs fixture).
2. `cargo test -p eightball-excel --test import conditional` (imported values vs LibreOffice).

## Acceptance

- Engine and import results equal LibreOffice's recalculated values to 1e-12 on
  `oracles/fixtures/excel_functions.json` and `crates/eightball-excel/tests/fixtures/conditional.xlsx`
  (ties, empty cells, text vs number criteria, no match).
- Templates bit-identical.

## Out of scope

- AVERAGEIF, SUMPRODUCT with conditions, array criteria (`{"a","b"}`), criteria on text values
  computed per trial.

## Risks

- Excel's number comparison tolerance is undocumented → LibreOffice's 2⁻⁴⁸ is used and the Ofgem
  cached values (saved by Excel) check it on real data.
