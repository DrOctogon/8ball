"""Generate the synthetic workbooks for eightball-excel (Excel model import, e15).

Run from the repo root (needs LibreOffice for recalculation):

    uv run --with openpyxl python oracles/gen_excel_fixtures.py

openpyxl writes formulas but no cached values, so each workbook is recalculated by LibreOffice
(`soffice --headless --calc --convert-to xlsx`), which stores the values Excel would show; the
Rust tests compare the imported model's deterministic outputs with those cached values. One
workbook per feature:

- arithmetic.xlsx   single sheet: operators, %, ^, aggregates over ranges (blank, text and
                    logical cells inside), SUMPRODUCT, 1-D INDEX, NPV/IRR, a blank precedent
- cross_sheet.xlsx  references to other sheets (quoted names), ranges and a defined name on
                    another sheet; also saved as .ods and .xls to test those readers
- names.xlsx        long labels that collide after truncation, a shared label across a year row,
                    labels that slug to cell-like names, defined names, unlabelled cells
- refused.xlsx      unsupported function, INDIRECT/OFFSET, text, a cycle, an array formula,
                    a 2-D INDEX, a range in a scalar context, #N/A, a formula the 8ball engine
                    rejects (MOD with one argument), cells depending on refusals
- refused_raw.xlsx  not recalculated (LibreOffice drops data tables): a data table, a link to
                    another workbook, a reference to a missing sheet
"""

import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import openpyxl
from openpyxl.workbook.defined_name import DefinedName
from openpyxl.worksheet.formula import ArrayFormula, DataTableFormula

OUT = Path(__file__).resolve().parents[1] / "crates/eightball-excel/tests/fixtures"
SOFFICE = shutil.which("soffice") or "/opt/homebrew/bin/soffice"


def rows(ws, start, items):
    """Write (label, value-or-formula) pairs into columns A and B from row `start`."""
    for i, (label, value) in enumerate(items):
        ws.cell(start + i, 1, label)
        ws.cell(start + i, 2, value)


def arithmetic():
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Model"
    rows(ws, 1, [
        ("Price", 12.5),
        ("Units sold", 1000),
        ("Cost share", 0.4),
        ("Tax rate", 0.25),
        ("Is open", True),
        ("Revenue", "=B1*B2"),
        ("Cost", "=B6*B3"),
        ("Gross margin", "=(B6-B7)/B6"),
        ("After tax", "=B6-B7-(B6-B7)*B4"),
        ("Percent literal", "=B6*15%"),
        ("Power", "=B1^2"),
        ("Negated power", "=-B1^2"),
        ("Negative exponent", "=2^-B3"),
        ("Chained power", "=2^3^2"),
        ("Blank plus one", "=B40+1"),
        ("Open flag times two", "=B5*2"),
        ("Comparison", "=IF(B6>B7,B6-B7,0)"),
        ("Nested", "=ROUND(EXP(LN(B1))*ABS(-B3)+MOD(B2,7),6)"),
    ])
    # A range with a blank and a text cell inside (aggregates skip them). No logical: LibreOffice
    # stores TRUE as the number 1 and would count it where Excel skips it.
    for r, v in zip(range(20, 26), [3, None, "n/a", 4.5, -2, 10]):
        ws.cell(r, 4, v)
    ws["E20"], ws["E21"], ws["E22"], ws["E23"], ws["E24"], ws["E25"] = 2, 5, 7, 1, 3, 0.5
    ws["G20"], ws["H20"], ws["I20"], ws["J20"] = -100, 40, 30, 50
    rows(ws, 20, [
        ("Sum", "=SUM(D20:D25)"),
        ("Average", "=AVERAGE(D20:D25)"),
        ("Minimum", "=MIN(D20:D25,E20)"),
        ("Maximum", "=MAX(D20:D25)"),
        ("Count", "=COUNT(D20:D25)"),
        ("Product", "=PRODUCT(D20:D25)"),
        ("Median", "=MEDIAN(E20:E25)"),
        ("Any big", "=OR(E20:E25)"),
        ("Sumproduct", "=SUMPRODUCT(D20:D25,E20:E25)"),
        ("Pick third", "=INDEX(E20:E25,3)"),
        ("Pick from row", "=INDEX(G20:J20,B4*8)"),
        ("Net present value", "=NPV(B4,G20:J20)"),
        ("Internal rate", "=IRR(G20:J20,0.2)"),
        ("Total", "=SUM(B20:B26)+SUM(B28:B32)+B9"),
    ])
    return wb


def cross_sheet():
    wb = openpyxl.Workbook()
    summary = wb.active
    summary.title = "Summary"
    inputs = wb.create_sheet("Inputs")
    calc = wb.create_sheet("Calc Sheet")
    rows(inputs, 1, [("Volume", 250), ("Price", 8), ("Discount rate", 0.1), ("Fixed cost", 600)])
    for c, v in zip("CDEF", [1.0, 1.1, 1.21, 1.331]):
        inputs[f"{c}6"] = v
    inputs["A6"] = "Growth index"
    wb.defined_names["discount_rate"] = DefinedName("discount_rate", attr_text="Inputs!$B$3")
    rows(calc, 1, [
        ("Revenue", "=Inputs!B1*Inputs!B2"),
        ("Profit", "=B1-Inputs!B4"),
        ("Indexed revenue", "=B1*SUM(Inputs!C6:F6)"),
        ("Margin", "=B2/B1"),
    ])
    rows(summary, 1, [
        ("Profit", "='Calc Sheet'!B2"),
        ("Present value", "='Calc Sheet'!B2/(1+discount_rate)"),
        ("Indexed revenue", "='Calc Sheet'!B3+Inputs!F6"),
    ])
    return wb


LONG = "Present value of free cash flow to the firm in"


def names():
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Valuation"
    other = wb.create_sheet("Other")
    rows(ws, 1, [
        ("Discount rate", 0.09),
        (f"{LONG} the base case", 120),
        (f"{LONG} the bear case", 80),
        (f"{LONG} the bull case", 160),
        ("Present value of free cash flow to t b3", 7),
        ("AB12", 3),
        ("2019 revenue", 900),
        ("TRUE", 2),
        (None, 5),
    ])
    ws["A11"] = "FCFF"
    ws["A12"] = "PV of FCFF"
    for i, c in enumerate("BCDEF"):
        ws[f"{c}10"] = i + 1
        ws[f"{c}11"] = 100 + 10 * i
        ws[f"{c}12"] = f"={c}11/(1+tax_rate)^{c}10"
    ws["G1"] = 0.3
    wb.defined_names["tax_rate"] = DefinedName("tax_rate", attr_text="Valuation!$G$1")
    rows(other, 1, [("Discount rate", 0.11), ("FCFF", 50)])
    rows(ws, 14, [
        ("Weighted value", "=(B2+B3+B4)*B5/B6"),
        ("Year one", "=B7+B8+B9+B10"),
        ("Total PV", "=SUM(B12:F12)"),
        ("Other sheet", "=Other!B1+Other!B2+B1"),
    ])
    return wb


def refused():
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Model"
    rows(ws, 1, [
        ("Base", 4),
        ("Label text", "yes"),
        ("Unsupported function", "=GAMMALN(B1)"),
        ("Indirect", '=INDIRECT("B1")'),
        ("Offset", "=OFFSET(B1,0,0)"),
        ("Text result", '=IF(B1>2,"big","small")'),
        ("Reads text", "=B2"),
        ("Cycle a", "=B9+1"),
        ("Cycle b", "=B8*0.5"),
        ("Self", "=B10+1"),
        ("Array", None),
        ("Two-D index", "=INDEX(D1:E2,2,2)"),
        ("Implicit intersection", "=D1:D2*2"),
        ("Not available", "=#N/A"),
        ("Caught", "=IFERROR(B14,7)"),
        ("Depends on refused", "=B3+B1"),
        ("Depends on cycle", "=B9*2"),
        ("Fine", "=B1*3"),
        ("Fine total", "=B18+B15"),
        ("Engine rejects", "=MOD(B1)"),
    ])
    ws["B11"] = ArrayFormula("B11", "=SUM(D1:D2*E1:E2)")
    ws["D1"], ws["D2"], ws["E1"], ws["E2"] = 1, 2, 3, 4
    return wb


def refused_raw():
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Model"
    rows(ws, 1, [
        ("Rate", 0.05),
        ("External", "=[1]Prices!B2*2"),
        ("Missing sheet", "=Nowhere!A1+1"),
        ("Fine", "=B1*2"),
    ])
    ws["D1"] = "=B1*100"
    for r in range(2, 5):
        ws[f"C{r}"] = r / 100
    ws["D2"] = DataTableFormula("D2:D4", r1="B1", dt2D=False, dtr=False)
    return wb


def recalc(wb, name, tmp, also=()):
    raw = tmp / name
    wb.save(raw)
    out = tmp / "out"
    for ext in ("xlsx", *also):
        subprocess.run([SOFFICE, "--headless", "--calc", "--convert-to", ext, "--outdir", str(out), str(raw)],
                       check=True, capture_output=True)
        shutil.copy(out / f"{raw.stem}.{ext}", OUT / f"{raw.stem}.{ext}")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        recalc(arithmetic(), "arithmetic.xlsx", tmp)
        recalc(cross_sheet(), "cross_sheet.xlsx", tmp, also=("ods", "xls"))
        recalc(names(), "names.xlsx", tmp)
        recalc(refused(), "refused.xlsx", tmp)
    refused_raw().save(OUT / "refused_raw.xlsx")
    print(f"wrote fixtures to {OUT}", file=sys.stderr)


if __name__ == "__main__":
    main()
