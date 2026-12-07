# Story e33s02: The importer emits shared range inputs

**type:** perf · **risk:** P1 (3 BCP, importer output) · **context:** eightball-excel import/translate

## Requirements

#### MODIFIED: Excel import
- An aggregate's range of two or more cells (`SUM(A1:A9000)`) and a folded conditional
  aggregate's selected cells are written as one table input (one row of node references, the
  cells the list held, in the same order), named after the range, shared by every formula with
  the same cell list; the reader names it once (`SUM(sheet_a1_a9000_cells)`, named after the range with a `_cells` suffix).
- Shares, reasons and values identical; the report's `names` maps the range to the input as for
  lookup tables.

## Verification
- `cargo test -p eightball-excel` (tests updated for the new expression text);
- measure output identical on the first sample and the Ofgem sample; time and peak RSS
  before/after.
