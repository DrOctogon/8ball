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

## Second sample

Measured for e27s03 (after e27s01/s02) with the importer itself rather than the spike script:
`cargo run --release -p eightball-excel --example measure -- DIR [--iterate]`, every formula cell
of every sheet an output; *converted* = exact, *imported* = converted + approximated + folded,
*handled* = imported + presentation (the spike's "convertible"). `--functions` prints the function
histogram (it reproduces the spike's table above on the first sample).

- **Source.** Ofgem (the GB energy regulator), [energy price cap (default tariff) levels page](https://www.ofgem.gov.uk/energy-regulation/domestic-and-non-domestic/energy-pricing-rules/energy-price-cap/energy-price-cap-default-tariff-levels):
  the workbooks that compute the domestic price cap — cost allowances (wholesale, network
  electricity and gas, policy, smart metering, adjustment), levelisation, demand and losses, and
  the cap level models. Regulatory cost and tariff models: operations/finance, built by a team,
  heavy on lookups, conditional sums and dates — the opposite of Damodaran's small valuation
  models. Latest version of each of the 10 distinct models, downloaded 2026-12 (not committed;
  scratch copies only).
- **Terms.** [Ofgem copyright and disclaimer](https://www.ofgem.gov.uk/c-ofgem-2026): material on
  the site is Crown copyright unless otherwise indicated and may be used free of charge in any
  format or medium under the Open Government Licence (logos and third-party material excluded).
  Analysis and recording aggregate measurements is within that licence.

| Workbook | Formula cells | Converted | Imported | Handled |
|---|---:|---:|---:|---:|
| Annex 2 wholesale cost allowance | 541,893 | 7.6% | 7.9% | 28.3% |
| Annex 3 network cost allowance, electricity (v1.25) | 466,914 | 32.2% | 33.0% | 98.4% |
| Annex 3 network cost allowance, gas (v1.21) | 46,583 | 0.0% | 13.9% | 48.0% |
| Annex 4 policy cost allowance (v1.25) | 10,582 | 6.9% | 10.3% | 50.2% |
| Annex 5 smart metering and industry charges (v1.22) | 3,334 | 15.7% | 22.3% | 37.7% |
| Annex 8 adjustment allowance (v1.14) | 4,868 | 19.6% | 19.6% | 20.2% |
| Annex 9 levelisation and levelised cap levels | 33,680 | 30.5% | 37.5% | 64.6% |
| Default tariff cap level | 166,569 | 6.1% | 21.5% | 42.6% |
| Pre-levelised rates model (v1.30) | 164,079 | 5.7% | 20.2% | 43.7% |
| Supplementary workbook: demand and losses (v1.19) | 1,717,444 | 14.3% | 14.3% | 14.3% |
| **Total (3,155,946 cells)** | | **14.9%** | **16.9%** | **33.4%** |
| Mean of the 10 workbooks | | 13.9% | 20.1% | 44.8% |

With `--iterate` the numbers are identical: the sample has no circular references. The first
sample, measured the same way on the same code: 61.5% / 69.0% / 72.1% (converted / imported /
handled); with `--iterate` 74.7% / 88.2% / 91.2%; with `--iterate --ref-as-missing` 78.8% / 92.9%
/ 96.0%. The total is dominated by the three largest workbooks (data plumbing over half-hourly
and regional tables), hence the per-workbook mean.

Values (`--iterate` compares every imported cell with a numeric cached value): every imported
cell matches to 1e-6. As first measured, 22 of 979 cells in Annex 8, 108 of 33,083 in the
pre-levelised model and 108 of 35,849 in the cap level model did not: calamine 0.39 expands a
shared formula relative to the top-left of its `ref` range instead of the cell that holds it, and
these workbooks have shared formulas whose master is not that corner (`<f t="shared"
ref="F121:G131">` on G121; `ref="I131:AC132"` on O131), so derived cells read a shifted column.
Fixed in the importer (children are translated from their master cell, read from the sheet XML;
upstream report in `calamine-shared-formula-issue.md`): 955 of 955, 33,083 of 33,083 and 35,849
of 35,849 cells now match. Annex 8 imports 24 fewer cells (read through their correct references,
they depend on refused array formulas; the table above is after the fix); the other workbooks are unchanged.

Root reasons (cells; "via" = depends on such a cell):

| Reason | Own | Via precedents |
|---|---:|---:|
| SUMIFS not supported | 495,306 | 982,662 |
| text not read by an imported cell (presentation) | 519,340 | — |
| text value | 186,588 | 61,745 |
| INDEX with row and column | 91,911 | — |
| MATCH not supported | 73,872 | 12,312 |
| display text treated as 0 (approximated) | 64,366 | — |
| array formula | 42,026 | 25,961 |
| MONTH not supported | 16,416 | 45,144 |
| VALUE not supported | 12,312 | 53,352 |
| SUMIF / AVERAGEIFS / COUNTIF / COUNTIFS not supported | 1,895 / 192 / 96 / 48 | 0 / 0 / 96 / 0 |
| LEFT / ISBLANK / IFNA / XLOOKUP / NA / COUNTA not supported | 326 / 179 / 109 / 32 / 6 / 1 | 116 / 0 / 17 / 64 / 6 / 0 |
| range outside an aggregate | 420 | — |
| formula rejected by the 8ball engine | 40 | — |
| text switch folded / constant text key lookup folded | 277 / 3 | — |

Functions (formula cells calling each; a cell is listed once per reason above, so these counts
are larger):

| Function | Cells | In 8ball |
|---|---:|---|
| IF | 789,741 | yes |
| SUMIFS | 498,826 | **no** |
| MONTH | 333,311 | **no** |
| YEAR | 316,896 | **no** |
| INDEX | 258,534 | yes (1-D only in the importer) |
| MATCH | 258,534 | **no** |
| INDIRECT | 245,784 | **no** (refused by design) |
| TIME | 245,280 | **no** |
| SUM | 141,917 | yes |
| LEFT | 89,478 | **no** |
| IFERROR | 79,464 | yes |
| RIGHT | 45,945 | **no** |
| MID | 32,832 | **no** |
| VALUE | 30,780 | **no** |
| AND | 25,743 | yes |
| IFS | 25,730 | yes |
| AVERAGE | 22,160 | yes |
| ROUNDUP | 16,416 | yes |
| XLOOKUP | 8,240 | **no** |
| SUMIF | 5,787 | **no** |
| SUMPRODUCT | 1,074 | yes |
| ABS, ROUND, VLOOKUP, OR, INT, MIN | 990, 872, 194, 164, 125, 36 | yes |
| AVERAGEIFS, ISBLANK, WEEKDAY, IFNA, CONCATENATE, TEXT | 372, 289, 239, 191, 159, 144 | **no** |
| COUNTIF, TRANSPOSE, COUNTIFS, WORKDAY.INTL, NA, COUNTA | 96, 49, 48, 48, 6, 1 | **no** |

**Function list.** No function was added: every function this sample needs is missing from the
engine too (the importer already passes through everything the engine has). Candidates for a
later epic, by cells they gate: conditional aggregates over constant ranges (SUMIFS, SUMIF,
AVERAGEIFS, COUNTIF(S) — about 1.48 million cells with their dependents), MATCH with 2-D INDEX and XLOOKUP
(lookups on constant tables, as VLOOKUP now is), date parts (YEAR, MONTH, TIME, WEEKDAY,
WORKDAY.INTL — dates are serial numbers, so these are numeric), and IFNA/NA (cheap: `#N/A` is
already NaN). Text functions (LEFT, RIGHT, MID, VALUE, TEXT, CONCATENATE) and INDIRECT build keys
and references from text and need text values the engine does not have.

**Reading.** The two samples bracket the importer: Damodaran's hand-built valuation models import
at 88–93% with iteration; Ofgem's team-built regulatory workbooks at 17% (20% per workbook),
blocked by conditional sums and lookups over large data tables rather than by structure. The
second gap is in the engine's function set, and the first candidates are importer folds of
constant-table lookups and sums, as e15s04 did for VLOOKUP.

## After e28

Re-measured for e28s04 after the conditional aggregates (e28s01), MATCH / 2-D INDEX / IFNA and
display-text fallbacks (e28s02), date functions (e28s03) and the follow-up fix (sums of ranges
without numbers, literal MATCH keys). Same method as above: release build of the measure example,
`--iterate`, each workbook under `timeout 900` and `/usr/bin/time -l`. *Before* is the branch point
of e28 (v2 after the v5 scope, i.e. e27 with the shared-formula fix), measured on the same machine
the same day; *approximated* counts cells imported with an approximation (display text treated as
0, `#N/A` imported as NaN); *imported* = converted + approximated + folded (folded is under 0.1%
except Annex 8, 2.5% after: text criteria folded).

| Workbook | Formula cells | Converted | Approximated | Imported | Handled | Time, peak RSS |
|---|---:|---:|---:|---:|---:|---|
| Annex 2 wholesale cost allowance | 541,893 | 7.6% → 18.9% | 0.4% → 2.0% | 7.9% → 20.9% | 28.3% → 42.5% | 60 s, 1.15 GB → 101 s, 1.32 GB |
| Annex 3 network, electricity (v1.25) | 466,914 | 32.2% → 32.2% | 0.8% → 2.5% | 33.0% → 34.7% | 98.4% → 99.4% | 164 s, 1.39 GB → 110 s, 1.67 GB |
| Annex 3 network, gas (v1.21) | 46,583 | 0.0% → 0.0% | 13.9% → 16.0% | 13.9% → 16.0% | 48.0% → 48.9% | 1.3 s, 0.11 GB → 1.2 s, 0.11 GB |
| Annex 4 policy cost allowance (v1.25) | 10,582 | 6.9% → 7.0% | 3.4% → 12.9% | 10.3% → 20.0% | 50.2% → 50.1% | 0.6 s, 0.03 GB → 0.6 s, 0.04 GB |
| Annex 5 smart metering and industry charges (v1.22) | 3,334 | 15.7% → 42.3% | 6.6% → 44.9% | 22.3% → **87.2%** | 37.7% → 91.2% | 0.1 s, 0.02 GB → 0.1 s, 0.03 GB |
| Annex 8 adjustment allowance (v1.14) | 4,868 | 19.6% → 32.2% | 0.0% → 0.7% | 19.6% → 35.4% | 20.2% → 35.9% | 0.2 s, 0.02 GB → 0.2 s, 0.03 GB |
| Annex 9 levelisation and levelised cap levels | 33,680 | 30.5% → 32.3% | 6.7% → 45.6% | 37.5% → **78.2%** | 64.6% → 83.4% | 0.7 s, 0.10 GB → 1.4 s, 0.17 GB |
| Default tariff cap level | 166,569 | 6.1% → 6.1% | 15.4% → 15.8% | 21.5% → 21.9% | 42.6% → 52.3% | 8.1 s, 0.34 GB → 7.9 s, 0.35 GB |
| Pre-levelised rates model (v1.30) | 164,079 | 5.7% → 5.7% | 14.4% → 14.8% | 20.2% → 20.6% | 43.7% → 54.9% | 8.9 s, 0.33 GB → 7.6 s, 0.34 GB |
| Supplementary workbook: demand and losses (v1.19) | 1,717,444 | timed out | timed out | timed out | timed out | > 900 s, 2.50 GB → > 900 s, 7.23 GB (killed) |
| **Pooled, 9 measured workbooks (1,438,502 cells)** | | **15.5% → 20.0%** | **4.5% → 6.9%** | **20.0% → 26.9%** | **56.1% → 64.8%** | |
| Mean of the 9 workbooks | | 13.8% → 19.6% | 6.8% → 17.2% | 20.7% → 37.2% | 48.2% → 62.1% | |

The Supplementary workbook (53 MB .xlsx; 1,717,444 formula cells as counted for e27s03, when it
imported 14.3% / 14.3% / 14.3%) did not finish within 900 s on this machine either before or after
e28, so it has no e28 figures and is left out of the pooled rows; its peak memory at the kill rose
from 2.50 to 7.23 GB. Its SUMIFS mostly take their sum range from `INDIRECT` (245,280 cells) and
wildcard criteria built from text (`"*_"&…&"_*"`), which e28 does not import. Counting it at its
e27 shares, the 10-workbook pooled imported share is 16.9% → 20.0%.

**Values.** Every compared cell matches the workbook to 1e-6: 0 mismatches of 361,685 imported
cells with a numeric or date cached value after (0 of 263,267 before); no iterated cells (no
cycles). Approximated cells are compared too where their cached value is a number; a cell showing
its display-text fallback caches text and is not compared.

**Target.** The e28 target, above 60% imported on Ofgem, is **not reached** pooled (26.9% of the 9
measured workbooks, of which 20.0 points converted exactly and 6.9 approximated; 20.0% with the
Supplementary workbook at its e27 share) nor on the per-workbook mean (37.2%: 19.6 exact, 17.2
approximated). Two workbooks pass it: Annex 5 (87.2%: 42.3 exact, 44.9 approximated) and Annex 9
(78.2%: 32.3 exact, 45.6 approximated) — in both more than half of the imported share is
approximated, nearly all "display text treated as 0" (`IFERROR(…, "-")` fallbacks). The functions
named in the e27 list are no longer blockers (SUMIFS, SUMIF, COUNTIF(S), AVERAGEIFS, MATCH, 2-D
INDEX, MONTH, IFNA, NA all at 0 refused cells); the cells they gated mostly now stop at the next
blocker below, chiefly text.

Remaining blockers after e28 (cells in the 9 workbooks; own / via precedents):

| Reason | Own | Via precedents | Before (own / via) |
|---|---:|---:|---:|
| text value (formula cells whose result is text: labels, keys built with `&`) | 238,552 | 40,615 | 186,588 / 61,769 |
| LEFT not supported (Annex 2, reached now that MATCH and MONTH import) | 74,198 | 116 | 326 / 116 |
| array formula | 42,476 | 30,285 | 42,026 / 25,985 |
| VALUE not supported | 12,312 | 41,040 | 12,312 / 53,352 |
| XLOOKUP not supported | 8,240 | 16,480 | 32 / 64 |
| unsupported construct (`INDIRECT` inside `INDEX`/`MATCH`) | 504 | 264 | — (were "INDEX with row and column") |
| range outside an aggregate | 420 | — | 420 |
| ISBLANK not supported | 179 | — | 179 |
| text lookup key | 53 | — | — |
| COUNTA not supported | 1 | — | 1 |

Not blockers: presentation (text not read by an imported cell) 546,403 (519,178 before), handled;
folded 400 (280). Plus the Supplementary workbook's time-out (performance) and its `INDIRECT`
ranges (refused by design).

**First sample** (`/tmp/e15-core-xlsx`, 27 workbooks, 7,099 formula cells), before → after:

| Mode | Converted | Imported | Handled | Values |
|---|---:|---:|---:|---|
| default | 61.5% → 61.5% | 69.0% → 69.0% | 72.1% → 73.0% | (not compared without `--iterate`) |
| `--iterate` | 74.7% → 74.7% | 88.2% → 88.2% | 91.2% → 91.3% | 6,140 of 6,140 → 6,145 of 6,145 imported, 225 of 225 iterated |
| `--iterate --ref-as-missing` | 78.8% → 78.8% | 92.9% → 92.9% | 96.0% → 96.1% | 6,477 of 6,477 → 6,482 of 6,482 imported, 264 of 264 iterated |

With `--iterate`, 10.6% of the cells are approximated and 2.9% folded, unchanged. Unchanged
import, more handled: display-text cells refused only through their precedents are now
presentation when nothing imported reads them (`ddm3st` +6, `fcffginzu` +55 without `--iterate`);
five more cells have a cached value to compare (date-valued results now count). Zero value
mismatches.

## After e29

Re-measured for e29s03 after the importer fixes (e29s01) and the engine change (e29s02). Same
method as "After e28": release build of the measure example, `--iterate`, each workbook under
`/usr/bin/time -l` (now `timeout 600`). *Before* is the e29 branch point (v2 after e28) measured on
the same machine the same day. The measure outputs (shares, reasons, value comparison) are
**byte-identical** before and after for every workbook that finished before (diff of the outputs),
and for the first sample.

**Where the time went (profiled with `sample` on a release build with debug symbols).**
- `import`: the outputs given by the measure (every formula cell, 1.7 million for the
  Supplementary workbook) were de-duplicated with `Vec::contains`, quadratic: half of the 8.5 s of
  the default tariff cap workbook. `build` checked every input cell against that list the same way.
  Both now use a hash set.
- Translation: `INDEX` over a line and `NETWORKDAYS` scanned the whole range for text in every
  formula; Annex 2 spent 27,500 of 44,000 samples there (re-scanning the same ranges in thousands of
  shared formulas). Whether a range holds text is now memoized per range. Cell values are kept in an
  Fx-hashed map (`rustc-hash`, already in the dependency graph) instead of SipHash: translation looks
  up every cell of every range it reads (the Supplementary workbook's `SUMIFS` over long criteria
  ranges).
- Memory peaks in `build` and the engine compile (the model and report strings, the cell graph) and
  is not reduced by e29: per-cell `Piece`s, one copy of the formula text in the report and one in
  the translation, node-name strings in the expressions.

| Workbook | Formula cells | Time, peak RSS before | After |
|---|---:|---|---|
| Annex 2 wholesale cost allowance | 541,893 | 112 s, 1.13 GB | 18 s, 1.32 GB |
| Annex 3 network, electricity (v1.25) | 466,914 | 118 s, 1.54 GB | 19 s, 1.30 GB |
| Annex 3 network, gas (v1.21) | 46,583 | 1.2 s, 0.12 GB | 5.7 s, 0.11 GB* |
| Annex 4 policy cost allowance (v1.25) | 10,582 | 0.2 s, 0.04 GB | 1.1 s, 0.04 GB* |
| Annex 5 smart metering and industry charges (v1.22) | 3,334 | 0.1 s, 0.03 GB | 0.4 s, 0.03 GB* |
| Annex 8 adjustment allowance (v1.14) | 4,868 | 0.2 s, 0.03 GB | 0.9 s, 0.03 GB* |
| Annex 9 levelisation and levelised cap levels | 33,680 | 1.6 s, 0.18 GB | 1.4 s, 0.18 GB* |
| Default tariff cap level | 166,569 | 8.9 s, 0.35 GB | 5.5 s, 0.35 GB* (3.9 s, 0.35 GB alone) |
| Pre-levelised rates model (v1.30) | 164,079 | 7.9 s, 0.35 GB | 16.5 s, 0.32 GB* |
| Supplementary workbook: demand and losses (v1.19) | 1,717,444 | > 900 s, 7.23 GB (killed, "After e28") | 281 s, 8.88 GB (first fix only); 416 s*, 6.35 GB (all) |

\* Measured while `cargo test --workspace` and the Supplementary run used the machine: the small
workbooks' times are inflated by contention (the default tariff cap workbook took 3.9 s alone,
8.5 s before); their outputs are identical.

The Supplementary workbook finishes for the first time (with the first fix alone, the quadratic
output checks, in 281 s on a less loaded machine; with all e29s01 fixes in 416 s wall, 276 s CPU,
under the load above, peak 6.35 GB; identical outputs): 490,578 cells converted (28.6%), 490,770 imported (28.6%), 490,932 handled
(28.6%) of 1,717,444, and **all 490,770 imported cells match the workbook** (1e-6), no iterated
cells. Peak memory 6.35 GB (7.23 GB at the kill before, without finishing).

**Targets.** Not met. The full Ofgem measure takes about 6 minutes in total (the Supplementary
workbook about 4.7 of them, Annex 2 and 3 18–19 s each), against under 2 minutes; peak memory is
under 1 GB for 7 of the 10 workbooks, 1.3 GB for Annex 2 and 3 and 6.4 GB for the Supplementary
workbook, against 1 GB. Before e29 the measure did not finish at all (> 15 minutes on the
Supplementary workbook alone). What is left: memory in the cell graph and model strings (shared
range pieces instead of one `Piece` per cell, no duplicate formula text, interned node names), and
translation time of `SUMIFS` over long criteria ranges (each cell re-evaluates its criteria over the
whole range; a per-range, per-criterion cache would remove most of it). The engine target is met:
100,000 formulas over 10,000 trials in 7 s and 143 MB.

**Engine** (e29s02): a generated model of 100,000 formulas (`oracles/gen_large_model.py`: 100
chains of 1,000 formulas over 10 normal assumptions, five outputs) runs 10,000 trials in 8.9 s with
a 4.06 GB peak before and 7.0 s with 143 MB after (`8ball run --json`, 0.5 s of it loading and
compiling). Blocks of 4,096 trials kept every node's values until the end of the block; single-period
models without iterated cycles now drop them after the node's last reader. Results bit-identical:
the benchmark's JSON and all 34 templates' `run --seed 7 --json` (without the run id) are identical
before and after. Evaluation itself is still a tree walk allocating a vector per node and block
(about 6.5 ns per node and trial, mostly allocation); a compiled instruction list with reused
buffers and more parallel blocks are the next steps if needed.

## After e29s04

Follow-up to e29s03 on the two remaining importer costs. Same method (release build of the measure
example, `--iterate`, each workbook alone under `timeout 600` and `/usr/bin/time -l`). *Before* is
v2 after e29 (`bc9d952`) measured on the same machine the same day; the measure outputs (shares,
reasons, value comparison) are **byte-identical** before and after for all 10 Ofgem workbooks and
for the first sample (27 workbooks; also identical to the e29s03 record).

**Changes.**
- Conditional aggregates (`SUMIFS`, `COUNTIFS`, …): the scan of a criteria range under a criterion
  (which cells it selects, whether some depend on the trial, or why it is refused) is memoized per
  (range, clipped size, criterion), and the value range's classification (number, logical, other,
  up to the first refused cell) per (range, clipped size). The cached results are the ones the scan
  returned, refusal reason included, so outcomes are unchanged. On the Supplementary workbook
  1,227,050 of 1,227,140 criteria scans are cache hits (90 distinct); its translation went from
  about 200 s to 25 s.
- Translation pieces: an aggregate's cell list (`SUM(range)`, a folded `SUMIFS`) was two pieces per
  cell (the cell and a `", "` string); it is now one piece holding the list, and fixed text pieces no
  longer allocate. The Supplementary workbook's translations held 122.8 million pieces (56 bytes
  each plus 63 million small strings); now 15.0 million. Formula text is borrowed from the workbook
  instead of copied. Peak memory at the end of translation: 9.1 GB → 4.7 GB.

| Workbook | Time, peak RSS before | After |
|---|---|---|
| Annex 2 wholesale cost allowance | 16.9 s, 1.27 GB | 16.9 s, 1.23 GB |
| Annex 3 network, electricity (v1.25) | 16.2 s, 1.33 GB | 16.1 s, 1.59 GB |
| Annex 3 network, gas (v1.21) | 0.8 s, 0.12 GB | 0.7 s, 0.10 GB |
| Annex 4 policy cost allowance (v1.25) | 0.2 s, 0.04 GB | 0.2 s, 0.04 GB |
| Annex 5 smart metering and industry charges (v1.22) | 0.1 s, 0.03 GB | 0.1 s, 0.03 GB |
| Annex 8 adjustment allowance (v1.14) | 0.1 s, 0.03 GB | 0.2 s, 0.03 GB |
| Annex 9 levelisation and levelised cap levels | 1.0 s, 0.18 GB | 1.0 s, 0.17 GB |
| Default tariff cap level | 3.1 s, 0.35 GB | 3.1 s, 0.33 GB |
| Pre-levelised rates model (v1.30) | 3.0 s, 0.34 GB | 2.9 s, 0.33 GB |
| Supplementary workbook: demand and losses (v1.19) | 292 s, 8.09 GB | 169 s, 8.15 GB |
| **Total** | **333 s** | **210 s** |

Peak RSS on macOS varies with memory pressure (the memory compressor; e29s03 measured 6.35 GB for
the Supplementary workbook under load, 8.09 GB alone here). Annex 3 electricity peaks about 0.3 GB
higher after the criteria cache, repeatably (1.33 → 1.59–1.65 GB in four runs); the cache itself
holds a few MB there (108 masks), and the cause was not found within this story. Annex 2 and 3 now
spend their time in `INDEX`/`MATCH` scans (`range_cell` per cell of the looked-up line), not in
criteria.

**Where the Supplementary workbook's time and memory go now** (phase timings of an instrumented
run under load): reading 12 s and +1.1 GB (calamine values and formula text), translation 25 s,
`build` about 55 s and +1.6 GB, then the engine compile of the 490,770-formula model about 110 s
(the 8ball parser over expressions listing every cell of their ranges by node name), done once in
the import and once more by the measure's deterministic run. The peak (8.1 GB) is no longer in
translation but in `build` and the compile: the model's expression strings (an expression names
every cell of its ranges, tens of thousands of names for some cells), the report (formula text and
cell address per visited cell), the workbook still held, and the compiled program.

**Targets.** Not met. The full Ofgem measure takes 210 s in total (the Supplementary workbook 169
s of it) against under 2 minutes; peak memory is under 1 GB for 7 of the 10 workbooks, 1.2–1.6 GB
for Annex 2 and 3 and 8.1 GB for the Supplementary workbook against 1 GB. The 1 GB target for the
Supplementary workbook is not reachable by trimming: it needs a redesign in which ranges stay
ranges end to end. The importer would emit a range (`SUM(sheet_range)`) as a reference to a vector
or table node instead of a list of per-cell node names; the model format and engine would accept
such range nodes (a vector assembled from cell nodes, shared by every formula that reads the same
range) so neither the model strings nor the compiled program grow with range length times readers;
and the import would release the workbook's values and formula text once the nodes are built (the
report's formula text generated from the workbook on demand rather than stored per cell). Smaller
steps that remain: intern node names, a per-line cache for `INDEX`/`MATCH` scans (Annex 2/3 time),
and compiling the model once (the measure compiles it twice).

## After e33 (partial: e33s01–s02; timings not usable)

e33s01 (aggregates take tables) and e33s02 (the importer writes an aggregate's range, or a folded
`SUMIFS`'s selected cells, as one shared one-row table input `<range>_cells`) are in. e33s03 (range
memory) and the timed re-measure (e33s04) are not done.

**Identity.** Same method as "After e29s04" (release measure example, `--iterate`, `timeout 600`,
`/usr/bin/time -l`); *before* is v2 (`ebfa1a8`, code as `origin/v2`), *after* is `44eb573`.
- Templates: all 34 `8ball run --seed 7 --json` byte-identical (run id and timing stripped).
- First sample (27 workbooks): measure output byte-identical.
- Ofgem: measure output byte-identical for 9 of the 10 workbooks. The Supplementary workbook did not
  finish on either binary (600 s and, for *before*, 2,400 s: 293 s of CPU in 2,400 s), so its
  identity is not shown. The measure output prints no node names, so the `_cells` names do not appear
  in it.

**Timings.** Not comparable and not recorded as results: the machine ran other people's work (headless
Chromium, Python builds; load average 35–165) during every run, e.g. Annex 3 electricity took 38 s
before and 534 s after under different load, against 16 s in "After e29s04". Peak RSS is less
load-dependent: Supplementary at the 600 s kill 4.34 GB before, 1.01 GB after (both mid-run, not
peaks of a full run); Annex 3 electricity 1.39 → 0.72 GB; the others within ±0.15 GB.

**Where the Supplementary workbook's time goes now** (`sample` of a release build with debug info,
translation phase): 77% in `Emitter::members` under aggregates' `list`, re-collecting a range's
cells for every formula that reads it (then `range_cell` in conditional aggregates, 20%). Next
step (e33s03): memoize each range's cell list per `Rect` and share it (`Piece::Cells(Rect,
Rc<[Key]>)`), which also removes the per-reader copies from memory; then release the workbook
after `build`, compile once in the measure.

**Targets.** Not shown: no Supplementary run finished on this machine, so neither "Supplementary
under 1 GB peak" nor "full Ofgem under 2 minutes" can be claimed or refuted from these runs.

## After e34

e34s01 (text values in the engine), e34s03 (the importer converts text-valued cells, refuses the
uncertain ones with their own reasons) and `XLOOKUP` (exact match, imported as `INDEX`/`MATCH`) are
in; text cells in lookup tables and per-trial text keys (rest of e34s02) are not. Same method as
"After e33" (release measure example, `--iterate`, `timeout 600` per workbook, all workbooks run in
parallel on a loaded machine, so the times below are indicative only); *before* is `origin/v2`
(`c1493ac`), *after* is feat/e34 at `7ea2011`. The measure compares every imported text cell with its
cached text exactly.

| Workbook | Formula cells | Converted | Approximated | Imported | Handled | Time, peak RSS (after) |
|---|---:|---:|---:|---:|---:|---|
| Annex 2 wholesale cost allowance | 541,893 | 18.9% → 19.0% | 2.0% → 2.0% | 20.9% → 20.9% | 42.5% → 38.2% | 394 s, 1.06 GB |
| Annex 3 network, electricity (v1.25) | 466,914 | 32.2% → 32.2% | 2.5% → 2.5% | 34.7% → 34.7% | 99.4% → 99.4% | 401 s, 1.06 GB |
| Annex 3 network, gas (v1.21) | 46,583 | 0.0% → 0.1% | 16.0% → 16.0% | 16.0% → 16.1% | 48.9% → 48.9% | 44 s, 0.13 GB |
| Annex 4 policy cost allowance (v1.25) | 10,582 | 7.0% → 11.1% | 12.9% → 12.9% | 20.0% → 24.1% | 50.1% → 56.3% | 8 s, 0.07 GB |
| Annex 5 smart metering and industry charges (v1.22) | 3,334 | 42.3% → 42.3% | 44.9% → 47.3% | 87.2% → **89.6%** | 91.2% → 91.5% | 5 s, 0.03 GB |
| Annex 8 adjustment allowance (v1.14) | 4,868 | 32.2% → 32.2% | 0.7% → 0.7% | 35.4% → 35.4% | 35.9% → 35.9% | 5 s, 0.03 GB |
| Annex 9 levelisation and levelised cap levels | 33,680 | 32.3% → 44.4% | 45.6% → 45.6% | 78.2% → **90.3%** | 83.4% → 92.2% | 36 s, 0.13 GB |
| Default tariff cap level | 166,569 | 6.1% → 10.3% | 15.8% → 15.8% | 21.9% → 26.1% | 52.3% → 53.4% | 209 s, 0.44 GB |
| Pre-levelised rates model (v1.30) | 164,079 | 5.7% → 10.3% | 14.8% → 14.8% | 20.6% → 25.1% | 54.9% → 56.0% | 204 s, 0.43 GB |
| Supplementary workbook: demand and losses (v1.19) | 1,717,444 | timed out | timed out | timed out | timed out | > 600 s (killed), before and after |
| **Pooled, 9 measured workbooks (1,438,502 cells)** | | **20.0% → 21.3%** | **6.9% → 6.9%** | **26.9% → 28.2%** | **64.8% → 63.7%** | |
| Mean of the 9 workbooks | | 19.6% → 22.4% | 17.2% → 17.5% | 37.2% → 40.3% | 62.1% → 63.5% | |

**Values.** 0 mismatches: 361,685 of 361,685 imported cells with a numeric or date cached value match
to 1e-6, before and after (no iterated cells); 18,779 of 18,779 imported text cells equal the
workbook's text exactly (after; before none were imported). First sample (27 workbooks, 7,099
cells): converted 74.7% → 76.7%, imported 88.2% → 90.2%, handled 91.3% → 91.3%; 6,145 of 6,145
numeric and 141 of 141 text cells match.

**Handled falls on Annex 2** (42.5% → 38.2%, presentation 117,101 → 93,531 cells): a refused text
cell is now presentation only when no imported *or refused* cell reads it, so a refused reader's
"depends on refused cell" points at a cell that says why; before, those cells were counted as
presentation. Their readers were refused before and after.

**Templates.** All 34 `8ball run --seed 7 --json` identical to `origin/v2` (run id, duration and
`started_at_unix_ms` stripped).

**Target.** The e34 target, above 60% imported on Ofgem, is **not reached**: 28.2% pooled over the 9
measured workbooks (21.3 exact, 6.9 approximated), 40.3% on the per-workbook mean. Annex 5 (89.6%)
and Annex 9 (90.3%) pass it. Text values and `LEFT` are no longer blockers as such, and `XLOOKUP`
has no refused cells left; the cells they gated stop at the next blocker, mostly Excel's implicit
text-to-number conversion, which 8ball refuses by design (`E028`).

Remaining blockers after e34 (cells in the 9 workbooks; own / via precedents), ranked:

| Reason | Own | Via precedents | Where, and what would lift it |
|---|---:|---:|---|
| text used as a number (`E028`) | 139,562 | 34,988 | default tariff 59,673, pre-levelised 56,511, gas 10,588, Annex 2 6,652: text in arithmetic or compared with a number (`RIGHT($C10,4)-2000`). Needs an explicit coercion rule (Excel's text→number in arithmetic), refused today by design |
| locale-dependent VALUE | 30,780 | 114,912 | all Annex 2: `VALUE(MID($C10,2,1))` on per-trial quarter labels. A one-character `LEFT`/`MID`/`RIGHT` is a digit or an error in every locale, so `VALUE` of it can be imported; or prove the text from deterministic precedents |
| text value | 88,633 | 36,501 | Annex 2 88,428: text in `INDEX`/lookup ranges (e34s02: text table cells, per-trial text keys) |
| array formula | 42,026 | 30,397 | unchanged |
| formula rejected by the 8ball engine | 1,128 | 1,320 | other engine rejections |
| unsupported construct, range outside an aggregate, ISBLANK, COUNTA | 1,104 | 684 | unchanged |

Plus the Supplementary workbook's time-out (performance, e33s03).

## After e34s05

Three importer rules (supervisor decisions) and text table cells are in: (a) text read as a number
(arithmetic, `VALUE`) imports as `VALUE(…)` when every text it can show is a plain decimal (`-`,
digits, one `.`), listed at import from literals, constant cells, `&`, `LEFT`/`RIGHT`/`MID`, IF-like
branches, `INDEX` ranges of constant text and the formula cells behind them; (a′) in
`IF(X = "lit", a, b)` only the texts of X the condition sends to a branch count for it
(`IF(X="-",0,X)` → `IF(x = "-", 0, VALUE(x))`); (a″) an `IF` with a text and a number branch whose
condition sends every text of a constant text cell X to one branch folds to that branch, reported
**folded** ("unreachable branch folded: … is the constant text "-""), refused when X is marked
uncertain; (b) a table cell `{ text: "…" }`: `INDEX`/`VLOOKUP`/`HLOOKUP` return text, exact `MATCH`/
`VLOOKUP`/`HLOOKUP` take text keys, and the importer writes constant text cells of the lookup ranges
it reads text from as such cells.

**Method.** Release measure example, `--iterate`, `/usr/bin/time -l`, `timeout 1800`, **one workbook
at a time** with nothing else of ours running (load average 4.7–12 on this many-core machine from
other users, much quieter than the 35–165 of "After e33"; times are usable, ±10%). *Before* (base) is
`origin/v2` (`d99c355`); the shares are also given after (b)+(a) alone (`d6c4fd7`), after the guard
rule (`1491359`) and after the fold (`6a18599`, final), so each rule's effect is visible.

| Workbook | Cells | Converted | Approximated | Imported: base → (a)+(b) → guard → fold | Folded by (a″) | Handled | Time, peak RSS (base → final) |
|---|---:|---:|---:|---|---:|---:|---|
| Annex 2 wholesale cost allowance | 541,893 | 19.0% → 19.0% | 2.0% → 2.0% | 20.9% → 20.9% → 20.9% → 21.0% | 192 | 38.2% → 36.0% | 21 s, 1.36 GB → 23 s, 1.52 GB |
| Annex 3 network, electricity (v1.25) | 466,914 | 32.2% → 32.2% | 2.5% → 2.5% | 34.7% → 34.7% → 34.7% → 34.7% | 0 | 99.4% → 99.4% | 24 s, 1.51 GB → 25 s, 1.50 GB |
| Annex 3 network, gas (v1.21) | 46,583 | 0.1% → 0.1% | 16.0% → 16.0% | 16.1% → 16.1% → 16.1% → 16.1% | 0 | 48.9% → 48.9% | 1 s, 0.18 GB → 2 s, 0.20 GB |
| Annex 4 policy cost allowance (v1.25) | 10,582 | 11.1% → 11.1% | 12.9% → 12.9% | 24.1% → 24.1% → 24.1% → 24.1% | 0 | 56.3% → 56.3% | 0.3 s, 0.06 GB → 0.3 s, 0.06 GB |
| Annex 5 smart metering and industry charges (v1.22) | 3,334 | 42.3% → 42.3% | 47.3% → 47.3% | 89.6% → 89.6% → 89.6% → 89.6% | 0 | 91.5% → 91.5% | 0.1 s, 0.03 GB → 0.1 s, 0.03 GB |
| Annex 8 adjustment allowance (v1.14) | 4,868 | 32.2% → 32.2% | 0.7% → 0.7% | 35.4% → 35.4% → 35.4% → 35.4% | 0 | 35.9% → 35.9% | 0.2 s, 0.03 GB → 0.2 s, 0.03 GB |
| Annex 9 levelisation and levelised cap levels | 33,680 | 44.4% → 48.2% | 45.6% → 49.0% | 90.3% → 90.3% → **97.5%** → **97.5%** | 0 | 92.2% → 99.5% | 1 s, 0.21 GB → 1 s, 0.22 GB |
| Default tariff cap level | 166,569 | 10.3% → 11.6% | 15.8% → 16.7% | 26.1% → 26.1% → 26.8% → 31.9% | 5,793 | 53.4% → 54.6% | 8 s, 0.70 GB → 9 s, 0.71 GB |
| Pre-levelised rates model (v1.30) | 164,079 | 10.3% → 11.6% | 14.8% → 15.8% | 25.1% → 25.1% → 25.7% → 31.4% | 6,399 | 56.0% → 57.1% | 8 s, 0.69 GB → 8 s, 0.72 GB |
| Supplementary workbook: demand and losses (v1.19) | 1,717,444 | 28.6% → 28.6% | 0.0% → 0.0% | 28.6% → (not run) → 28.6% → 28.6% | 0 | 28.6% → 28.6% | **87 s, 5.14 GB → 80 s, 4.13 GB** |
| **Pooled, 9 workbooks of "After e34" (1,438,502 cells)** | | 21.3% → 21.7% | 6.9% → 7.2% | **28.2% → 28.2% → 28.5% → 29.8%** | 0.9% | 63.7% → 63.3% | |
| **Pooled, all 10 (3,155,946 cells)** | | 25.2% → 25.4% | 3.1% → 3.3% | **28.4% → 29.1%** (base → final) | 0.4% | 44.6% → 44.4% | 151 s → 148 s in total |
| Mean of the 9 | | | | 40.3% → 40.3% → 41.2% → 42.4% | | | |

**Values.** 0 mismatches: final, all 10 workbooks: 857,102 of 857,102 imported numeric/date cells
match to 1e-6 (base 852,455 of 852,455) and 33,997 of 33,997 imported text cells equal the
workbook's text exactly (base 18,780). First sample (27 workbooks, 7,099 cells): converted 76.7%,
imported 90.2%, handled 91.3%, unchanged; 6,145 of 6,145 numeric and 145 of 145 text cells match
(base 141; the rating column `VLOOKUP` and the guard fixture-like cells now import as text).

**Templates.** All 34 `8ball run --seed 7 --json` identical to `origin/v2` (`run_id`,
`duration_ms`, `started_at_unix_ms` stripped).

**Why so little.** (b) and (a) work where they apply (Annex 2's `INDEX` of quarter labels and
`VALUE(MID($C10,2,1))` now translate: "locale-dependent VALUE" 30,780 own / 114,912 via is gone), but
those cells read `MATCH` over dates computed by single-cell dynamic-array formulas
(`IFS(WEEKDAY(WORKDAY.INTL(…)))`, `cm="1"`), so they are now refused as "array formula (via
precedents)" (27,552 → 99,372 in Annex 2) or "number to text outside the exact range" instead. Handled
falls on Annex 2 (38.2% → 36.0%) because text cells that now translate are read by refused cells and
leave "presentation". The guard rule (a′) adds 0.3 points pooled; the fold (a″) 1.3 more (12,384
cells folded, all reported as folded, each naming its constant "-" cell).

**e33 targets.** Supplementary workbook alone: **80 s and 4.13 GB peak** (base 87 s, 5.14 GB; the
gap is run-to-run variation, not a change of ours — a third run of the final build reached 5.2 GB) —
the "under 1 GB" target is **not met** (4×). Full Ofgem one workbook at a time: **148 s** in total
(base 151 s; the measure also runs each model once and compares values) — "under 2 minutes" is
**not met**, by 28 s, 80 s of it the Supplementary workbook. Peak RSS of the others is below 1.6 GB.

**Where Supplementary memory goes** (one macOS `sample` of the final build at 60–65 s, RSS 4.3–5.2
GB, plus RSS over time: 2.5 GB at 15 s, 3.4 GB at 30 s, 5.2 GB at 60 s; inferred from where the time
goes, not a heap census): (1) the per-cell translation map (`HashMap<Key, Result<Translation,
Reason>>`, 1.7 M entries with their piece vectors) held for the whole import — its drop alone is 7%
of the samples; (2) the model built from it (1.7 M formula strings, names and `_cells` table inputs)
held alongside while `Program::compile` re-lexes every formula through IronCalc (22% of samples in
IronCalc's lexer/parser) and `validate` hashes every name; (3) the runner's `Plan` (one value per node per
block) plus the workbook (calamine values and formula strings), both still alive at run time. A
future epic: drop the translations and the workbook once the model is built, compile once in the
measure, and keep formula text out of the plan.

**Target.** The e34 target, above 60% imported on Ofgem, is **not reached**: 29.8% pooled over the
9 workbooks (28.2% before), 29.1% over all 10, 42.4% per-workbook mean. Annex 5 (89.6%) and Annex 9
(97.5%) pass it.

Remaining blockers after e34s05 (cells in the 9 workbooks; own / via precedents), ranked:

| Reason | Own | Via precedents | Where, and what would lift it |
|---|---:|---:|---|
| text used as a number (`E028`) | 142,214 | 34,313 | default tariff, pre-levelised: mostly `IF(X="-","-",f(X))` with X a *formula* (a cell that is "-" in some states and a number in others: one node cannot be both), and `IF(X="-",0,X)` where X's texts cannot be listed (X reads cells beyond 4 references or non-constant text). Needs a mixed text/number value or a per-trial "display text" convention, not a coercion rule |
| array formula | 42,026 | 102,217 | Annex 2 single-cell dynamic arrays (`cm="1"`, `IFS`/`WORKDAY.INTL`); now also blocks the Annex 2 cells (a)/(b) unlocked. Importing single-cell array formulas as ordinary formulas (with the existing range refusals) plus `WORKDAY.INTL` would lift most of Annex 2 |
| text value | 82,285 | 30,069 | Annex 2: text-valued formula cells inside lookup ranges (only constant text cells become `{ text }` cells), per-trial text in ranges |
| number to text outside the exact range | 18,468 | 57,456 | Annex 2: a formula's number joined into text (newly reached behind the unlocked cells) |
| text lookup key | 16,416 | 0 | Annex 2: approximate `MATCH` with a text key (exact only in the engine) |
| others (unsupported construct, range outside an aggregate, engine rejections, `ISBLANK`) | 1,400 | 1,180 | unchanged |

## Proposed slicing

See `epic.yaml`: import core and report (same-sheet, today's functions) → cross-sheet and naming →
text handling → lookup tables and functions → iterated cycles → CLI → uncertain-cell marking →
MCP/Python/desktop surfaces.
