# e15s00 spike — how much of a real workbook converts to an 8ball model

Time-boxed spike for e15 (Excel model import). Question: which share of real workbook formula cells
can be turned into 8ball nodes today, which additions buy the most, and what must be refused. The
answer decides the supported-function list and the slicing in `epic.yaml`.

## Method

- **Sample.** 27 public valuation and corporate-finance workbooks by Aswath Damodaran (NYU Stern,
  [spreadsheet page](https://pages.stern.nyu.edu/~adamodar/New_Home_Page/spreadsh.htm)): 4 `.xlsx`
  (the Ginzu valuation models, the capital-structure model) and 23 `.xls` converted to `.xlsx` with
  LibreOffice 26.8 (`soffice --headless --convert-to xlsx`). The workbooks are not committed (licence
  unknown); only aggregate measurements are (`spike/measurements.json`, `spike/check.json`).
- **Script.** `spike/measure.py` (throwaway; `uv run --with openpyxl --with pyyaml python ...`).
  openpyxl reads formula strings (shared formulas expanded) and, with `data_only=True`, the cached
  values. Formulas are tokenised by openpyxl's Excel tokenizer and parsed by a small Pratt parser with
  Excel precedence (negation above `^`, `%` postfix, left-associative `^`). 8ball's function list is
  parsed from `crates/eightball-formula/src/func.rs` (`enum Func`, 53 functions).
- **Per formula cell** it records functions, reference kinds (same-sheet cell, range, cross-sheet,
  whole column/row, defined name, structured table, external link, INDIRECT/OFFSET), array formulas,
  data tables (`TABLE()`/`t="dataTable"`), error literals, text literals, text comparisons, references
  to text constants, text-valued results (cached value is text), and cycles (Tarjan SCC over the cell
  dependency graph, ranges expanded).
- **Classification.** A cell is convertible in a scenario when none of its features block it:
  - (a) today's function set; the translator expands ranges inside SUM/AVERAGE/MIN/MAX/PRODUCT/COUNT/
    MEDIAN/AND/OR/XOR/IRR/NPV into node lists, SUMPRODUCT into a sum of products, 1-D INDEX into CHOOSE;
  - (b) (a) + the recommended functions (below);
  - (c) (b) + cross-sheet references (sheet-prefixed node names);
  - (d) (c) + text handling (switch folding, display blanks, text cells reported, see below);
  - (e) (d) + circular references solved by iteration.

  *Local* = the cell's own formula converts; *transitive* = the cell and every precedent convert, i.e.
  the node would compute. Transitive is the honest number.

## Headline (7,099 formula cells, 27 workbooks)

| Scenario | Local | Transitive |
|---|---:|---:|
| (a) today | 67.1% | **44.2%** |
| (b) + VLOOKUP, HLOOKUP, NORMSDIST, STDEV | 67.5% | 44.3% |
| (c) + cross-sheet references | 85.6% | **60.4%** |
| (d) + text handling | 95.7% | **72.3%** |
| (e) + iterated circular references | 99.6% | **99.6%** |

Not convertible in any scenario: 26 cells (0.4%), all external-workbook links in `wacccalc`.
Without iteration, 279 cells (3.9%) sit on cycles and refuse, and they gate another ~1,660 cells.

Constants referenced by formulas: 2,368 single-cell constants (these become `inputs`), 23,685
including cells inside lookup tables (country risk premiums, rating tables).

## Per workbook (local / transitive)

| Workbook | Formula cells | Constants (single-cell refs) | Now (a) | +functions (b) | +cross-sheet (c) | +text (d) | Refused without iteration | Top blockers today |
|---|---:|---:|---|---|---|---|---:|---|
| abandon | 12 | 5 | 83% / 75% | 100% / 100% | 100% / 100% | 100% / 100% | 0 | NORMSDIST 2 |
| apv | 800 | 371 | 70% / 28% | 72% / 28% | 88% / 48% | 95% / 54% | 39 | cross-sheet 165, text-value 51, circular 39 |
| capbudg | 214 | 40 | 100% / 100% | 100% / 100% | 100% / 100% | 100% / 100% | 0 | — |
| capstru | 1052 | 417 | 58% / 31% | 59% / 31% | 83% / 49% | 93% / 52% | 77 | cross-sheet 351, circular 77, text-value 64 |
| cfroi | 50 | 13 | 100% / 100% | 100% / 100% | 100% / 100% | 100% / 100% | 0 | — |
| ddm2st | 100 | 23 | 71% / 16% | 71% / 16% | 71% / 16% | 100% / 100% | 0 | text-literal 25, text-value 16, text-compare 4 |
| ddm3st | 143 | 16 | 26% / 8% | 26% / 8% | 26% / 8% | 100% / 100% | 0 | text-literal 101, text-compare 24, text-value 14 |
| distress | 94 | 14 | 100% / 100% | 100% / 100% | 100% / 100% | 100% / 100% | 0 | — |
| employeeoption | 19 | 11 | 53% / 47% | 53% / 47% | 53% / 47% | 68% / 53% | 6 | circular 6, text-compare 3, NORMSDIST 2 |
| eqmult | 38 | 21 | 79% / 79% | 79% / 79% | 100% / 100% | 100% / 100% | 0 | cross-sheet 8 |
| expand | 12 | 5 | 83% / 75% | 100% / 100% | 100% / 100% | 100% / 100% | 0 | NORMSDIST 2 |
| fcff2st | 107 | 34 | 31% / 17% | 31% / 17% | 31% / 17% | 100% / 100% | 0 | text-literal 60, text-value 32, text-compare 14 |
| fcff3st | 240 | 35 | 99% / 83% | 99% / 83% | 99% / 83% | 100% / 100% | 0 | text-value 1, text-literal 1, text-compare 1 |
| fcffginzu | 894 | 318 | 54% / 42% | 54% / 42% | 69% / 62% | 90% / 69% | 85 | cross-sheet 222, text-literal 203, circular 85 |
| fcffsimpleginzu | 1231 | 428 | 59% / 38% | 59% / 38% | 93% / 60% | 98% / 71% | 22 | cross-sheet 478, VLOOKUP 115, text-input 36 |
| fcffsimpleginzuCorona | 1063 | 309 | 70% / 32% | 70% / 32% | 94% / 52% | 98% / 64% | 22 | cross-sheet 299, VLOOKUP 77, circular 22 |
| fcffst | 27 | 12 | 78% / 41% | 78% / 41% | 78% / 41% | 100% / 100% | 0 | text-literal 4, text-value 3, text-compare 2 |
| lboval | 535 | 124 | 99% / 99% | 100% / 100% | 100% / 100% | 100% / 100% | 0 | text-value 2, text-literal 2, STDEV 1 |
| levbeta | 36 | 17 | 100% / 100% | 100% / 100% | 100% / 100% | 100% / 100% | 0 | — |
| model | 6 | 9 | 0% / 0% | 0% / 0% | 0% / 0% | 100% / 100% | 0 | text-compare 6, text-value 5, text-literal 5 |
| oplease | 26 | 15 | 96% / 96% | 96% / 96% | 96% / 96% | 100% / 100% | 0 | text-input 1, text-value 1 |
| optst | 16 | 8 | 88% / 75% | 100% / 100% | 100% / 100% | 100% / 100% | 0 | NORMSDIST 2 |
| project | 11 | 5 | 73% / 45% | 91% / 45% | 91% / 45% | 100% / 100% | 0 | NORMSDIST 2, text-compare 1 |
| ratings | 33 | 17 | 52% / 39% | 52% / 39% | 58% / 48% | 64% / 52% | 12 | circular 12, cross-sheet 4, VLOOKUP 2 |
| synergyvaluation | 36 | 27 | 100% / 100% | 100% / 100% | 100% / 100% | 100% / 100% | 0 | — |
| valenh | 36 | 22 | 100% / 100% | 100% / 100% | 100% / 100% | 100% / 100% | 0 | — |
| wacccalc | 268 | 52 | 45% / 16% | 45% / 16% | 75% / 55% | 84% / 78% | 42 (16 circular, 26 external) | cross-sheet 103, VLOOKUP 74, external link 26 |

## Functions vs support

| Function | Cells | In 8ball |
|---|---:|---|
| IF | 1635 | yes |
| VLOOKUP | 405 | **no** |
| SUM | 112 | yes |
| MIN | 20 | yes |
| NORMSDIST | 16 | **no** |
| MAX | 14 | yes |
| EXP | 10 | yes |
| AVERAGE | 9 | yes |
| LN | 8 | yes |
| HLOOKUP | 7 | **no** |
| ROUND | 7 | yes |
| IRR | 2 | yes |
| INT | 1 | yes |
| STDEV | 1 | **no** |

Damodaran's models use few functions; the blockers are structure (sheets, text, cycles), not
functions. VLOOKUP calls: 337 numeric key with approximate match (rating/spread tables, table on
another sheet in 236), 99 text key (country names, 13 exact), 7 HLOOKUP exact numeric.

Reference and feature counts (cells): same-sheet cell 6,932; cross-sheet 1,630; range 560 (all in an
aggregate or lookup argument; none in a scalar context); external link 26; text literal 407;
text-valued result 335; text comparison 266; reference to a text constant 137; error literal 4.
Absent from the sample: whole-column/row references, used defined names, structured table refs,
INDIRECT/OFFSET, array and dynamic-array formulas, data tables. (LibreOffice conversion of the `.xls`
files may have dropped data tables; the four native `.xlsx` files have none either.) Files store A1
references, so R1C1 never reaches the importer.

## Recommended function list for e15 (ranked by cells unlocked)

Greedy ranking on top of cross-sheet and text support (`greedy_function_ranking`):

1. **VLOOKUP** — 368 cells unlocked (405 use it). Approximate (sorted, default) and exact match;
   numeric keys first, text keys with text support.
2. **NORMSDIST** — 8 (16 use it); add `NORM.S.DIST(z, TRUE)` as the modern spelling.
3. **HLOOKUP** — 7.
4. **STDEV** — 1; add `STDEV.S` as the modern spelling.

Cheap with the same machinery but **not evidenced** by this sample: MATCH, 2-D INDEX, NORM.S.INV/
NORMSINV, NA/ISERROR. They should only go in if a second sample (e.g. FP&A or project-finance
templates) shows them; the conversion report makes missing ones visible in the meantime.

## Prototype translator and checks

`measure.py translate WORKBOOK SHEET!CELL...` walks the precedents of the chosen output cells and
writes a model: formula cells become `formulas`, referenced constants become `inputs`, blank
referenced cells become `inputs` of 0 (Excel reads them as 0), the outputs become `outputs`, the main
sheet's cells go into `grid.cells`. Expressions keep Excel syntax (8ball parses with IronCalc), so the
rewrite is references → names plus the range expansions above. Nested binaries are parenthesised.

**Round trip (rebuilt workbooks).** `measure.py fixtures` writes `spike/fixtures/futura-apartments.xlsx`
and `vision-research.xlsx` from the templates' `grid` maps (labels in column B, uncertain cells hold a
base value; nodes the templates keep off the grid get free cells: revenue C6, cure threshold C12,
nearsighted people now C14), imports them, then re-marks the template's uncertain cells with the same
distribution **and name** (sampling streams are keyed by node name, so the marking UI must let the user
name the cell; a distribution parameter that names another node is rewritten to that cell's node,
which pulls `patients_tested` back in). `8ball run --seed 1 --json`:

| Model | Output | Template `outputs_sha256` | Round trip |
|---|---|---|---|
| Futura Apartments | profit (mean 2487.73, P(>0) 0.905) | `1678626472cb…` | identical |
| Vision Research | gross_profit | `c0de80577b6d…` | identical |
| Vision Research | net_profit (mean 7.862, P(>0) 0.789) | `8b86cafd3d79…` | identical |

Other node names come from the row label: `profit` becomes `profit_or_loss_per_month`,
`gross_profit` becomes `gross_profit_if_approved`; results do not depend on them.

**Damodaran key outputs.** `measure.py check` translates the main sheet's key cell, runs it
deterministically and compares with Excel's cached value (`spike/check.json`):

| Workbook | Cell | Output | Nodes (formulas + inputs) | Relative error |
|---|---|---|---:|---:|
| capbudg | CapBudgWS!C54 | NPV | 181 + 40 | 4.6e-16 |
| capbudg | CapBudgWS!C55 | IRR | (same model) | 1.1e-15 |
| fcff3st | Sheet1!C68 | value of equity per share | 205 + 35 | 6.5e-16 |
| valenh | XMultFCFF!C35 | value of firm | 14 + 12 | 5.8e-16 |
| synergyvaluation | Sheet1!B38 | value of synergy | 35 + 25 | 3.9e-16 |
| distress | Sheet1!D37 | probability of distress (5 years) | 1 + 1 | 2.1e-15 |
| lboval | Sheet1!L76 | terminal value of equity | 289 + 127 | 1.8e-15 |
| fcffst | NewFCFFStableGrowth!F61 | value of firm | 9 + 15 | 1.1e-15 |
| eqmult | Sheet1!D27 | value of equity | 12 + 10 | 1.3e-15 |

All 9 match to well under 1e-9. `fcff3st` and `fcffst` convert only with **switch folding** (below),
which the prototype implements. One bug found on the way: names truncated after de-duplication
collided and silently swapped an input (4% error on `fcff3st`); the importer must de-duplicate after
truncation and validate that each cell maps to exactly one name.

## Design answers

- **Node names.** In order: defined name of a single cell; the nearest text label to the left in the
  same row, slugified (`[a-z0-9_]`, at most 40 characters, not a cell-like or TRUE/FALSE name); else
  `<sheet>_<A1>`. A label shared by several cells (a year row) gets the cell suffix (`fcff_e137`).
  Names from other sheets get the sheet slug as prefix. The grid keeps cell → node for the main sheet;
  the report lists every cell → node pair so nothing is lost.
- **Cross-sheet references.** Prefix node names with the sheet slug and import the precedent closure
  of the chosen outputs across sheets. The model's `grid` keeps one sheet (the outputs' sheet); other
  sheets' cells are listed in the report. This is the single biggest unlock (+16 points).
- **Ranges.** Expand inside aggregates to node lists (blank and text cells skipped, as Excel does),
  SUMPRODUCT to a sum of products, 1-D INDEX to CHOOSE. Lookup tables (VLOOKUP/HLOOKUP) need a 2-D
  constant table argument in the engine; a range of constants becomes one table input rather than
  hundreds of scalar inputs. A range in a scalar context (implicit intersection) is reported.
- **Constants.** Every constant a formula reads becomes an input, named as above; blank → 0. They are
  the cells the user then marks uncertain. Constants only inside lookup tables stay table data.
- **Text.** Four patterns, in order of cells: (1) display blanks such as `IF(year>n, " ", value)` —
  import the text branch as 0 and list the cell as *approximated* (Excel's SUM/NPV skip text, which
  equals 0 when the blanks trail the series, as they do here); (2) text-valued cells (labels copied
  by formula, warnings like "This beta is high", ratings) — not imported, listed as *presentation*
  unless an imported cell reads them; (3) switches `IF(B5="Yes", …)` against a constant text cell —
  fold into a boolean input `<switch>_is_yes` (prototyped, exact); (4) text-key lookups of a constant
  choice (country) — fold the lookup at import to a constant input and say so in the report.
- **Circular references.** Refuse by default: report every cycle with its member cells. 279 cells are
  on cycles (interest expense ↔ cost of debt ↔ rating) and gate ~1,660 more, so an opt-in iterative
  solve is worth a story: evaluate each cycle (SCC) per trial by fixed-point iteration with the
  workbook's own settings (`calcPr` iterate count, max change; Excel defaults 100 and 0.001), and
  report non-convergence per trial. Its acceptance is the iteration tolerance, not 1e-9.
- **Data tables, array/dynamic-array formulas, INDIRECT/OFFSET, external links.** Refuse and report.
  Data tables are what-if grids that 8ball replaces with its own sensitivity/decision tables.
- **Error literals.** `#N/A` → NaN with a report note (4 cells).

## Conversion report format

Written next to the model (`<model>.import.json`) and printed as a table; the import never drops a
cell silently. One entry per workbook formula cell or referenced constant that is not a plain
conversion:

```json
{
  "workbook": "fcffginzu.xlsx",
  "summary": { "formula_cells": 894, "converted": 618, "approximated": 12, "folded": 3,
               "presentation": 81, "refused": 180 },
  "cells": [
    { "cell": "Valuation Model!C12", "formula": "=IF(C11=\"Yes\",C9,C10)", "status": "folded",
      "node": "operating_lease_is_yes", "reason": "text switch C11 = \"Yes\" folded to a boolean input" },
    { "cell": "Cost of capital worksheet!D20", "formula": "=D18*(1-D19)", "status": "refused",
      "reason": "circular reference", "cycle": ["Cost of capital worksheet!D18", "…"] },
    { "cell": "Valuation Model!M5", "formula": "=IF(M2>10,\" \",L5*(1+M3))", "status": "approximated",
      "node": "revenues_m5", "reason": "text \" \" branch imported as 0" }
  ],
  "names": { "Valuation Model!C9": "revenues" }
}
```

Statuses: `converted` (not listed per cell, only counted), `approximated`, `folded`, `presentation`,
`refused`. Reasons are fixed phrases (`function VLOOKUP is not supported`, `reference to another
workbook`, `circular reference`, `data table`, `text value`, …) so the report can be grouped.

## Go / no-go

**Go.** Today's engine and IronCalc parser already carry 44% of cells end to end and every fully
same-sheet numeric model checked reproduces Excel to ~1e-15. Cross-sheet names and text handling are
importer work (no engine change) and lift that to 72%; one engine addition (lookup tables + four
functions) and opt-in cycle iteration take it to 99.6%. The only hard refusals in the sample are
external links.

Caveat: one author's models. They are function-light and structure-heavy; FP&A or operational
workbooks will likely need more functions (MATCH, INDEX, SUMIF, dates). The conversion report keeps
that visible; re-measure on a second sample before adding functions beyond the four.

## Proposed slicing

See `epic.yaml`: import core and report (same-sheet, today's functions) → cross-sheet and naming →
text handling → lookup tables and functions → iterated cycles → CLI → uncertain-cell marking →
MCP/Python/desktop surfaces.
