#!/usr/bin/env python3
"""8ball run (seed 1) at fixed prices; print mean cans, P(break-even), P(velocity>=1.5) and profit P10/P50/P90.
usage: runstats.py MODEL RETAIL DTC AMAZON"""
import json, subprocess, sys

B = "/Users/tylerkrebs/workspace/8ball/target/release/8ball"
model, retail, dtc, amazon = sys.argv[1:5]
out = subprocess.run([B, "run", model, "--seed", "1", "--json", "--decision", f"retail_srp={retail}",
                      "--decision", f"dtc_price_per_can={dtc}", "--decision", f"amazon_price_per_can={amazon}"],
                     check=True, capture_output=True, text=True).stdout
o = {x["name"]: x for x in json.loads(out)["outputs"]}
pct = dict((round(p, 2), v) for p, v in o["cumulative_profit_m18"]["percentiles"])
# P(velocity >= 1.5) depends only on retail SRP (not terms); it comes from the decision-table run.
print(f"{model} retail={retail} dtc={dtc} amazon={amazon}")
print(f"  cans mean {o['total_units']['summary']['mean']:,.0f}")
print(f"  P(break-even) {o['cumulative_profit_m18']['certainty']['certainty']:.4f}")
print(f"  profit P10 {pct[0.1]:,.0f}  P50 {pct[0.5]:,.0f}  P90 {pct[0.9]:,.0f}  width {pct[0.9] - pct[0.1]:,.0f}")
print(f"  retail contribution {o['retail_contribution']['summary']['mean']:.4f}")
