"""Print key stats from an `8ball run --json` file: python3 summ.py out/run-x.json [output ...]"""
import json
import sys

DEFAULT = ["total_units", "cumulative_profit_m18", "retail_velocity", "peak_cash_need",
           "first_run_sellout_month", "breakeven_month", "contribution_m18", "costs_m18"]


def pct(o, p):
    return next(v for q, v in o["percentiles"] if abs(q - p) < 1e-9)


def stats(path):
    d = json.load(open(path))
    return {o["name"]: o for o in d["outputs"]}


if __name__ == "__main__":
    outs = stats(sys.argv[1])
    for name in sys.argv[2:] or DEFAULT:
        o = outs[name]
        c = o.get("certainty")
        cert = f"  P={c['certainty'] * 100:.1f}%" if c else ""
        print(f"{name:28s} mean {o['summary']['mean']:12.4f}  P10 {pct(o, .1):12.2f}  P50 {pct(o, .5):12.2f}  P90 {pct(o, .9):12.2f}{cert}")
