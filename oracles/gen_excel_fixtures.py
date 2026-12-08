"""Generate the synthetic workbooks for eightball-excel (Excel model import, e15).

Run from the repo root (needs LibreOffice for recalculation):

    uv run --with openpyxl python oracles/gen_excel_fixtures.py [NAME ...]

With names (e.g. `conditional`), only those workbooks are written.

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
- text.xlsx         text switches (Yes/No cells compared with literals, either side, any case, a
                    blank switch), display blanks (" " and "" IF branches), text-valued cells
                    (presentation), a text-valued cell a number reads, other text use
- text_functions.xlsx  text-valued cells (e34): &, LEFT/MID/RIGHT, UPPER/LOWER/TRIM, LEN,
                    TEXT (thousands, percent), VALUE of plain text, IF with text branches, a blank
                    cell joined, a text output read by others; refused: numbers written as text
                    outside General's exact range or not constant, VALUE of locale text
- text_lookups.xlsx  text in lookups and text read as a number (e34s05): INDEX of constant text
                    cells, MATCH with a text key, VLOOKUP returning a text column, VALUE of MID and
                    arithmetic on RIGHT of text whose every value is a plain decimal, IF(X="-",0,X)
                    guards, an IF folded to its only reachable branch; refused: text that is not one, VALUE of text with a space, approximate
                    text MATCH, an IF whose guard lets "-" through to arithmetic
- xlookup.xlsx      XLOOKUP (e34s02) as INDEX/MATCH: number, constant text and per-trial keys, the
                    not-found argument, a horizontal range; refused match modes, wildcards, sizes
- lookups.xlsx      VLOOKUP approximate and exact (empty 4th argument), HLOOKUP, one table used by
                    several lookups (defined name, row label and address names), a text column no
                    imported lookup returns, constant text keys (folded, also approximate keys the
                    table lacks: the last key below, by Excel's text order), a blank key on a text
                    table, an unsorted table (agreeing and not), tables with formula cells (in the
                    returned column, in the key column, a text formula column no lookup returns)
- refused.xlsx      unsupported function, INDIRECT/OFFSET, text, a cycle, an array formula,
                    a 2-D INDEX, a range in a scalar context, #N/A, a formula the 8ball engine
                    rejects (MOD with one argument), cells depending on refusals
- cycles.xlsx       iteration on (calcPr iterate, count 200, max change 1e-6): an interest ↔ cost of
                    debt ↔ coverage-rating loop (a VLOOKUP spread table whose blank third column
                    lies past the sheet's used range), a self-reference, cells downstream of the
                    loop; imported with `iterate`
- refused_raw.xlsx  not recalculated (LibreOffice drops data tables and breaks #REF!): a data
                    table, a link to another workbook, a reference to a missing sheet, #REF! (a
                    literal and a lookup table) and a cell depending on it
- conditional.xlsx  SUMIF(S), COUNTIF(S), AVERAGEIFS, MINIFS, MAXIFS (e28s01): text criteria on
                    constant cells (wildcards, blanks, case), whole columns, a sum range resized
                    by SUMIF, criteria compared per trial (formula criteria and formula cells in
                    the ranges, blank and text cells in criteria ranges, an #N/A cell), value
                    ranges with blank, text and logical cells, and refused criteria
- match_index.xlsx  MATCH and INDEX (e28s02): constant text keys (case, wildcards, a miss, keys
                    built with &, LEFT, MID, RIGHT), 2-D INDEX with MATCH folded at import, MATCH
                    and INDEX on formula keys (a row picked by a constant, whole columns, an
                    approximate MATCH), IFERROR/IFNA with display text fallbacks, NA(),
                    IF(c="-",0,c) over a display text cell, and refused cases
- dates.xlsx        date functions (e28s03) on date constants and formulas: YEAR, MONTH, DAY, DATE,
                    EDATE (month ends), EOMONTH, DAYS, WEEKDAY, NETWORKDAYS with a holiday range
                    (a blank cell and a duplicate), the Ofgem quarter pattern ROUNDUP(MONTH(d)/3,0)
- dates1904.xlsx    the same kind of cells in a workbook using the 1904 date system: date
                    functions are refused, arithmetic imports
- shared.xlsx       written by hand (openpyxl cannot write shared formulas, LibreOffice rewrites
                    them as plain formulas): shared formulas whose master cell is not the top-left
                    of their `ref` range (calamine expands those from the wrong cell) and one
                    whose master is; relative, mixed and absolute references, a range, another
                    sheet. Cached values computed here (LibreOffice recalculates the same values).
"""

import shutil
import subprocess
import sys
import tempfile
import zipfile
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


def text():
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Model"
    rows(ws, 1, [
        ("Do you have operating leases?", "Yes"),
        ("Capitalize R&D?", "no"),
        ("Lease expense", 120),
        ("Base", 1000),
        ("With leases", '=IF(B1="Yes",B4+B3,B4)'),
        ("R&D share", '=IF(B2<>"No",B4*0.1,0)'),
        ("Reversed", '=IF("YES"=B1,1,2)'),
        ("Blank switch", '=IF(B16="",5,6)'),
        ("Horizon", 3),
        ("Label copy", "=A4"),
        ("Size", '=IF(B4>500,"Large","Small")'),
        ("Reads size", "=B11*2"),
        ("Compares size", '=IF(B11="Large",1,0)'),
        ("Switch total", "=B5+B6+B7+B8"),
        ("Number switch", '=IF(B1=0,1,2)'),
        ("Override", None),
    ])
    ws["A20"], ws["A21"], ws["A22"] = "Year", "Cash flow", "Shown"
    for i, c in enumerate("DEFGH"):
        ws[f"{c}20"] = i + 1
        ws[f"{c}21"] = f'=IF({c}20>$B$9," ",{c}20*100)'
        ws[f"{c}22"] = f'=IF({c}20<=$B$9,{c}20*10,"")'
    rows(ws, 24, [
        ("Total cash flow", "=SUM(D21:H21)"),
        ("Present value", "=NPV(0.1,D21:H21)"),
        ("Shown total", "=SUM(D22:H22)+D22"),
    ])
    return wb


def text_functions():
    """Text-valued cells (e34): `&`, the text functions, TEXT, VALUE, IF with text branches, and
    the cases the importer refuses (a number outside General's exact range, locale VALUE)."""
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Model"
    rows(ws, 1, [
        ("Name", "  north  sea  "),
        ("Amount", 1234.5),
        ("Code", "ab-123"),
        ("Rate", 0.075),
        ("Numeric text", "42.5"),
        ("Blank", None),
        ("Big", 1e16),
        ("Money", "$1,200"),
        ("Small", 0.0001),
        ("Region", '="Region: "&TRIM(B1)'),
        ("Upper", "=UPPER(B3)"),
        ("Lower and blank", '=LOWER("ABC")&B6'),
        ("Left", "=LEFT(B3,2)"),
        ("Mid", "=MID(B3,4,3)"),
        ("Right", "=RIGHT(B3,3)"),
        ("Value", "=VALUE(B5)*2"),
        ("Text thousands", '=TEXT(B2,"#,##0.00")'),
        ("Text percent", '=TEXT(B4,"0.0%")'),
        ("Number joined", '="Total "&B2'),
        ("Rating", '=IF(B2>1000,"High","Low")&"!"'),
        ("Length", "=LEN(B10)"),
        ("Compares left", '=IF(B13="AB",B2,0)'),
        ("Copy", "=B10"),
        ("Joined", '=B10&" "&B17'),
        ("Literal value", '=VALUE("1e3")+1'),
        ("Number left", "=LEFT(B2,4)"),
        ("Big joined", '="x"&B7'),
        ("Small joined", '="x"&B9'),
        ("Formula joined", '="y"&(B2*2)'),
        ("Money value", "=VALUE(B8)"),
        ("Derived value", "=VALUE(B15)"),
        ("Reads big", "=LEN(B27)"),
        ("Reads small", "=LEN(B28)"),
        ("Reads formula", "=LEN(B29)"),
        ("Reads total", "=LEN(B19)"),
        ("Constant value", "=VALUE(RIGHT(B3,3))"),
    ])
    return wb


def text_lookups():
    """Text in lookup tables and text read as a number (e34s05): the possible texts are known at
    import (constant text cells, LEFT/MID/RIGHT of them), so plain decimals convert."""
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Model"
    for r, (label, key, band_key, band) in enumerate(
            [("Q1 2023", 1, 10, "Low"), ("Q2 2023", 2, 20, "Mid"), ("Q3 2023", 3, 30, "High"),
             ("Q4 2023", 4, 40, "Top")], 1):
        ws[f"D{r}"], ws[f"E{r}"], ws[f"G{r}"], ws[f"H{r}"] = label, key, band_key, band
    ws["J1"], ws["J2"] = "-", "12"
    rows(ws, 1, [
        ("Quarter number", "=1+2"),
        ("Label", "=INDEX(D1:D4,MATCH(B1,E1:E4,1))"),
        ("Quarter digit", "=VALUE(MID(B2,2,1))"),
        ("Year offset", "=RIGHT(B2,4)-2000"),
        ("Position", "=MATCH(B2,D1:D4,0)"),
        ("Band", "=VLOOKUP(B1*10,G1:H4,2)"),
        ("Negated year", "=-RIGHT(D2,4)"),
        ("Label as number", "=LEFT(B2,2)*1"),
        ("Spaced value", "=VALUE(MID(B2,2,2))"),
        ("Approximate text key", "=MATCH(B2,D1:D4,1)"),
        # IF(X="-",0,X): the texts of X reaching X's branch are plain decimals.
        ("Dash copy", "=J1"),
        ("Number copy", "=J2"),
        ("Guarded dash", '=IF(B11="-",0,B11)'),
        ("Guarded number", '=IF(B12="-",0,B12)*2'),
        ("Guard reversed", '=IF("-"<>B12,B12+1,0)'),
        ("Unguarded dash", '=IF(B11="x",0,B11)+1'),
        # IF(X="-","-",X*2) with X the constant "-": only the text branch is reachable (folded).
        ("Dash or doubled", '=IF(J1="-","-",J1*2)'),
        ("Dash via copy", '=IF(B11="-","-",B11*2)'),
    ])
    return wb


def xlookup():
    """XLOOKUP (e34s02) imported as INDEX/MATCH: number and constant text keys, a per-trial key,
    the not-found argument, a horizontal range; refused: approximate match mode, a wildcard key,
    ranges of different sizes."""
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Model"
    for r, (k, v) in enumerate([(10, 1.5), (20, 2.5), ("North", 3.5), (40, 4.5)], 1):
        ws[f"D{r}"], ws[f"E{r}"] = k, v
    for c, (k, v) in zip("GHI", [(1, 100), (2, 200), (3, 300)]):
        ws[f"{c}1"], ws[f"{c}2"] = k, v
    rows(ws, 1, [
        ("Key", 20),
        ("Number key", "=_xlfn.XLOOKUP(B1,D1:D4,E1:E4)"),
        ("Text key", '=_xlfn.XLOOKUP("north",D1:D4,E1:E4)'),
        ("Per-trial key", "=_xlfn.XLOOKUP(B1*2,D1:D4,E1:E4,-1)"),
        ("Not found", "=_xlfn.XLOOKUP(B1+1,D1:D4,E1:E4,0)"),
        ("Horizontal", "=_xlfn.XLOOKUP(2,G1:I1,G2:I2)"),
        ("Exact mode", "=_xlfn.XLOOKUP(B1,D1:D4,E1:E4,,0,1)"),
        ("Approximate mode", "=_xlfn.XLOOKUP(25,D1:D4,E1:E4,,-1)"),
        ("Wildcard key", '=_xlfn.XLOOKUP("N*",D1:D4,E1:E4)'),
        ("Different sizes", "=_xlfn.XLOOKUP(B1,D1:D4,E1:E3)"),
    ])
    return wb


def lookups():
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Model"
    t = wb.create_sheet("Tables")
    # Interest coverage → spread, with a text rating column no imported lookup returns.
    for r, (k, v, rating) in enumerate(
        [(0, 0.1, "D"), (1.5, 0.05, "B"), (3, 0.03, "BBB"), (5, 0.02, "A"), (8.5, 0.01, "AAA")], 2
    ):
        t[f"A{r}"], t[f"B{r}"], t[f"C{r}"] = k, v, rating
    wb.defined_names["spread_table"] = DefinedName("spread_table", attr_text="Tables!$A$2:$C$6")
    # Unlabelled tables (named by address) below the labelled ones.
    for r, (k, v) in enumerate([(3, 30), (1, 10), (4, 40), (2, 20)], 10):
        t[f"E{r}"], t[f"F{r}"] = k, v
    for i, c in enumerate("HIJKL"):
        t[f"{c}20"] = i + 1
        t[f"{c}21"] = 1.05 ** (i + 1)
    for r in range(2, 5):
        t[f"N{r}"] = r - 1
        t[f"O{r}"] = f"=N{r}*10"
        # Formula keys, a constant column and a text formula column no lookup returns (unlabelled,
        # rows 30-32, so the names of the cells above stay).
        t[f"H{r + 28}"] = f"=N{r}*2+Model!$B$2"
        t[f"I{r + 28}"] = r * 100
        t[f'J{r + 28}'] = f'="row "&N{r}'
    for r, (country, erp, tax) in enumerate(
        [("Brazil", 0.08, 0.34), ("France", 0.06, 0.25), ("Japan", 0.055, 0.31), ("Peru", 0.07, 0.295)], 2
    ):
        t[f"Q{r}"], t[f"R{r}"], t[f"S{r}"] = country, erp, tax
    # Text keys for approximate misses (sorted the same by Excel's documented order and
    # LibreOffice's collation): space and punctuation before letters, a hyphen in a shared
    # prefix, digits before letters; and a horizontal text table.
    for r, name in enumerate(
        ["Bank (Money Center)", "Banks (Regional)", "Guinea", "Guinea-Bissau", "New Zealand", "Newark",
         "Oil/Gas (Production)", "Oil/Gas Distribution", "United States", "Uruguay", "Zone 9"], 2
    ):
        t[f"U{r}"], t[f"V{r}"] = name, r / 100
    for i, (c, name) in enumerate(zip("HIJK", ["Alpha", "Delta", "Kilo", "Tango"])):
        t[f"{c}24"], t[f"{c}25"] = name, i + 1
    # A small table on the model sheet, labelled to its left.
    ws["D2"], ws["E2"], ws["F2"] = "Discount by size", 0, 0.0
    ws["E3"], ws["F3"], ws["E4"], ws["F4"] = 100, 0.05, 1000, 0.1
    rows(ws, 1, [
        ("Coverage", 4.2),
        ("Exact key", 3),
        ("Country", "france"),
        ("Year", 3),
        ("Unused country", None),
        ("Spread", "=VLOOKUP(B1,Tables!$A$2:$C$6,2)"),
        ("Spread exact", "=VLOOKUP(5,Tables!$A$2:$C$6,2,FALSE)"),
        ("Spread empty fourth", "=VLOOKUP(B2,Tables!$A$2:$C$6,2,)"),
        ("Growth", "=HLOOKUP(B4,Tables!$H$20:$L$21,2)"),
        ("Growth exact", "=HLOOKUP(B4+1,Tables!$H$20:$L$21,2,FALSE)"),
        ("Equity risk premium", "=VLOOKUP(B3,Tables!$Q$2:$S$5,2,FALSE)"),
        ("Tax rate", '=VLOOKUP("Japan",Tables!$Q$2:$S$5,3)'),
        ("Unsorted agrees", "=VLOOKUP(B2,Tables!$E$10:$F$13,2)"),
        ("Unsorted disagrees", "=VLOOKUP(2.5,Tables!$E$10:$F$13,2)"),
        ("Unsorted in expression", "=VLOOKUP(B2,Tables!$E$10:$F$13,2)*2"),
        ("Formula table", "=VLOOKUP(2,Tables!$N$2:$O$4,2)"),
        ("Rating", "=VLOOKUP(B1,Tables!$A$2:$C$6,3)"),
        ("Doubled coverage spread", "=VLOOKUP(B1*2,spread_table,2)"),
        ("Rating premium", "=VLOOKUP(B17,Tables!$Q$2:$S$5,2,FALSE)"),
        ("Size discount", "=VLOOKUP(500,E2:F4,2)"),
        ("Unused premium", "=IF(B5=0,0,VLOOKUP(B5,Tables!$Q$2:$S$5,2))"),
        ("Total", "=B6+B7+B8+B9+B10+B11+B12+B18+B20+B21"),
        ("Formula keys", "=VLOOKUP(B1+2,Tables!$H$30:$J$32,2)"),
        ("Formula keys exact", "=VLOOKUP(B2+4,Tables!$H$30:$J$32,2,FALSE)"),
        ("Formula column across", "=HLOOKUP(10,Tables!$N$2:$O$4,3,FALSE)"),
        # Approximate match of text keys the table lacks: the last key below, else #N/A.
        ("Text miss between", '=VLOOKUP("Germany",Tables!$Q$2:$S$5,2)'),
        ("Text miss below", '=VLOOKUP("Aruba",Tables!$Q$2:$S$5,2)'),
        ("Text miss above", '=VLOOKUP("zambia",Tables!$Q$2:$S$5,3)'),
        ("Text miss prefix", '=VLOOKUP("United States of America",Tables!$U$2:$V$12,2)'),
        ("Text miss space", '=VLOOKUP("NEWCASTLE",Tables!$U$2:$V$12,2)'),
        ("Text miss punctuation", '=VLOOKUP("Oil/Gas (Refining)",Tables!$U$2:$V$12,2)'),
        ("Text miss hyphen", '=VLOOKUP("Guinea-Conakry",Tables!$U$2:$V$12,2)'),
        ("Text miss digit", '=VLOOKUP("Zone B",Tables!$U$2:$V$12,2)'),
        ("Industry", "Banks"),
        ("Industry spread", "=VLOOKUP(B34,Tables!$U$2:$V$12,2)"),
        ("Text miss across", '=HLOOKUP("Echo",Tables!$H$24:$K$25,2)'),
        # Not certain: a space against a hyphen (Excel ignores hyphens); refused.
        ("Text miss uncertain", '=VLOOKUP("Guinea Bissau",Tables!$U$2:$V$12,2)'),
    ])
    return wb


def conditional():
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Model"
    d = wb.create_sheet("Data")
    d.append(["Region", "Year", "Amount", "Flag", "Code", "Label", "Status", "Paid"])
    data = [
        ("North", 2024, 10, "=B2*2", 1, "a5", "=1", 1),
        ("South", 2025, 20.5, "=B3*2", 2, "x", "=NA()", 2),
        ("north", 2025, None, "=B4*2", None, "5", "=3", 3),
        ("East", None, 40, "=C2+1", 3, "y", "=4", 4),
        (None, 2026, "n/a", "=B6*2", 2, "z", "=5", 5),
        ("North", 2027, 15, "=B7*2", 1, "q", "=6", True),
        ("South", 2026, 70, "=B8*2", 5, "r", "=7", 7),
        ("Northeast", 2025, 0.25, "=B9*2", 4, "s", "=8", 8),
        ("west", 2024, -3, "=B10*2", 1, "t", "=9", 9),
    ]
    for row in data:
        d.append(list(row))
    rows(ws, 1, [
        ("Cut year", "=2024+1"),
        ("Code cut", "=1+1"),
        ("Blank criterion", None),
        ("North text sum", '=SUMIFS(Data!C:C,Data!A:A,"North")'),
        ("North lower", '=SUMIF(Data!A2:A10,"north",Data!C2:C10)'),
        ("Not North resized", '=SUMIF(Data!A2:A10,"<>North",Data!C2)'),
        ("Blanks in column", '=COUNTIF(Data!A:A,"")'),
        ("Wildcard th", '=COUNTIF(Data!A:A,"*th")'),
        ("Wildcard one", '=COUNTIF(Data!A2:A10,"?ast")'),
        ("Wildcard escaped", '=COUNTIF(Data!F2:F10,"~*")'),
        ("North from 2025", '=COUNTIFS(Data!A2:A10,"North",Data!B2:B10,">=2025")'),
        ("Average not South", '=AVERAGEIFS(Data!C2:C10,Data!A2:A10,"<>South")'),
        ("Min North", '=_xlfn.MINIFS(Data!C2:C10,Data!A2:A10,"North*")'),
        ("Max not blank", '=_xlfn.MAXIFS(Data!C2:C10,Data!A2:A10,"<>")'),
        ("Code over 2", '=SUMIF(Data!E2:E10,">2")'),
        ("Blank criterion count", "=COUNTIF(Data!E2:E10,B3)"),
        ("Equal criterion cell", '=SUMIFS(Data!C2:C10,Data!E2:E10,"="&5)'),
        ("From cut year", '=SUMIFS(Data!C2:C10,Data!B2:B10,">="&B1)'),
        ("Cut year equal", "=SUMIFS(Data!C2:C10,Data!B2:B10,B1)"),
        ("Flag over", '=SUMIFS(Data!C2:C10,Data!D2:D10,">"&B1*2)'),
        ("North not cut", '=SUMIFS(Data!C2:C10,Data!A2:A10,"North*",Data!B2:B10,"<>"&B1)'),
        ("Codes not cut", '=COUNTIFS(Data!E:E,"<>"&B2)'),
        ("Average at cut", "=AVERAGEIFS(Data!C2:C10,Data!B2:B10,B1)"),
        ("Max flag", '=_xlfn.MAXIFS(Data!C2:C10,Data!D2:D10,"<"&B1*2)'),
        ("Min flag", '=_xlfn.MINIFS(Data!C2:C10,Data!D2:D10,">"&B1*2,Data!A2:A10,"<>East")'),
        ("Status not cut", '=COUNTIF(Data!G2:G10,"<>"&B2)'),
        ("Status sum", '=SUMIFS(Data!E2:E10,Data!G2:G10,">"&B2)'),
        ("Count of years", '=COUNTIFS(Data!B2:B10,">0",Data!B2:B10,"<"&B1+2)'),
        ("Total", "=B4+B5+B6+B11+B18+B20"),
        # Refused: ordered text, shapes, numeric text, wildcard on numbers, text on formulas.
        ("Ordered text", '=COUNTIF(Data!A2:A10,">M")'),
        ("Shapes", '=SUMIFS(Data!C2:C5,Data!A2:A6,"North")'),
        ("Numeric text", "=COUNTIF(Data!F2:F10,5)"),
        ("Wildcard numbers", '=COUNTIF(Data!B2:B10,"*5")'),
        ("Date criterion", '=COUNTIF(Data!B2:B10,">1/1/2020")'),
        ("Logical values", '=SUMIF(Data!A2:A10,"North",Data!H2:H10)'),
        ("Logical criteria", "=COUNTIF(Data!H2:H10,1)"),
    ])
    return wb


def match_index():
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Model"
    d = wb.create_sheet("Data")
    d.append(["Region", 2024, 2025, 2026, None, "Code", "Rate", "Key", "Month"])
    for row in [
        ("North", 1.5, 2.5, 3.5, None, 10, 0.1, "North 1", "Dec 2019"),
        ("South", 4, None, 6, None, 20, 0.2, "South 2", "Jan 2020"),
        ("East", 7, 8, 9, None, 30, 0.3, "East 3", "<5"),
        ("Southwest", 10, 11, "=C5*2", None, 40, 0.4, None, None),
        ("West", 13, 14, 15, None, 50, 0.5, None, None),
    ]:
        d.append(list(row))
    rows(ws, 1, [
        ("Region name", "East"),
        ("Year", "=2024+1"),
        ("Code", "=10*3"),
        ("Approximate code", "=10*3+5"),
        ("Amount", "=B2*0"),
        ("Long name", "Easterly"),
        ("Part a", "South"),
        ("Part b", 2),
        ("Text position", '=MATCH("north",Data!A:A,0)'),
        ("Wildcard position", '=MATCH("Sou*",Data!A2:A6,0)'),
        ("Missing position", '=MATCH("Nowhere",Data!A2:A6,0)'),
        ("Two-way fold", '=INDEX(Data!B2:D6,MATCH("East",Data!A2:A6,0),MATCH(2026,Data!B1:D1,0))'),
        ("Cell key fold", "=INDEX(Data!A1:D6,MATCH(B1,Data!A1:A6,0),3)"),
        ("Year column", "=MATCH(B2,Data!B1:D1,0)"),
        ("Row by constant", "=INDEX(Data!B2:D6,3,MATCH(B2,Data!B1:D1,0))"),
        ("Both per trial", "=INDEX(Data!B2:D6,MATCH(B3,Data!F2:F6,0),MATCH(B2,Data!B1:D1,0))"),
        ("Approximate", "=MATCH(B4,Data!F2:F6,1)"),
        ("Whole column", "=INDEX(Data!G:G,MATCH(B3,Data!F:F,0))"),
        ("Whole columns 2-D", "=INDEX(Data!B:D,MATCH(B3,Data!F:F,0),2)"),
        ("Caught miss", '=IFERROR(MATCH("zzz",Data!A2:A6,0),"-")'),
        ("Not available", '=_xlfn.IFNA(VLOOKUP(B2,Data!B1:D2,2,FALSE),"-")'),
        ("Display error", '=IFERROR(1/B5,"-")'),
        ("Left key", "=MATCH(LEFT(B6,4),Data!A2:A6,0)"),
        ("Joined key", '=MATCH(B7&" "&B8,Data!H2:H4,0)'),
        ("Mid key", '=MATCH(MID("xWestx",2,4)&RIGHT("ab",0),Data!A2:A6,0)'),
        ("NA caught", "=_xlfn.IFNA(NA(),5)"),
        ("Total", "=B9+B10+B12+B13+B14+B15+B16+B17+B18+B19+B23+B24+B25+B26"),
        # Refused: text in a per-trial INDEX table, approximate MATCH over text, a 2-D MATCH.
        ("Text table", "=INDEX(Data!A2:D6,MATCH(B3,Data!F2:F6,0),B5+2)"),
        ("Approximate over text", "=MATCH(B4,Data!A2:A6,1)"),
        ("Two-D match", "=MATCH(B2,Data!B1:D2,0)"),
        ("Unreachable text", "=INDEX(Data!A2:D6,MATCH(B3,Data!F2:F6,0),MATCH(B2,Data!A1:D1,0))"),
        # A display text cell read through IF(c="-", 0, c).
        ("Display source", '=IF(B5=0,"-",B5+1)'),
        ("Guarded", '=IF(B32="-",0,B32)*2+1'),
        ("Guarded not", '=IF(B32<>"-",B32,0)+5'),
        # Lookup keys are text as written, never dates or operators; a sum of blank cells is 0.
        ("Date-like key", '=MATCH("jan 2020",Data!I2:I4,0)'),
        ("Operator key", '=MATCH("<5",Data!I2:I4,0)'),
        ("Empty sum", '=IFERROR(SUM(Data!E2:E6),"")'),
    ])
    return wb


def dates(epoch1904=False):
    import datetime as dt

    wb = openpyxl.Workbook()
    if epoch1904:
        from openpyxl.utils.datetime import CALENDAR_MAC_1904
        wb.epoch = CALENDAR_MAC_1904
    ws = wb.active
    ws.title = "Model"
    h = wb.create_sheet("Holidays")
    for r, v in enumerate([dt.datetime(2023, 4, 7), dt.datetime(2023, 4, 10), None,
                           dt.datetime(2023, 4, 10), dt.datetime(2023, 4, 8)], 1):
        h.cell(r, 1, v)
    rows(ws, 1, [
        ("Start", dt.datetime(2023, 1, 31)),
        ("Months", "=1+1"),
        ("End", "=B1+90"),
        ("Year", "=YEAR(B1)"),
        ("Month", "=MONTH(B3)"),
        ("Day", "=DAY(B3)"),
        ("Quarter", "=ROUNDUP(MONTH(B3)/3,0)"),
        ("Next month", "=DATE(YEAR(B1),MONTH(B1)+1,1)"),
        ("Month end later", "=EDATE(B1,1)"),
        ("Two months later", "=EDATE(B1,B2)"),
        ("Month end", "=EOMONTH(B1,B2)"),
        ("Days", "=_xlfn.DAYS(B3,B1)"),
        ("Weekday", "=WEEKDAY(B3,2)"),
        ("Working days", "=NETWORKDAYS(B1,B3)"),
        ("Working days off", "=NETWORKDAYS(B1,B3,Holidays!A1:A5)"),
        ("Leap", "=DAY(DATE(2024,2,29)+365)"),
        ("Total", "=B4+B5+B6+B7+B12+B13+B14+B15"),
        ("Plain", "=B2*10"),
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
        ("Reads text", "=B2*2"),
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


def cycles():
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Model"
    t = wb.create_sheet("Tables")
    # Coverage → spread; column C (a rating column) is left blank on purpose.
    for r, (k, v) in enumerate([(-1000, 0.12), (1.5, 0.06), (3, 0.03), (5, 0.015), (8.5, 0.007)], 2):
        t[f"A{r}"], t[f"B{r}"] = k, v
    rows(ws, 1, [
        ("EBIT", 120),
        ("Tax rate", 0.25),
        ("Debt share", 0.4),
        ("Firm value", "=(B1-B6)*(1-B2)/0.08+B6"),
        ("Debt", "=B4*B3"),
        ("Interest expense", "=B5*B8"),
        ("Interest coverage", "=IF(B6>0,B1/B6,100)"),
        ("Cost of debt", "=0.04+VLOOKUP(B7,Tables!$A$2:$C$6,2)"),
        ("Rating column", "=VLOOKUP(B7,Tables!$A$2:$C$6,3)"),
        ("Equity value", "=B4-B5"),
        ("Halving", "=B11/2+1"),
        ("After-tax cost of debt", "=B8*(1-B2)"),
    ])
    wb.calculation.iterate = True
    wb.calculation.iterateCount = 200
    wb.calculation.iterateDelta = 1e-6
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
        ("Broken reference", "=#REF!"),
        ("Broken table", "=VLOOKUP(B1,#REF!,2)"),
        ("Depends on broken", "=B5+1"),
    ])
    ws["D1"] = "=B1*100"
    for r in range(2, 5):
        ws[f"C{r}"] = r / 100
    ws["D2"] = DataTableFormula("D2:D4", r1="B1", dt2D=False, dtr=False)
    return wb


def shared():
    """Model!D1 holds `ref="C1:D4"` (C1 has its own formula), Model!F6 holds `ref="E6:G7"` (E6 has
    its own formula), Model!H1 holds `ref="H1:H4"` (master at the corner)."""
    model = {(r, c): v for r in range(1, 5) for c, v in (("A", r), ("B", 10 * r))}
    data = {(r, c): v for r in range(1, 5) for c, v in (("A", 100 * r), ("B", 1000 * r))}
    cols = "ABCDEFGH"

    def shift(c, d):
        return cols[cols.index(c) + d]

    # cell → (formula XML, value); values evaluated in Python with the child's offset from the master.
    cells = {}
    cells[(1, "C")] = ("<f>A1*2</f>", model[(1, "A")] * 2)
    for r in range(1, 5):
        for c in "CD":
            if (r, c) == (1, "C"):
                continue
            k = shift("B", cols.index(c) - cols.index("D"))  # B1 seen from (r, c)
            v = model[(r, k)] * 2 + 1 + model[(1, k)] + data[(r, k)] + sum(
                model[(r, x)] for x in cols[: cols.index(k) + 1])
            f = ('<f t="shared" ref="C1:D4" si="0">B1*2+$A$1+B$1+\'Data sheet\'!B1+SUM($A1:B1)</f>'
                 if (r, c) == (1, "D") else '<f t="shared" si="0"/>')
            cells[(r, c)] = (f, v)
    for r in range(1, 5):
        cells[(r, "H")] = ('<f t="shared" ref="H1:H4" si="1">D1+1</f>' if r == 1 else '<f t="shared" si="1"/>',
                           cells[(r, "D")][1] + 1)
    cells[(6, "E")] = ("<f>A1</f>", model[(1, "A")])
    for r in (6, 7):
        for c in "EFG":
            if (r, c) == (6, "E"):
                continue
            k = shift("C", cols.index(c) - cols.index("F"))  # C1 seen from (r, c)
            v = (cells[(r - 5, k)][1] if (r - 5, k) in cells else model[(r - 5, k)]) * 10 + model[(r - 5, "B")]
            f = ('<f t="shared" ref="E6:G7" si="2">C1*10+$B1</f>'
                 if (r, c) == (6, "F") else '<f t="shared" si="2"/>')
            cells[(r, c)] = (f, v)
    model_cells = {**{k: ("", v) for k, v in model.items()}, **cells}

    def sheet(cs):
        out = []
        for r in sorted({r for r, _ in cs}):
            row = "".join(f'<c r="{c}{r}">{f}<v>{v!r}</v></c>'
                          for (rr, c), (f, v) in sorted(cs.items(), key=lambda kv: cols.index(kv[0][1]))
                          if rr == r)
            out.append(f'<row r="{r}">{row}</row>')
        return ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<worksheet xmlns='
                f'"{MAIN}"><sheetData>{"".join(out)}</sheetData></worksheet>')

    rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
    ct = "application/vnd.openxmlformats-officedocument.spreadsheetml"
    parts = {
        "[Content_Types].xml": (
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
            '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
            '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
            '<Default Extension="xml" ContentType="application/xml"/>'
            f'<Override PartName="/xl/workbook.xml" ContentType="{ct}.sheet.main+xml"/>'
            f'<Override PartName="/xl/worksheets/sheet1.xml" ContentType="{ct}.worksheet+xml"/>'
            f'<Override PartName="/xl/worksheets/sheet2.xml" ContentType="{ct}.worksheet+xml"/></Types>'),
        "_rels/.rels": (
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
            '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
            f'<Relationship Id="rId1" Type="{rel}/officeDocument" Target="xl/workbook.xml"/></Relationships>'),
        "xl/workbook.xml": (
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
            f'<workbook xmlns="{MAIN}" xmlns:r="{rel}"><sheets>'
            '<sheet name="Model" sheetId="1" r:id="rId1"/><sheet name="Data sheet" sheetId="2" r:id="rId2"/>'
            '</sheets></workbook>'),
        "xl/_rels/workbook.xml.rels": (
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
            '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
            f'<Relationship Id="rId1" Type="{rel}/worksheet" Target="worksheets/sheet1.xml"/>'
            f'<Relationship Id="rId2" Type="{rel}/worksheet" Target="worksheets/sheet2.xml"/></Relationships>'),
        "xl/worksheets/sheet1.xml": sheet(model_cells),
        "xl/worksheets/sheet2.xml": sheet({k: ("", v) for k, v in data.items()}),
    }
    with zipfile.ZipFile(OUT / "shared.xlsx", "w", zipfile.ZIP_DEFLATED) as z:
        for name, xml in parts.items():
            z.writestr(zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0)), xml)


MAIN = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"


def recalc(wb, name, tmp, also=()):
    raw = tmp / name
    wb.save(raw)
    out = tmp / "out"
    for ext in ("xlsx", *also):
        subprocess.run([SOFFICE, "--headless", "--calc", "--convert-to", ext, "--outdir", str(out), str(raw)],
                       check=True, capture_output=True)
        shutil.copy(out / f"{raw.stem}.{ext}", OUT / f"{raw.stem}.{ext}")


def main(only):
    OUT.mkdir(parents=True, exist_ok=True)

    def want(name):
        return not only or name in only

    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        for name, build, also in [
            ("arithmetic", arithmetic, ()),
            ("cross_sheet", cross_sheet, ("ods", "xls")),
            ("names", names, ()),
            ("refused", refused, ()),
            ("text", text, ()),
            ("text_functions", text_functions, ()),
            ("text_lookups", text_lookups, ()),
            ("xlookup", xlookup, ()),
            ("lookups", lookups, ()),
            ("cycles", cycles, ()),
            ("conditional", conditional, ()),
            ("match_index", match_index, ()),
            ("dates", dates, ()),
            ("dates1904", lambda: dates(epoch1904=True), ()),
        ]:
            if want(name):
                recalc(build(), f"{name}.xlsx", tmp, also=also)
    if want("refused_raw"):
        refused_raw().save(OUT / "refused_raw.xlsx")
    if want("shared"):
        shared()
    print(f"wrote fixtures to {OUT}", file=sys.stderr)


if __name__ == "__main__":
    main(sys.argv[1:])
