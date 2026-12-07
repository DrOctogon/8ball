# /// script
# requires-python = ">=3.11"
# dependencies = ["scipy>=1.15", "numpy>=2.2", "openpyxl>=3.1"]
# ///
"""Oracle fixtures for the Excel functions of e15s04 (NORMSDIST, NORM.S.DIST, STDEV, VLOOKUP, HLOOKUP)
and e28 (conditional aggregates, MATCH/INDEX, dates).

- NORMSDIST / NORM.S.DIST: scipy.stats.norm.cdf and .pdf.
- STDEV / STDEV.S / STDEV.P: numpy std with ddof=1 / ddof=0.
- VLOOKUP / HLOOKUP: expected results written by hand from Excel's documented semantics on
  numeric keys (approximate match = last key <= lookup value on a sorted key column, so a tie
  resolves to the last equal key; exact match = first equal key; not found → #N/A; index
  truncated, outside the table → #REF!; errors are `null`). The script cross-checks every case
  by building an xlsx with openpyxl, recalculating it with LibreOffice
  (`soffice --headless --calc --convert-to xlsx`) and reading the cached values back; it stops
  on any disagreement. Without soffice it says so and writes the fixture unchecked.

- e28 formula groups (`GROUPS`): each group's inputs are written to a sheet and each 8ball
  expression is written as the Excel formula over those cells (names replaced by addresses,
  `_xlfn.` added where the file format needs it); the expected value is LibreOffice's
  recalculated one (an error is `null`), except where a case gives Excel's documented value
  (`excel`) because LibreOffice differs (stated in `why`). Without soffice the groups are not
  written. An expected text value (e34 text functions) is a string.

Run:  uv run --with scipy --with numpy --with openpyxl python oracles/gen_excel_functions.py
      → oracles/fixtures/excel_functions.json
"""
import datetime
import json
import shutil
import subprocess
import tempfile
from pathlib import Path

import numpy as np
import openpyxl
import scipy
from openpyxl.utils import get_column_letter
from scipy import stats

OUT = Path(__file__).parent / "fixtures" / "excel_functions.json"
SOFFICE = shutil.which("soffice") or "/opt/homebrew/bin/soffice"

Z = [-38.0, -37.5, -20.0, -10.0, -8.5, -6.0, -5.0, -3.2, -2.0, -1.96, -1.0, -0.5, -1e-9, 0.0,
     1e-9, 0.25, 0.5, 1.0, 1.644853626951, 1.96, 2.326, 3.0, 4.5, 6.0, 8.0, 9.0, 38.0]
normal = [{"z": z, "cdf": float(stats.norm.cdf(z)), "pdf": float(stats.norm.pdf(z))} for z in Z]

rng = np.random.default_rng(20261205)
samples = {
    "two": [1.0, 2.0],
    "lboval": [0.12, 0.085, 0.1, 0.095, 0.11],
    # Rounded so every value has < 16 significant digits: serde_json (without float_roundtrip)
    # then parses them exactly.
    "large_offset": list(np.round(1e9 + rng.normal(0, 1, 12), 6)),
    "mixed": list(np.round(rng.normal(-3, 50, 30), 9)),
    "constant": [4.2, 4.2, 4.2],
}
stdev = [
    {"name": k, "values": [float(x) for x in v], "sample": float(np.std(v, ddof=1)),
     "population": float(np.std(v, ddof=0))}
    for k, v in samples.items()
]

TABLES = {
    # Rating-style table: first column ascending with a tie at 0.65.
    "spreads": [[-100000, 0.12, 1], [0.2, 0.10, 2], [0.65, 0.08, 3], [0.65, 0.07, 4],
                [1.25, 0.05, 5], [3, 0.02, 6]],
    # Horizontal table: first row ascending with a tie at 10.
    "steps": [[0, 10, 10, 20, 50], [1, 2, 3, 4, 5], [0.5, 0.4, 0.3, 0.2, 0.1]],
    # Unsorted key column: exact match only.
    "codes": [[3, 30], [1, 10], [2, 20]],
}
NA = None
# (function, table, key, index, approximate (None = omitted, else TRUE/FALSE), expected)
CASES = [
    ("VLOOKUP", "spreads", -1e6, 2, None, NA),          # below the first key
    ("VLOOKUP", "spreads", -100000, 2, None, 0.12),     # equal to the first key
    ("VLOOKUP", "spreads", 0.1, 2, True, 0.12),
    ("VLOOKUP", "spreads", 0.2, 2, True, 0.10),         # boundary
    ("VLOOKUP", "spreads", 0.65, 2, True, 0.07),        # tie: last equal key
    ("VLOOKUP", "spreads", 0.65, 2, False, 0.08),       # tie: first equal key
    ("VLOOKUP", "spreads", 0.7, 3, True, 4),
    ("VLOOKUP", "spreads", 1.25, 2, False, 0.05),       # exact hit
    ("VLOOKUP", "spreads", 0.3, 2, False, NA),          # exact miss
    ("VLOOKUP", "spreads", 3, 2, None, 0.02),           # last key
    ("VLOOKUP", "spreads", 1e9, 2, None, 0.02),         # above the last key
    ("VLOOKUP", "spreads", 1.3, 2.9, None, 0.05),       # index truncated
    ("VLOOKUP", "spreads", 1.3, 1, None, 1.25),         # index 1 returns the key
    ("VLOOKUP", "spreads", 1.3, 4, None, NA),           # index past the table (#REF!)
    ("VLOOKUP", "spreads", 1.3, 0, None, NA),           # index below 1 (#VALUE!)
    ("VLOOKUP", "codes", 2, 2, False, 20),
    ("VLOOKUP", "codes", 3, 2, False, 30),
    ("VLOOKUP", "codes", 4, 2, False, NA),
    ("HLOOKUP", "steps", -1, 2, None, NA),
    ("HLOOKUP", "steps", 0, 2, None, 1),
    ("HLOOKUP", "steps", 5, 3, True, 0.5),
    ("HLOOKUP", "steps", 10, 2, True, 3),               # tie: last equal key
    ("HLOOKUP", "steps", 10, 2, False, 2),              # tie: first equal key
    ("HLOOKUP", "steps", 49.9, 3, True, 0.2),
    ("HLOOKUP", "steps", 50, 2, True, 5),
    ("HLOOKUP", "steps", 1000, 2, None, 5),
    ("HLOOKUP", "steps", 15, 2, False, NA),
    ("HLOOKUP", "steps", 20, 3, False, 0.2),
    ("HLOOKUP", "steps", 20, 4, False, NA),             # row past the table (#REF!)
]


# e28 formula groups. Inputs: a number (one cell), a list (a column), a table (rows). `None` is a
# blank cell; in the 8ball model the list becomes a one-column table whose cell names the node
# `missing: NA()` (the importer's representation of blank and text cells in criteria ranges).
# Cases: an 8ball expression, or (expression, Excel's value, why LibreOffice differs).
GROUPS = {
    "conditional": {
        "inputs": {
            "region": [1, 2, 1, 3, 2, 1, None, 2],
            "amount": [10, 20.5, 30, 40, 0, 60, 70, 0.25],
            "year": [2024, 2025, 2025, 2026, 2027, 2025, 2024, 2026],
            "fracs": [0.1, 0.1 + 0.2, 0.3, 1 / 3, 0.2, 1 / 3 + 1e-14],
            "fracs_value": [1, 2, 4, 8, 16, 32],
            "grid": [[1, 2, 3], [4, 5, 6]],
            "grid_key": [[1, 0, 1], [0, 1, 1]],
            "threshold": 2025,
            "third": 1 / 3,
            "near": 0.1 + 0.2,
        },
        "cases": [
            "SUMIFS(amount, region, 1)",
            "SUMIFS(amount, region, \"<>1\")",          # the blank region is selected
            "SUMIFS(amount, region, \">=2\", year, \"<2026\")",
            "SUMIFS(amount, year, \">=\" & threshold)",
            "SUMIFS(amount, year, \">\" & threshold, region, 2)",
            "SUMIFS(amount, year, threshold)",
            "SUMIFS(amount, region, 4)",                # nothing selected
            "SUMIF(region, 2, amount)",
            "SUMIF(amount, \">20\")",
            "SUMIF(amount, \"<=0.25\")",
            "SUMIF(region, \"=1\", amount)",
            "COUNTIF(region, \"<>2\")",                 # counts the blank
            "COUNTIF(region, 0)",                       # a blank is not 0
            "COUNTIF(region, \">0\")",
            "COUNTIFS(region, 1, year, 2025)",
            "COUNTIFS(region, \"<3\", year, \"<>2025\", amount, \">=10\")",
            "COUNTIF(fracs, 0.3)",                      # 0.1 + 0.2 equals 0.3 (relative 2^-48)
            "COUNTIF(fracs, near)",
            "COUNTIF(fracs, \"<0.3\")",
            "COUNTIF(fracs, \"<=\" & third)",            # 1/3 as text has 15 digits
            "COUNTIF(fracs, third)",                    # 1/3 + 1e-14 is not 1/3
            "SUMIFS(fracs_value, fracs, \">\" & near)",
            "SUMIFS(fracs_value, fracs, \">=\" & third)",
            "AVERAGEIFS(amount, region, 1)",
            "AVERAGEIFS(amount, year, \">=2026\")",
            "AVERAGEIFS(amount, region, 9)",            # #DIV/0!
            "MINIFS(amount, region, 2)",
            "MAXIFS(amount, region, 2)",
            "MAXIFS(amount, region, \"<>2\", year, 2025)",
            "MINIFS(amount, region, 9)",                # 0 when nothing is selected
            "MAXIFS(amount, region, 9)",
            "SUMIFS(grid, grid_key, 1)",
            "COUNTIFS(grid, \">2\", grid_key, 1)",
        ],
    },
    "lookup": {
        "inputs": {
            "asc": [10, 20, 20, 30, 50],
            "desc": [50, 30, 20, 20, 10],
            "codes": [3, 1, 4, 1, 5],
            "gaps": [1, None, 3, None],
            "grid": [[1, 2, 3], [4, 5, 6], [7, 8, 9]],
            "across": [[10, 20, 30]],
        },
        "cases": [
            "MATCH(20, asc)",                           # ties: binary search
            "MATCH(25, asc, 1)",
            "MATCH(5, asc, 1)",                         # below the first value
            "MATCH(100, asc, 1)",
            "MATCH(20, asc, 0)",                        # first equal value
            "MATCH(21, asc, 0)",                        # not found
            "MATCH(20, desc, -1)",
            "MATCH(25, desc, -1)",
            "MATCH(60, desc, -1)",
            "MATCH(5, desc, -1)",
            "MATCH(1, codes, 0)",
            "MATCH(0, gaps, 0)",                        # a blank is not 0
            "MATCH(3, gaps, 0)",
            "MATCH(20, across, 0)",
            "MATCH(31, across, 1)",
            "INDEX(grid, 2, 3)",
            "INDEX(grid, 3.9, 1.2)",                    # truncated
            "INDEX(grid, 4, 1)",                        # #REF!
            "INDEX(across, 2)",
            "INDEX(asc, 4)",
            "INDEX(asc, 6)",
            "INDEX(asc, 2, 1)",
            "INDEX(grid, MATCH(4, codes, 0), MATCH(30, across, 0))",
            "IFNA(MATCH(21, asc, 0), -1)",
            "IFNA(MATCH(20, asc, 0), -1)",
            "IFNA(NA(), 3)",
            "IFNA(1/0, 7)",                             # #DIV/0! is not #N/A
            "IFERROR(MATCH(21, asc, 0), -2)",
        ],
    },
    "dates": {
        "inputs": {
            "hols": [45001, 45006, 45001, 45005, 44999],
            "pi_day": 45000,
            "evening": 45000.75,
        },
        "cases": [
            "YEAR(pi_day)", "MONTH(pi_day)", "DAY(pi_day)",
            "YEAR(evening)", "DAY(evening)",                # the time of day is dropped
            "DAY(43890)", "MONTH(43890)",                   # 2020-02-29
            "YEAR(61)", "MONTH(61)", "DAY(61)",             # 1900-03-01
            "YEAR(2958465)", "MONTH(2958465)", "DAY(2958465)",
            "DATE(2023, 3, 14)", "DATE(2020, 2, 29)", "DATE(2021, 2, 29)",
            "DATE(2020, 13, 1)", "DATE(2020, 1, 0)", "DATE(2020, -1, 15)", "DATE(2020, 1, 1.9)",
            "DATE(99, 12, 31)", "DATE(1900, 3, 1)", "DATE(2000, 2, 30)",
            "DATE(10000, 1, 1)", "DATE(-1, 1, 1)",
            "EDATE(43861, 1)",                              # 2020-01-31 → 2020-02-29
            "EDATE(43890, 12)",                             # 2020-02-29 → 2021-02-28
            "EDATE(43861, -2)", "EDATE(43861.7, 1)", "EDATE(pi_day, 0)", "EDATE(44196, 2)",
            "EOMONTH(43861, 1)", "EOMONTH(pi_day, -1)", "EOMONTH(pi_day, 0)", "EOMONTH(pi_day, 13)",
            "EOMONTH(evening, -14)",
            "DAYS(pi_day, 44000)", "DAYS(44000, pi_day)", "DAYS(evening, 44000.25)",
            "WEEKDAY(pi_day)", "WEEKDAY(pi_day, 2)", "WEEKDAY(pi_day, 3)", "WEEKDAY(pi_day, 11)",
            "WEEKDAY(pi_day, 12)", "WEEKDAY(pi_day, 13)", "WEEKDAY(pi_day, 14)",
            "WEEKDAY(pi_day, 15)", "WEEKDAY(pi_day, 16)", "WEEKDAY(pi_day, 17)",
            "WEEKDAY(evening, 2)", "WEEKDAY(pi_day, 4)",
            "WEEKDAY(1)", "WEEKDAY(60)", "WEEKDAY(61)", "WEEKDAY(0)",
            "NETWORKDAYS(pi_day, 45030)", "NETWORKDAYS(45030, pi_day)", "NETWORKDAYS(pi_day, pi_day)",
            "NETWORKDAYS(44996, 44997)",                    # a weekend
            "NETWORKDAYS(pi_day, 45030, hols)",             # a duplicate, a Sunday, one outside
            "NETWORKDAYS(evening, 45001.9)", "NETWORKDAYS(1, 100)",
            # Before 1900-03-01 LibreOffice counts from 1899-12-30 without 1900-02-29; Excel's
            # documented 1900 system (serial 60 = 1900-02-29, serial 1 = 1900-01-01) is used.
            ("YEAR(0)", 1900, "Excel's serial 0 is 1900-01-00"),
            ("MONTH(0)", 1, "Excel's serial 0 is 1900-01-00"),
            ("DAY(0)", 0, "Excel's serial 0 is 1900-01-00"),
            ("DAY(60)", 29, "Excel's serial 60 is 1900-02-29"),
            ("MONTH(60)", 2, "Excel's serial 60 is 1900-02-29"),
            ("DAY(59)", 28, "Excel's serial 59 is 1900-02-28"),
            ("DAY(1)", 1, "Excel's serial 1 is 1900-01-01"),
            ("DATE(1900, 2, 29)", 60, "Excel's 1900-02-29"),
            ("DATE(1900, 3, 0)", 60, "the day before 1900-03-01 is Excel's 1900-02-29"),
            ("DATE(1900, 1, 1)", 1, "Excel's serial 1 is 1900-01-01"),
            ("EOMONTH(1, 1)", 60, "February 1900 ends on Excel's 1900-02-29"),
            ("EDATE(59, 1)", 88, "Excel's serial 59 is 1900-02-28, a month later 1900-03-28"),
            ("EDATE(60, 12)", 425, "1900-02-29 a year later is 1901-02-28"),
            # LibreOffice has dates past 9999-12-31 and before its 1899-12-30; Excel does not.
            ("YEAR(2958466)", None, "Excel's last date is 9999-12-31 (serial 2958465): #NUM!"),
            ("YEAR(-1)", None, "Excel has no serial below 0: #NUM!"),
        ],
    },
    # e34: text functions. Inputs are text or number cells; an expected text value is a string.
    "text": {
        "inputs": {
            "word": "Monte",
            "spaced": "  Hello   World ",
            "pct": " 12.5% ",
            "num": 1234.5678,
            "frac": 0.125,
            "neg": -2.5,
        },
        "cases": [
            "LEFT(word, 2)",
            "LEFT(word)",
            "RIGHT(word, 3)",
            "RIGHT(word, 9)",
            "MID(word, 2, 3)",
            "LEN(MID(word, 9, 2))",  # "" (a blank cell when read back)
            "LEN(MID(word, 0, 2))",
            "LEN(LEFT(word, -1))",
            "LEN(word)",
            "LEN(spaced)",
            "UPPER(word)",
            "LOWER(word)",
            "TRIM(spaced)",
            "VALUE(pct)",
            "VALUE(\"1e3\")",
            "VALUE(\" -12.5 \")",
            "VALUE(word)",
            "word & \"-\" & num",
            "frac & \"\"",
            "1/3 & \"\"",
            "neg & word",
            "CONCATENATE(word, \" \", num)",
            "TEXT(num, \"0.00\")",
            "TEXT(num, \"0\")",
            "TEXT(num, \"#,##0\")",
            "TEXT(num, \"#,##0.0\")",
            "TEXT(frac, \"0%\")",
            "TEXT(frac, \"0.0%\")",
            "TEXT(neg, \"0\")",
            "TEXT(num, \"General\")",
            "LEFT(num, 3)",
            "IF(num > 1000, \"big\", \"small\")",
            "IF(word = \"MONTE\", 1, 0)",
            "IF(word <> \"monte\", 1, 0)",
            "IFERROR(MID(word, 0, 1), \"none\")",
            "CHOOSE(2, \"a\", \"b\", \"c\")",
            "LEN(TEXT(num, \"0.000\"))",
            "UPPER(LEFT(word, 1)) & LOWER(MID(word, 2, 10))",
        ],
    },
}

XLFN = ("MINIFS", "MAXIFS", "IFNA", "DAYS")


def group_sheet(ws, group):
    """Write a group's inputs; return name -> absolute address and the first free column."""
    import re

    addr, col = {}, 1
    for name, v in group["inputs"].items():
        rows = [[v]] if not isinstance(v, list) else [r if isinstance(r, list) else [r] for r in v]
        for r, row in enumerate(rows):
            for c, x in enumerate(row):
                if x is not None:
                    ws.cell(row=r + 1, column=col + c, value=x)
        last = f"${get_column_letter(col + len(rows[0]) - 1)}${len(rows)}"
        first = f"${get_column_letter(col)}$1"
        addr[name] = first if not isinstance(v, list) else f"{first}:{last}"
        col += len(rows[0]) + 1

    def excel(expr):
        out, parts = [], re.split(r'("[^"]*")', expr)
        for p in parts:
            if not p.startswith('"'):
                p = re.sub(r"[A-Za-z_][A-Za-z0-9_.]*", lambda m: addr.get(m.group(0), m.group(0)), p)
                for f in XLFN:
                    p = re.sub(rf"\b{f}\(", f"_xlfn.{f}(", p)
            out.append(p)
        return "=" + "".join(out)

    return excel, col


def eightball_inputs(group):
    """The group's inputs as an 8ball model's `inputs` and `formulas`."""
    inputs, formulas = {}, {}
    for name, v in group["inputs"].items():
        if isinstance(v, list) and any(x is None for x in v):
            inputs[name] = [["missing" if x is None else x] for x in v]
            formulas["missing"] = "NA()"
        else:
            inputs[name] = v
    return inputs, formulas


def libreoffice_groups():
    """Recalculate every group in LibreOffice; return the fixture's groups, or None without soffice."""
    if not Path(SOFFICE).exists():
        print("soffice not found: e28 formula groups not written")
        return None
    wb = openpyxl.Workbook()
    wb.remove(wb.active)
    where = {}
    for gname, group in GROUPS.items():
        ws = wb.create_sheet(gname)
        excel, col = group_sheet(ws, group)
        for i, case in enumerate(group["cases"]):
            expr = case if isinstance(case, str) else case[0]
            ws.cell(row=i + 1, column=col + 1, value=excel(expr))
            ws.cell(row=i + 1, column=col + 2, value=excel(expr)[1:])
        where[gname] = col + 1
    with tempfile.TemporaryDirectory() as d:
        src, out = Path(d) / "groups.xlsx", Path(d) / "out"
        wb.save(src)
        subprocess.run([SOFFICE, "--headless", "--calc", "--convert-to", "xlsx", "--outdir",
                        str(out), str(src)], check=True, capture_output=True)
        got = openpyxl.load_workbook(out / "groups.xlsx", data_only=True)
    groups = {}
    for gname, group in GROUPS.items():
        ws = got[gname]
        inputs, formulas = eightball_inputs(group)
        cases = []
        for i, case in enumerate(group["cases"]):
            v = ws.cell(row=i + 1, column=where[gname]).value
            if hasattr(v, "toordinal"):  # a date-formatted serial
                v = (v - datetime.datetime(1899, 12, 30)).days
            lo_value = v if isinstance(v, (int, float)) and not isinstance(v, bool) else None
            if isinstance(v, str) and not v.startswith(("#", "Err:")):
                lo_value = v  # a text result (an error reads as "#VALUE!" or "Err:502")
            if isinstance(case, str):
                cases.append({"expr": case, "expected": lo_value, "source": "libreoffice"})
            else:
                expr, excel_value, why = case
                cases.append({"expr": expr, "expected": excel_value, "source": "excel",
                              "libreoffice": lo_value, "why": why})
        groups[gname] = {"inputs": inputs, "formulas": formulas, "cases": cases}
    return groups


def libreoffice_check():
    """Recalculate every lookup case in LibreOffice; return its version or None if absent."""
    if not Path(SOFFICE).exists():
        print("soffice not found: lookup fixtures not cross-checked")
        return None
    wb = openpyxl.Workbook()
    ws = wb.active
    origin = {}
    col = 1
    for name, rows in TABLES.items():
        origin[name] = col
        for r, row in enumerate(rows):
            for c, v in enumerate(row):
                ws.cell(row=r + 1, column=col + c, value=v)
        col += len(rows[0]) + 1
    for i, (f, t, key, index, approx, _) in enumerate(CASES):
        rows, c0 = TABLES[t], origin[t]
        rng_ref = (f"${get_column_letter(c0)}$1:"
                   f"${get_column_letter(c0 + len(rows[0]) - 1)}${len(rows)}")
        extra = "" if approx is None else (", TRUE" if approx else ", FALSE")
        ws.cell(row=20 + i, column=1, value=f"={f}({key!r}, {rng_ref}, {index!r}{extra})")
    with tempfile.TemporaryDirectory() as d:
        src, out = Path(d) / "lookups.xlsx", Path(d) / "out"
        wb.save(src)
        subprocess.run([SOFFICE, "--headless", "--calc", "--convert-to", "xlsx", "--outdir",
                        str(out), str(src)], check=True, capture_output=True)
        got = openpyxl.load_workbook(out / "lookups.xlsx", data_only=True).active
        bad = []
        for i, case in enumerate(CASES):
            v = got.cell(row=20 + i, column=1).value
            v = v if isinstance(v, (int, float)) and not isinstance(v, bool) else None
            if v != case[-1]:
                bad.append((case, v))
        if bad:
            raise SystemExit(f"LibreOffice disagrees: {bad}")
    version = subprocess.run([SOFFICE, "--version"], check=False, capture_output=True,
                             text=True).stdout
    return version.split()[1] if version else "unknown"


lo = libreoffice_check()
groups = libreoffice_groups()
OUT.write_text(json.dumps({
    "generator": f"oracles/gen_excel_functions.py (scipy {scipy.__version__}, numpy {np.__version__})",
    "libreoffice_checked": lo,
    "normal": normal,
    "stdev": stdev,
    "tables": TABLES,
    "lookups": [
        {"function": f, "table": t, "key": k, "index": i, "approximate": a, "expected": e}
        for f, t, k, i, a, e in CASES
    ],
    "groups": groups,
}, indent=1) + "\n")
print(f"wrote {OUT} ({len(normal)} normal, {len(stdev)} stdev, {len(CASES)} lookup cases; "
      f"LibreOffice {lo or 'not checked'})")
