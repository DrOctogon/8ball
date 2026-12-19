# Excel

Import a spreadsheet model, or run 8ball from an Excel task pane.

## Importing an Excel model

Since 3.0.0-rc.2. `8ball import-excel` turns a spreadsheet model (.xlsx, .xlsm, .xls, .ods) into an 8ball model. Starting from the output cells (`--output Model!C9`, repeatable; default: every formula cell on the first sheet, or `--sheet NAME`, that no other formula reads) it follows their precedents across sheets: formula cells become `formulas`, the constants they read become `inputs` (a blank cell reads as 0), the output cells become `outputs`, and `grid` maps the outputs' sheet. Node names come from a defined name of the cell, else the text label to its left, else `<sheet>_<A1>`. An aggregate's range of two or more cells (`SUM(A1:A9000)`, or the cells a known `SUMIFS` selects) is one table input `<range>_cells` of the cells it reads, shared by every formula reading the same cells; the report's `names` maps the range to it. It writes the model (default `<workbook stem>.8ball.yaml` next to the workbook, or `-o FILE`) and a report next to it (`<model stem>.import.json`); it refuses to overwrite either without `--force`.

Every cell that does not convert exactly is in the report with its address, formula, status (approximated, folded, presentation, refused) and reason, together with the map from every imported cell to its node. The command prints the counts, the refused cells grouped by reason (the first five per reason) and the next steps. Refused cells are not an error: the exit status is 2 only for an unreadable file or a bad option. `--json` prints `{model_path, report_path, report}`.

**Text lookup keys.** `VLOOKUP`/`HLOOKUP` with a constant text key (a literal, or a constant cell holding text) is folded at import to the cell it finds, reported folded. With approximate match (the default 4th argument) a key the table lacks finds the last key below it, in Excel's case-insensitive text order (`VLOOKUP("United States of America", countries, 4)` reads the *United States* row), and a key below the first key is `#N/A` (NaN, reported approximated). The import only relies on the part of the order where Excel's documented sort order and LibreOffice's collation agree: letters and digits compare alphabetically, digits, space and punctuation sort before letters, space before punctuation, and a text after its prefix. A key whose place depends on anything else — a hyphen or apostrophe (Excel ignores them, LibreOffice does not), space or punctuation against a digit, two punctuation marks, accented and other non-ASCII letters — is refused as "text lookup key order not certain". Text keys that are formulas stay refused (text lookup key).

**Conditional aggregates.** `SUMIF`, `SUMIFS`, `COUNTIF`, `COUNTIFS`, `AVERAGEIFS`, `MINIFS` and `MAXIFS` import over the workbook's ranges (whole columns are clipped to the used area; `SUMIF`'s sum range is resized from its top-left cell as Excel does). Where a criterion's outcome is known for every cell at import — a constant criterion (a literal, a constant cell, constants joined with `&`; a blank criterion cell is 0) on constant cells — it is evaluated with Excel's rules: numbers compared as in [spreadsheet functions](build-a-model.md#spreadsheet-functions), text case-insensitively with `*`, `?` and `~` wildcards, `""`/`"="` for blank cells and `"<>"` for non-blank ones. When every criterion is known, the cell becomes `SUM`/`AVERAGE`/`MIN`/`MAX` of the selected numeric cells (blank, text cells skipped) or a count; with a text criterion it is reported folded ("text criterion … folded"). Otherwise it is the 8ball function over table inputs: each criteria range becomes `<range>_keys` (formula cells are node references, blank and text cells name the node `non_numeric_cell: NA()`, a missing value), the value range a table, and a 0/1 list `<range>_mask` carries what is known at import. Refused as "criteria match not certain", where Excel and LibreOffice may decide differently or 8ball cannot decide: text that Excel may read as a number or date (`"5"`, `"5%"`, `"Jan 2020"`) in a range with a numeric criterion or as a criterion, logical cells in a criteria range or a selectable value cell (LibreOffice counts `TRUE` as 1), a wildcard that could match a number's text (LibreOffice matches numbers, Excel only text), an ordered text criterion (`">M"`), and a text criterion on formula cells that may show text. Ranges of different shapes are refused ("criteria ranges of different sizes").

**MATCH, INDEX and display text.** `MATCH` with a constant key (a number, a text literal or cell, or text built from constants with `&`, `LEFT`, `RIGHT` and `MID`) over constant cells folds to the position: text keys compare case-insensitively with Excel's wildcards and are reported folded ("lookup of constant text key … folded to" the found cell); a key the range lacks is `#N/A` (NaN, approximated). Other keys look up per trial in the range as a table input whose blank and text cells are missing values (they never equal a number); approximate `MATCH` (type 1 or -1) needs every cell a number. `INDEX` with a constant row and column folds to that cell. Otherwise `INDEX(range, row, column)` reads a table input (blank cells 0) narrowed to the row or column a constant index picks; a text cell it can reach is refused (text value), but text cells in rows (columns) that an exact `MATCH` over a line starting on the same row (column) cannot find — headers, labels — are not, and such a `MATCH` also lets a whole-column range be clipped to the used area (otherwise an index along a clipped axis is refused as unsupported). `INDEX` on a 1-D range holding text works the same way. A text literal fallback of `IFERROR`/`IFNA` (`IFERROR(x, "-")`) imports as 0, reported approximated ("display text treated as 0"), as `IF`'s text branches do, and `IF(c="-", 0, c)` (or `IF(c<>"-", c, 0)`) over one formula cell `c` imports as `c`, approximated the same way: an imported formula cell shows text only as display text, which 8ball reads as 0. A cell showing display text whose import is refused only because it reads a refused cell is presentation when no imported cell reads it.

**XLOOKUP.** `XLOOKUP(key, lookup, return, [if_not_found])` with exact match (match mode 0 or omitted) searching first to last (search mode 1 or omitted) imports as `INDEX(return, MATCH(key, lookup, 0))`, inside `IFNA(…, if_not_found)` when given, so it folds or looks up per trial as `MATCH` and `INDEX` do. Other match and search modes, lookup and return ranges of different sizes or not one row or column, and a constant text key holding `*`, `?` or `~` (Excel's exact `XLOOKUP` takes them literally, `MATCH` as wildcards) are refused.

**Dates.** Date cells import as their serial numbers and the date functions pass through. A workbook saved in the 1904 date system (Excel for Mac's old default, `date1904`) refuses the cells that call a date function ("1904 date system"); its other formulas import as usual. `NETWORKDAYS` with a text cell among its holidays is refused (Excel's #VALUE!).

**Text cells.** A formula cell showing text imports as a text node when the engine computes the same text: literals, `&`, `CONCATENATE`, `LEFT`/`RIGHT`/`MID`/`LEN`/`UPPER`/`LOWER`/`TRIM`, `TEXT` with a locale-free format, `VALUE` and `IF` with text branches; a constant text cell is a text input; a blank cell joined into text is `""`. The run reports a text output as category frequencies. Refused where the import cannot be sure: a cell mixing text and numbers (text in arithmetic, text compared with a number, an `IF` with a text and a number branch) is refused as "text used as a number"; a number written as text that is not a literal or constant cell between 0.001 and 10¹⁵ (or a whole number below 10¹⁵), or a constant cell marked uncertain, as "number to text outside the exact range" (Excel and LibreOffice write other numbers in exponent notation, differently); `VALUE` of text that is not a literal or constant plain decimal (thousands separators, currency, percent and dates read by locale) as "locale-dependent VALUE". Text read as a number imports when every text it can show is a plain decimal (an optional `-`, digits and at most one `.`, which every locale reads alike): the import lists the possible texts from literals, constant cells, `&`, `LEFT`/`RIGHT`/`MID` with literal counts, `IF`/`IFS`/`CHOOSE`/`IFERROR`/`IFNA` branches, the constant cells of an `INDEX` range and the formula cells they come from (up to 256 texts, 4 cells deep); arithmetic on it is written `VALUE(…)` (`RIGHT(B2,4)-2000` → `VALUE(RIGHT(b2, 4)) - 2000`) and `VALUE` of it imports. In `IF(X = "-", 0, X)` (also `<>`, or `"-" = X`) with X one cell showing text, only the texts of X that the condition sends to a branch count for that branch, so the usual guard against a dash imports exactly as `IF(x = "-", 0, VALUE(x))` (the branch reading X as a number is written last, so an error in X stays an error). When X is a constant text cell (or reaches one through formulas that are one reference) that the condition always sends to one branch, and the branches are a text and a number, the `IF` folds to that branch, reported folded ("unreachable branch folded: Sheet!J1 is the constant text \"-\""; refused when that cell is marked uncertain). Otherwise the cell is refused as above. Text in lookups: `INDEX` over a range of constant text cells, `VLOOKUP`/`HLOOKUP` returning a column (row) of constant text cells with a literal index, and an exact `MATCH` with a text key over a line of constant text cells import with the range as a table input whose text cells are `{ text: … }` cells; an approximate `MATCH` with a text key is refused ("text lookup key"). A text cell no imported or refused cell reads is presentation. In a model written by hand the same cases give an error in the trials where they happen.

**`#REF!`.** A reference to deleted cells (`=#REF!`, `VLOOKUP(D7, #REF!, 4)`) is refused, with every cell that depends on it, as "#REF! (reference to deleted cells)". Workbooks often keep such a reference on an `IF` branch they never take; `--ref-as-missing` imports it as a missing value (NaN), reported approximated ("#REF! treated as missing"), so the cell and its dependents import and a NaN shows up only where the workbook really reads the broken reference. A constant cell or lookup-table cell holding `#REF!` stays refused.

The Crystal Ball Futura Apartments tutorial, rebuilt as a workbook (labels in column B, values in C):

```sh run
8ball import-excel specs/epics/e15-excel-model-import/spike/fixtures/futura-apartments.xlsx -o futura.8ball.yaml
# => Imported futura-apartments.xlsx → futura.8ball.yaml
#   2 formula cells: 2 converted, 0 approximated, 0 folded, 0 presentation, 0 refused, 0 not imported
#   model: 3 inputs, 0 assumptions, 2 formulas, 1 output
#   report: futura.import.json
# Next steps: …
```

All three constants come in as inputs (`rent_per_unit`, `units_rented_per_month`, `operating_costs_per_month`). Mark the uncertain ones: each `--uncertain SHEET!A1=name:DIST` (repeatable; DIST in YAML, as in a model's `dist:`) turns an imported input into an assumption called `name`, renamed everywhere it is read and kept in the grid:

```sh run
8ball import-excel specs/epics/e15-excel-model-import/spike/fixtures/futura-apartments.xlsx -o futura.8ball.yaml --force \
  --uncertain 'Model!C5=units_rented:{type: uniform_discrete, min: 30, max: 40}' \
  --uncertain 'Model!C7=operating_costs:{type: normal, mean: 15000, sd: 1000}'
# => 1 input, 2 assumptions
8ball run futura.8ball.yaml --seed 1
# => units_rented
```

```yaml snippet
inputs:
  rent_per_unit: 500
assumptions:
  units_rented:
    dist: { type: uniform_discrete, min: 30, max: 40 }
  operating_costs:
    dist: { type: normal, mean: 15000, sd: 1000 }
formulas:
  revenue: units_rented * rent_per_unit
  profit_or_loss_per_month: revenue - operating_costs
```

With the template's names and distributions this run gives the same `outputs_sha256` as `templates/futura-apartments.8ball.yaml` with `--seed 1`. The name is not cosmetic: sampling streams are keyed by node name, so the same distribution under another name draws other numbers.

- **A parameter may name a cell**: `trials: Model!C9`, or `trials: C9` on the marked cell's sheet. That cell is imported as an input (named as usual) even if no formula reads it, and the parameter refers to its node.
- **`--mark FILE`** reads a YAML or JSON list of `{cell, name, dist, truncate}`; only this form can set `truncate`. For the Vision Research tutorial:

  ```yaml skip a --mark list of cells, not a model
  - { cell: Model!C10, name: patients_cured, dist: { type: binomial, p: 0.25, trials: C9 } }
  - cell: Model!C19
    name: market_penetration
    dist: { type: normal, mean: 0.08, sd: 0.02 }
    truncate: { min: 0.05 }
  ```
- **Errors** (exit 2, nothing written) name the cell: a formula cell, a constant no imported formula reads, a name given twice or already used by another node, an invalid name, or a distribution the model checks reject (`cannot mark Model!C7 uncertain: error[E005] assumptions.operating_costs.dist.sd: normal: must be > 0 (got -1)`).

**MCP, Python and desktop.** The same import, with the same report:

- MCP `import_excel` takes `path`, optional `outputs` (`["Model!C9"]`), `sheet`, `uncertain` (a list of `{cell, name, dist, truncate}`, as `--mark` reads), `iterate` and `ref_as_missing` (as the flags), and returns `{model, report}` with the model as YAML text. It writes nothing unless `output_model` is given: then it writes the model and `<model stem>.import.json` next to it, adds `model_path` and `report_path`, and refuses to replace either file unless `overwrite: true`. Unreadable files and bad cells or marks are tool errors with the CLI's messages; refused cells are not.
- Python `eightball.import_excel(path, outputs=None, sheet=None, uncertain=None, output_model=None, overwrite=False, iterate=False, ref_as_missing=False)` returns `(Model, report)` through that tool:

  ```python
  import eightball as eb

  m, report = eb.import_excel("futura.xlsx", uncertain=[
      {"cell": "Model!C5", "name": "units_rented", "dist": {"type": "uniform_discrete", "min": 30, "max": 40}},
      {"cell": "Model!C7", "name": "operating_costs", "dist": {"type": "normal", "mean": 15000, "sd": 1000}},
  ])
  report["summary"]["converted"]   # 2
  m.run(seed=1)                    # outputs_sha256 as the futura-apartments template
  ```
- Desktop **File → Import Excel…** (also in the command palette) opens a workbook (.xlsx, .xlsm, .xls, .ods) and lists its formula cells by sheet with the default outputs ticked. **Import** shows the counts and the cells not converted exactly, grouped by reason (each group expands to its cells and formulas), and the imported inputs. **Make uncertain…** on an input opens the distribution editor with an editable assumption name (it keys the sampling stream) and re-imports with that mark, as `--uncertain` does; **Edit…** and **Undo** change or drop a mark. **Load model** opens the result as an unsaved model named after the workbook; nothing is written until you save. The report is not written as a file from the desktop.

## Excel add-in

```sh norun needs Node and a trusted localhost certificate; serves until stopped
npx office-addin-dev-certs install     # once: a localhost certificate the OS trusts
8ball serve                            # prints https://localhost:4888/taskpane.html and a session token
```

Sideload `integrations/excel/manifest.xml` (Mac: copy it into `~/Library/Containers/com.microsoft.Excel/Data/Documents/wef`), open **8ball** from Add-ins, paste the token, give a model path or YAML, map cells to `inputs` and `decisions` (`rent_per_unit = Sheet1!C4`), and run: a table of output, mean, std, P5, P50, P95 and certainty is written at the chosen cell. Steps for Windows and the HTTP API are in [integrations/excel/README.md](../../integrations/excel/README.md).

`8ball serve` serves both the task pane and the API from `https://localhost:4888`, so the page calls the engine on its own origin. Office requires HTTPS for add-in pages, so it uses the `office-addin-dev-certs` certificate when present (or `--tls-cert`/`--tls-key`); `--http` serves plain HTTP for scripts. **Security:** it listens on loopback only (`--bind` accepts only `127.0.0.1` or `::1`); every tool call needs the random token printed at start (401 otherwise; it is never written to disk); browser requests from origins other than its own or `--allow-origin` ones get 403, and CORS never answers `*`. The tools can read and write files the caller names, like the MCP server. The add-in is tested headlessly (mock Office object model against a real server); loading it in Excel for Mac and Windows still needs a manual check.
