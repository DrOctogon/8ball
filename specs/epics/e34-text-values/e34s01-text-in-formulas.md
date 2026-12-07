# Story e34s01: Text in formulas and outputs

**type:** feature · **risk:** P1 (5 BCP, engine semantics, new value kind) · **context:** eightball-formula ast/program/func, eightball-sim runner, eightball-cli run

## Requirements

#### ADDED: Text values
- A formula may produce text: literals, `&`, IF/IFS/CHOOSE/IFERROR/IFNA with text branches,
  LEFT/RIGHT/MID/UPPER/LOWER/TRIM/TEXT; LEN and VALUE turn text into numbers; `=`/`<>` compare text
  case-insensitively. A text input (`inputs: x: "abc"`) is a text node.
- Each node is a number or text, inferred at compile time; a mix is error E028 with the formula's
  path and what was mixed.
- Per trial, text is a category id into the value's own table (no per-trial strings); a text id never
  reaches numeric code (`Val::at` of text is NaN).
- TEXT takes a constant format from the subset `0`, `0.0…`, `#,##0`, `#,##0.0…`, `0%`, `0.0…%`,
  `General`, `@`; other formats are E023.
- A text output's run result has no numeric summary and a `text.categories` list of
  `{value, count, share}`; trials with an error count as invalid. The CLI prints the frequencies.
- Models without text outputs give byte-identical run JSON.

## Verification
- Unit tests (eightball-formula): each function, typing errors (E028), errors per trial.
- LibreOffice-recalculated fixture (oracles/gen_excel_fixtures.py → text.xlsx) compared with the
  engine for every text function.
- Run test (eightball-sim): text output categories and counts; CLI JSON field.
- Every template `8ball run --seed 7 --json` identical before/after.
