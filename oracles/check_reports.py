"""Check `8ball report --pdf/--xlsx` with independent readers: pypdf extracts the PDF's text and
openpyxl reads the workbook; every output statistic of `8ball run --json` (same model, seed and
trials) must be in both. The scenario report (`8ball scenarios --pdf/--xlsx`) must hold every
run's statistics as separate `8ball run --scenario` runs give them.

    cargo build -p eightball-cli
    uv run --with pypdf --with openpyxl python oracles/check_reports.py target/debug/8ball

Exits non-zero on the first mismatch.
"""

import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import openpyxl
import pypdf

ROOT = Path(__file__).resolve().parent.parent
BIN = sys.argv[1] if len(sys.argv) > 1 else "8ball"
TEMPLATES = ["futura-apartments", "beauty-product-launch", "inventory-order"]
ARGS = ["--seed", "3", "--trials", "3000"]
# Statistics table rows of the PDF report → how to read the value from `run --json`.
PDF_ROWS = {
    "Mean": lambda o: o["summary"]["mean"],
    "Median": lambda o: o["summary"]["median"],
    "Standard deviation": lambda o: o["summary"]["std"],
    "5th percentile": lambda o: pct(o, 0.05),
    "95th percentile": lambda o: pct(o, 0.95),
    "Minimum": lambda o: o["summary"]["min"],
    "Maximum": lambda o: o["summary"]["max"],
}
NUMBER = r"([−-]?\$?[\d,]*\.?\d+(?:e[+-]?\d+)?%?)"


def pct(o, p):
    return next(v for q, v in o["percentiles"] if abs(q - p) < 1e-9)


def parse(shown):
    """A number as the report prints it, and half its last displayed digit (the rounding)."""
    s = shown.replace("−", "-").replace("$", "").replace(",", "")
    scale = 1.0
    if s.endswith("%"):
        s, scale = s[:-1], 0.01
    if "e" in s:
        mantissa = s.split("e")[0]
        decimals = len(mantissa.split(".")[1]) if "." in mantissa else 0
        v = float(s)
        return v * scale, abs(v) * 0.51 * 10 ** -decimals * scale
    decimals = len(s.split(".")[1]) if "." in s else 0
    return float(s) * scale, 0.51 * 10 ** -decimals * scale


def check(name, shown, expected):
    value, tol = parse(shown)
    if abs(value - expected) > tol + 1e-12:
        sys.exit(f"FAIL {name}: report shows {shown}, run --json has {expected}")


def check_pdf(path, outputs):
    text = "\n".join(page.extract_text() for page in pypdf.PdfReader(path).pages)
    checked = 0
    for label, get in PDF_ROWS.items():
        shown = re.findall(rf"(?m)^{label} {NUMBER}$", text)
        assert len(shown) == len(outputs), f"{path}: {len(shown)} '{label}' rows for {len(outputs)} outputs"
        for o, s in zip(outputs, shown):
            check(f"{path} {o['name']} {label}", s, get(o))
            checked += 1
    certain = [o for o in outputs if o.get("certainty")]
    shown = re.findall(rf"(?m)^Certainty {NUMBER}$", text)
    assert len(shown) == len(certain), f"{path}: certainty rows"
    for o, s in zip(certain, shown):
        check(f"{path} {o['name']} certainty", s, o["certainty"]["certainty"])
        checked += 1
    for o in outputs:
        assert (o["label"] or o["name"]) in text, f"{path}: heading of {o['name']}"
    return checked


def check_xlsx(path, outputs):
    wb = openpyxl.load_workbook(path)
    assert wb.sheetnames[:5] == ["Inputs", "Assumptions", "Outputs", "Sensitivity", "Charts"], wb.sheetnames
    ws = wb["Outputs"]
    rows = list(ws.iter_rows(values_only=True))
    header = rows[0]
    by_label = {r[0]: r for r in rows[1:] if r and r[0]}
    checked = 0
    for o in outputs:
        col = header.index(o["name"])
        expected = {
            "Mean": o["summary"]["mean"],
            "Median": o["summary"]["median"],
            "Standard deviation": o["summary"]["std"],
            "Variance": o["summary"]["variance"],
            "Skewness": o["summary"]["skewness"],
            "Kurtosis": o["summary"]["kurtosis"],
            "Minimum": o["summary"]["min"],
            "Maximum": o["summary"]["max"],
            "Mean standard error": o["summary"]["mean_std_error"],
            "Trials": o["summary"]["count"],
        }
        if o.get("certainty"):
            expected["Certainty"] = o["certainty"]["certainty"]
        for q, v in o["percentiles"]:
            if 0 < q < 1 and abs(q * 100 - round(q * 100)) < 1e-9:
                expected[f"P{round(q * 100)}"] = v
        for label, v in expected.items():
            got = by_label[label][col]
            if not (abs(got - v) <= 1e-9 * max(1.0, abs(v))):
                sys.exit(f"FAIL {path} {o['name']} {label}: workbook {got}, run --json {v}")
            checked += 1
        for p in range(1, 100):
            assert isinstance(by_label[f"P{p}"][col], (int, float)), f"P{p}"
    return checked


def check_scenarios(out):
    model = ROOT / "templates" / "saas-dcf-scenarios.8ball.yaml"
    pdf, xlsx = out / "scenarios.pdf", out / "scenarios.xlsx"
    sc = json.loads(subprocess.run([BIN, "--json", "scenarios", model, *ARGS, "--pdf", pdf, "--xlsx", xlsx],
                                   check=True, capture_output=True).stdout)
    names = [r["name"] for r in sc["scenarios"]]
    runs = {}
    for name in names:
        extra = [] if name == "base" else ["--scenario", name]
        runs[name] = json.loads(subprocess.run([BIN, "--json", "run", model, *ARGS, *extra],
                                               check=True, capture_output=True).stdout)
    # The PDF repeats each run's output sections in run order.
    n = check_pdf(pdf, [o for name in names for o in runs[name]["outputs"] if o["summary"]])
    ws = openpyxl.load_workbook(xlsx)["Comparison"]
    stats = {"Mean": lambda o: o["summary"]["mean"], "Median": lambda o: o["summary"]["median"],
             "Std. deviation": lambda o: o["summary"]["std"], "P5": lambda o: pct(o, 0.05),
             "P95": lambda o: pct(o, 0.95), "Certainty": lambda o: o["certainty"]["certainty"]}
    m = 0
    for output, stat, run, value, delta, _, _ in list(ws.iter_rows(values_only=True))[1:]:
        o = next(x for x in runs[run]["outputs"] if x["name"] == output)
        base = next(x for x in runs["base"]["outputs"] if x["name"] == output)
        if value != stats[stat](o) or (run != "base" and abs(delta - (stats[stat](o) - stats[stat](base))) > 1e-12):
            sys.exit(f"FAIL {xlsx} {output} {stat} {run}: {value} ({delta}), separate run {stats[stat](o)}")
        m += 1
    print(f"ok scenarios: {len(names)} runs, {n} PDF statistics (pypdf), {m} comparison cells (openpyxl)")


def main():
    out = Path(tempfile.mkdtemp(prefix="8ball-reports-"))
    for t in TEMPLATES:
        model = ROOT / "templates" / f"{t}.8ball.yaml"
        run = json.loads(subprocess.run([BIN, "--json", "run", model, *ARGS], check=True, capture_output=True).stdout)
        outputs = [o for o in run["outputs"] if o["summary"]]
        pdf, xlsx = out / f"{t}.pdf", out / f"{t}.xlsx"
        subprocess.run([BIN, "report", model, *ARGS, "--pdf", pdf, "--xlsx", xlsx], check=True, capture_output=True)
        n = check_pdf(pdf, outputs)
        m = check_xlsx(xlsx, outputs)
        print(f"ok {t}: {len(outputs)} outputs, {n} PDF statistics (pypdf), {m} workbook cells (openpyxl)")
    check_scenarios(out)


if __name__ == "__main__":
    main()
