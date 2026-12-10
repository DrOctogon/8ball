#!/usr/bin/env python3
"""Run ideal.8ball.yaml at fixed decisions/inputs and print key stats (seed 1, 5,000 trials).

usage: probe.py [--model FILE] name=value ...   (names: inputs or decisions; run size via production_run_size)
Variants are written to work/ so every number traces to an 8ball run of a file on disk.
"""
import json, re, subprocess, sys, os

B = "/Users/tylerkrebs/workspace/8ball/target/release/8ball"
HERE = os.path.dirname(os.path.abspath(__file__))
STATS = ["total_units", "cumulative_profit_m18", "retail_velocity", "peak_cash_need", "breakeven_month",
         "inventory_writeoff", "blended_cogs", "retail_units_total", "dtc_units_total", "amazon_units_total",
         "ending_inventory", "production_runs", "final_doors", "self_dist_contribution",
         "distributor_contribution", "dtc_contribution", "amazon_contribution"]


def variant(src, sets):
    s = open(src).read()
    for k, v in sets.items():
        if k == "production_run_size":
            vals = [25000, 50000, 100000, 250000]
            vals.remove(int(float(v)))
            s, n = re.subn(r"(production_run_size: \{ type: discrete, values: )\[[^\]]*\]",
                           lambda m: m.group(1) + str([int(float(v))] + vals), s)
        else:
            # decision initial, or input value
            s, n = re.subn(rf"(^  {k}: \{{[^\n]*initial: )[-0-9.]+", rf"\g<1>{v}", s, flags=re.M)
            if n == 0:
                s, n = re.subn(rf"^(  {k}: )[-0-9.]+", rf"\g<1>{v}", s, flags=re.M)
        assert n == 1, f"could not set {k}"
    return s


def run(src, sets, tag):
    os.makedirs(os.path.join(HERE, "work"), exist_ok=True)
    path = os.path.join(HERE, "work", tag + ".8ball.yaml")
    text = variant(src, sets)
    open(path, "w").write(text)
    out = subprocess.run([B, "run", path, "--seed", "1", "--json"], capture_output=True, text=True, check=True)
    d = json.loads(out.stdout)
    res = {}
    for o in d["outputs"]:
        p = dict((round(a, 2), b) for a, b in o["percentiles"])
        res[o["name"]] = dict(mean=o["summary"]["mean"], p10=p[0.1], p50=p[0.5], p90=p[0.9],
                              cert=(o["certainty"] or {}).get("certainty"))
    return path, res


if __name__ == "__main__":
    args = sys.argv[1:]
    src = os.path.join(HERE, "ideal.8ball.yaml")
    if args and args[0] == "--model":
        src = args[1]; args = args[2:]
    sets = dict(a.split("=", 1) for a in args)
    tag = "probe_" + "_".join(f"{k}-{v}" for k, v in sets.items()) if sets else "probe_default"
    path, res = run(src, sets, tag)
    print(path)
    for k in STATS:
        r = res[k]
        print(f"{k:26s} mean {r['mean']:>14,.2f}  P10 {r['p10']:>13,.2f}  P50 {r['p50']:>13,.2f}  P90 {r['p90']:>13,.2f}  cert {r['cert']}")
