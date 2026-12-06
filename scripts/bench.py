#!/usr/bin/env python3
"""Reproducible performance pass for the targets in specs/product/SCOPE_v1.md and the v2 exit
criterion. Generates synthetic workloads, times the release CLI, and records peak memory.

    cargo build --release -p eightball-cli
    python3 scripts/bench.py [--quick] [--bin target/release/8ball] [--out bench.json]

Only the standard library is used. Peak RSS comes from `/usr/bin/time -l` (macOS) or `-v` (Linux).
"""
import argparse
import json
import math
import os
import platform
import random
import re
import subprocess
import sys
import tempfile
import time


def model_100_500() -> str:
    lines = ["schema: 8ball/v0", "name: bench 100 assumptions 500 formulas", "assumptions:"]
    lines += [f"  a_{i}: {{ dist: {{ type: normal, mean: {10 + i % 7}, sd: {1 + i % 3} }} }}" for i in range(100)]
    lines.append("formulas:")
    for i in range(500):
        prev = f"f_{i - 1}" if i else "0"
        lines.append(f"  f_{i}: {prev} * 0.5 + a_{i % 100} * {1 + (i % 5) / 10} - a_{(i * 7) % 100} / 3")
    lines += ["outputs:", "  f_499: {}", "  f_250: {}"]
    return "\n".join(lines) + "\n"


def panel(series: int, months: int, seed: int = 1):
    rng = random.Random(seed)
    rows, edges = ["id,month,value"], []
    for s in range(series):
        level, trend, amp = rng.uniform(50, 500), rng.uniform(-0.5, 2), rng.uniform(0.05, 0.3)
        for t in range(months):
            v = (level + trend * t) * (1 + amp * math.sin(2 * math.pi * t / 12)) * (1 + rng.gauss(0, 0.05))
            rows.append(f"s{s},{2020 + t // 12}-{t % 12 + 1:02d},{max(v, 0):.2f}")
        region = f"r{s % 20}"
        edges.append({"parent": region, "child": f"s{s}"})
    edges += [{"parent": "total", "child": f"r{r}"} for r in range(20)]
    return "\n".join(rows) + "\n", edges


def timed(cmd, allow_partial=False):
    flag = "-l" if platform.system() == "Darwin" else "-v"
    start = time.perf_counter()
    p = subprocess.run(["/usr/bin/time", flag, *cmd], capture_output=True, text=True)
    secs = time.perf_counter() - start
    if p.returncode != 0 and not (allow_partial and p.returncode == 1):  # panels exit 1 if a series failed
        sys.exit(f"failed: {' '.join(cmd)}\n{p.stderr[-2000:]}")
    m = re.search(r"(\d+)\s+maximum resident set size", p.stderr) or re.search(r"Maximum resident set size \(kbytes\): (\d+)", p.stderr)
    rss = int(m.group(1)) if m else 0
    rss_mb = rss / 1e6 if platform.system() == "Darwin" else rss / 1e3
    return {"seconds": round(secs, 2), "peak_rss_mb": round(rss_mb, 1)}, p.stdout


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", default="target/release/8ball")
    ap.add_argument("--quick", action="store_true", help="smaller panel (200 series)")
    ap.add_argument("--out")
    a = ap.parse_args()
    bin_ = os.path.abspath(a.bin)
    work = tempfile.mkdtemp(prefix="8ball-bench-")
    results = {"machine": {"system": platform.system(), "machine": platform.machine(), "cpus": os.cpu_count()}}

    model = os.path.join(work, "m.8ball.yaml")
    open(model, "w").write(model_100_500())
    for trials in (100_000, 1_000_000):
        r, _ = timed([bin_, "run", model, "--trials", str(trials), "--sampling", "lhs", "--seed", "1"])
        results[f"sim_100a_500f_{trials}_lhs"] = r

    n = 200 if a.quick else 1000
    data, edges = panel(n, 120)
    path = os.path.join(work, "panel120.csv")
    open(path, "w").write(data)
    r, _ = timed([bin_, "forecast", path, "--id", "id", "--horizon", "12"], allow_partial=True)
    results[f"panel_{n}x120_in_sample_all_methods"] = r
    r, stdout = timed([bin_, "forecast", path, "--id", "id", "--horizon", "12", "--arima-search", "fast"], allow_partial=True)
    m = re.search(r"fast ARIMA search: (\d+) of (\d+) sampled", stdout)
    r["arima_orders_differing_from_exact"] = f"{m.group(1)} of {m.group(2)} sampled" if m else None
    results[f"panel_{n}x120_in_sample_all_methods_fast_arima"] = r

    data, edges = panel(n, 60)
    path = os.path.join(work, "panel60.csv")
    open(path, "w").write(data)
    out = os.path.join(work, "fc.json")
    r, stdout = timed([bin_, "--json", "forecast", path, "--id", "id", "--horizon", "12", "--backtest-length", "12", "--stride", "3", "--measure", "wape"], allow_partial=True)
    results[f"panel_{n}x60_backtest12_stride3"] = r
    fc = json.loads(stdout)
    leaves = [{"id": s["id"], "labels": s["labels"], "forecast": s["forecast"]["forecast"]} for s in fc["series"] if s.get("forecast")]
    req = os.path.join(work, "rec.json")
    json.dump({"hierarchy": edges, "series": leaves}, open(req, "w"))
    r2, _ = timed([bin_, "--json", "reconcile", req])
    results[f"reconcile_{n}_leaves_bottom_up"] = r2
    results[f"panel_{n}x60_backtest_and_reconcile_total_seconds"] = round(r["seconds"] + r2["seconds"], 2)
    results["failed_series"] = fc["summary"]["failed"]

    text = json.dumps(results, indent=2)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")


if __name__ == "__main__":
    main()
