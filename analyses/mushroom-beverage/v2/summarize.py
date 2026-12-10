"""Print mean / P10 / P50 / P90 (and certainty) for every output of an `8ball run --json` file."""
import json, sys

def pct(o, p):
    return next(v for q, v in o["percentiles"] if abs(q - p) < 1e-9)

def table(path):
    d = json.load(open(path))
    rows = {}
    for o in d["outputs"]:
        s = o["summary"]
        rows[o["name"]] = dict(mean=s["mean"], p10=pct(o, 0.1), p50=pct(o, 0.5), p90=pct(o, 0.9),
                               cert=o["certainty"]["certainty"] if o["certainty"] else None)
    return rows

if __name__ == "__main__":
    for name, r in table(sys.argv[1]).items():
        c = "" if r["cert"] is None else f"  P(cert)={r['cert']:.4f}"
        print(f"{name:36s} mean={r['mean']:12.4f} p10={r['p10']:12.4f} p50={r['p50']:12.4f} p90={r['p90']:12.4f}{c}")
