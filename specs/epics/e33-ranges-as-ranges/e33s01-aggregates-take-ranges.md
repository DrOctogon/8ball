# Story e33s01: Aggregates take range values

**type:** feature · **risk:** P1 (2 BCP, engine semantics) · **context:** eightball-formula program/func

## Requirements

#### MODIFIED: Formula language
- The list functions (SUM, PRODUCT, AVERAGE, MIN, MAX, COUNT, MEDIAN, STDEV, STDEV.S, STDEV.P,
  SUMPRODUCT, NPV's values, IRR, NETWORKDAYS' holidays) take a table input — constant, or with
  node references read per trial — as a range: its cells row-major, as a list.
- The result equals the same function over the cells listed one by one, bit for bit (same order,
  same fold).
- Existing models are unchanged.

## Verification
- Unit tests in eightball-formula: `SUM(t)` = `SUM(a, b, c)` bit for bit for a node-reference
  table (constant and per-trial cells), every list function over a table.
- Docs (`docs/reference`, model-format) describe it; `cargo test --workspace` (doc examples).
- Every template `8ball run --seed 7 --json` identical before/after.
