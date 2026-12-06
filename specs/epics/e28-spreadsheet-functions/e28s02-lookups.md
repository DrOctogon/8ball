# Story e28s02: MATCH, 2-D INDEX, IFNA/NA and display-text fallbacks

**type:** feat · **risk:** P1 (5 BCP) · **context:** formula engine, Excel import

**Context:** INDEX/MATCH is the Ofgem workbooks' lookup (about 258,000 cells), mostly on text
keys over constant tables, and `IFERROR(x, "-")` is their largest own blocker in the
medium-sized workbooks (supervisor decision: extend the display-text rule to IFERROR/IFNA).

## Requirements

#### ADDED: Engine functions
- `MATCH(key, range, [type])` over a list or one-row/one-column table: type 1 (default, last
  value ≤ key, range sorted ascending), 0 (first equal), −1 (last value ≥ key, sorted
  descending); not found → NaN (#N/A). Constant ranges are checked for order (`E024`) as VLOOKUP's.
- `INDEX(range, row, [column])`: a table with row and column (truncated), a list or one-line
  table with one index; outside → NaN (#REF!).
- `IFNA(value, fallback)` (fallback when value is NaN), `NA()` (NaN).

#### ADDED: Import
- `MATCH` with a constant key (number, text, or text built from constants with `&`, `LEFT`,
  `RIGHT`, `MID`) over constant cells folds to the position (text: reported folded; Excel's
  case-insensitive equality, wildcards for exact match); other keys go to the engine (numeric keys;
  blank and text cells of the range are missing).
- `INDEX` with constant row and column folds to the cell; otherwise the engine `INDEX` on a
  table input (blank cells 0, text refused) where the row/column cannot leave the clipped table.
- `IFERROR`/`IFNA` with a text literal fallback import it as 0, reported approximated
  ("display text treated as 0"), as `IF`'s text branches.

## Steps

See `e28s02-tasks.yaml`.

## Verification Script

1. `cargo test -p eightball-formula --test excel_functions`
2. `cargo test -p eightball-excel --test import lookups`

## Acceptance

- Fixture values (not found, ties, approximate on sorted ranges, 2-D INDEX, INDEX/MATCH with
  formula keys) equal LibreOffice's to 1e-12.

## Out of scope

- XLOOKUP, wildcard MATCH on formula keys, text results of INDEX, INDIRECT/OFFSET.

## Risks

- IFNA catches every NaN (8ball has one missing value for #N/A, 0/0 and #NUM!) — documented.
