# /// script
# requires-python = ">=3.11"
# dependencies = ["scipy>=1.15", "numpy>=2.2", "openpyxl>=3.1"]
# ///
"""Oracle fixtures for the Excel functions of e15s04 (NORMSDIST, NORM.S.DIST, STDEV, VLOOKUP, HLOOKUP).

- NORMSDIST / NORM.S.DIST: scipy.stats.norm.cdf and .pdf.
- STDEV / STDEV.S / STDEV.P: numpy std with ddof=1 / ddof=0.
- VLOOKUP / HLOOKUP: expected results written by hand from Excel's documented semantics on
  numeric keys (approximate match = last key <= lookup value on a sorted key column, so a tie
  resolves to the last equal key; exact match = first equal key; not found → #N/A; index
  truncated, outside the table → #REF!; errors are `null`). The script cross-checks every case
  by building an xlsx with openpyxl, recalculating it with LibreOffice
  (`soffice --headless --calc --convert-to xlsx`) and reading the cached values back; it stops
  on any disagreement. Without soffice it says so and writes the fixture unchecked.

Run:  uv run --with scipy --with numpy --with openpyxl python oracles/gen_excel_functions.py
      → oracles/fixtures/excel_functions.json
"""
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
    version = subprocess.run([SOFFICE, "--version"], capture_output=True, text=True).stdout
    return version.split()[1] if version else "unknown"


lo = libreoffice_check()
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
}, indent=1) + "\n")
print(f"wrote {OUT} ({len(normal)} normal, {len(stdev)} stdev, {len(CASES)} lookup cases; "
      f"LibreOffice {lo or 'not checked'})")
