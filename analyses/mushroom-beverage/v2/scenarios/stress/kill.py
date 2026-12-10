"""Kill-criteria thresholds: P(profit at m18 > 0) above/below each leading-indicator threshold, from the
CLI trials of `8ball run work/plan-indicators.8ball.yaml --seed 1 --out out/indicators` (written by stress.py).
Usage: python3 kill.py"""
import csv

rows = list(csv.DictReader(open("out/indicators/trials.csv")))
profit = [float(x["cumulative_profit_m18"]) for x in rows]
n = len(rows)


def cond(key, thresholds):
    vals = [float(x[key]) for x in rows]
    for t in thresholds:
        hi = [p for p, v in zip(profit, vals) if v >= t]
        lo = [p for p, v in zip(profit, vals) if v < t]
        print(f"{key} >= {t}: {len(hi) / n:.0%} of trials, P(BE) {sum(p > 0 for p in hi) / len(hi):.0%} | "
              f"below: {len(lo) / n:.0%} of trials, P(BE) {sum(p > 0 for p in lo) / len(lo):.0%}")


cond("retail_velocity", [1.5, 2.0, 2.5, 3.0, 3.26])
cond("amazon_packs_per_month", [40, 50, 60, 62, 70, 80])
cond("cans_m3", [2500, 3000, 3400, 4000])
cond("cans_m6", [5000, 6000, 6800, 8000])
