# Upstream report: calamine expands shared formulas from the `ref` corner, not the master cell

To file at <https://github.com/tafia/calamine/issues> (not filed from here).

**Title:** xlsx: shared formula children are expanded from the top-left of `ref` instead of the
master cell, so references shift when the master is not that corner

**Version:** calamine 0.39.0 (also on `master` as of 2026-12): `src/xlsx/cells_reader.rs:458`.

**What happens.** In SpreadsheetML a shared formula is written once, on its master cell
(`<f t="shared" ref="…" si="N">text</f>`), and every other cell of the group carries only
`<f t="shared" si="N"/>`. The formula text is written relative to the master cell; `ref` is just
the bounding range of the group (ECMA-376 Part 1, 18.3.1.40). The master need not be the
top-left of `ref`: in the workbooks below the cell left of the master holds a different formula
while the cells under it belong to the group.

`read_formula_record` keeps `SharedFormula { formula, range }` and expands each child with

```rust
expand_shared_formula(&template.formula, template.range.start, pos)
```

i.e. shifted by `pos - range.start` (the `ref` corner) instead of `pos - master`. When the master
is not the corner every child reads references shifted by the distance between the two.

**Reproduction.** Sheet `Model`:

```xml
<c r="C1"><f>A1*2</f></c>
<c r="D1"><f t="shared" ref="C1:D4" si="0">B1*2</f></c>
<c r="C2"><f t="shared" si="0"/></c>
<c r="D2"><f t="shared" si="0"/></c>
```

`worksheet_formula("Model")` returns `C2*2` for D2 (Excel and LibreOffice: `B2*2`) and `B2*2`
for C2 (Excel: `A2*2`). Seen in the wild in Ofgem's price cap workbooks
(`<f t="shared" ref="F121:G131" si="25">G63</f>` on G121: G122 reads `H64` instead of `G64`).

**Suggested fix.** Store the master position with the template (the cell being read when the
`ref` attribute is seen) and expand from it:

```rust
SharedFormula { formula, range, master: pos }
// …
expand_shared_formula(&template.formula, template.master, pos)
```

A regression test: the XML above, asserting `B2*2` for D2 and `A2*2` for C2.

**Workaround used by 8ball** (`crates/eightball-excel/src/workbook.rs`): read child → master from
the sheet XML and translate each child from its master's formula, written at the master cell.
