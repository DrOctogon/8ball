#!/usr/bin/env python3
"""PERFECT SCENARIO: the operating model (operating.8ball.yaml) with every owner-controlled lever executed well
and every uncertain input narrowed to the favorable end of its researched range. Facts stay facts (stock on hand
at $1.91, $1,500/mo overhead, batch-3 balance). Searches the decisions, writes perfect.8ball.yaml + perfect.json.
Run: python3 perfect.py"""
import itertools, json
from concurrent.futures import ThreadPoolExecutor
from plan import HERE, WORK, model, run, success

EDITS = [
    # Terms: best cell of v2/scenarios/terms (retailer 30%, distributor 20%, trade 10%), route cost at its low end.
    ("  retailer_margin: 0.35", "  retailer_margin: 0.30"),
    ("  distributor_margin: 0.25", "  distributor_margin: 0.20"),
    ("  trade_spend: 0.15", "  trade_spend: 0.10"),
    ("  self_dist_cost_planned: 0.30", "  self_dist_cost_planned: 0.15"),
    # Uncertain inputs: favorable end of each researched range (still uncertain, never beyond the range).
    ("dist: { type: triangular, min: -2.6, mode: -1.5, max: -0.8 }", "dist: { type: triangular, min: -1.5, mode: -1.0, max: -0.8 }"),
    ("dist: { type: triangular, min: 0.5, mode: 1.75, max: 4.0 }", "dist: { type: triangular, min: 2.0, mode: 3.0, max: 4.0 }"),  # Odyssey 3-5
    ("dist: { type: triangular, min: 30, mode: 45, max: 60 }", "dist: { type: triangular, min: 45, mode: 55, max: 60 }"),
    ("dist: { type: triangular, min: 300, mode: 500, max: 800 }", "dist: { type: triangular, min: 600, mode: 700, max: 800 }"),
    ("dist: { type: triangular, min: 0.15, mode: 0.30, max: 0.50 }", "dist: { type: triangular, min: 0.15, mode: 0.18, max: 0.25 }"),
    ("dist: { type: triangular, min: 50, mode: 150, max: 500 }", "dist: { type: triangular, min: 300, mode: 400, max: 500 }"),
]
COGS = 0.90  # research: ~$0.90 all-in is the scale target (50k+ cans); the best the cost path could reach

path = model("perfect", EDITS)
GRID = {"retail_srp": [3.49, 3.79, 3.99], "new_run_cogs": [COGS], "dsd_doors_m12": [100, 200],
        "distributor_start_month": [7, 13, 19], "amazon_price_per_can": [3.5, 4.0, 4.5, 5.0]}
with ThreadPoolExecutor(10) as ex:
    rows = list(ex.map(lambda d: run(path, d), [dict(zip(GRID, c)) for c in itertools.product(*GRID.values())]))
for r in rows:
    r["success"] = success(r)
    r["meets_original"] = r["success"] and r["p_profit"] >= 0.70  # owner's original accounting test too
ok = [r for r in rows if r["meets_original"]] or [r for r in rows if r["success"]]
best = max(ok, key=lambda r: r["cans_mean"])
D = {k: best[k] for k in GRID}

# Same decisions in today's world (owner terms, research inputs, $1.30 target) for the gap table.
today = run(model("perfect_vs_today", [("  trade_spend: 0.15", "  trade_spend: 0.10")]), {**D, "new_run_cogs": 1.30})
# One-at-a-time: revert each perfect assumption to today's value to see what matters most.
drops = {}
for i, (old, new) in enumerate(EDITS):
    p = model(f"perfect_minus_{i}", [e for j, e in enumerate(EDITS) if j != i])
    drops[old.strip()[:60]] = run(p, D)
drops["new_run_cogs 0.90 -> 1.30"] = run(path, {**D, "new_run_cogs": 1.30})

s = path.read_text()
for k, v in D.items():
    s = __import__("re").sub(rf"(  {k}: \{{[^}}]*initial: )[0-9.]+", rf"\g<1>{v}", s)
(HERE / "perfect.8ball.yaml").write_text("# PERFECT SCENARIO (perfect.py): favorable end of every researched range, best terms, $0.90 landed COGS.\n" + s)
assert run(HERE / "perfect.8ball.yaml", D) == {k: v for k, v in best.items() if k not in ("success", "meets_original")}
(HERE / "perfect.json").write_text(json.dumps({"decisions": D, "best": best, "today_same_decisions": today, "drops": drops, "grid": rows}, indent=1))

f = lambda r: (f"P(cash) {r['p_cash']:.3f} P(profit) {r['p_profit']:.3f} P(vel) {r['p_velocity']:.3f} cans {r['cans_mean']:>8,.0f} p50 {r['cans_p50']:>8,.0f}"
               f" cash p10/50 {r['cash_p10']:>8,.0f}/{r['cash_p50']:>8,.0f} profit p50 {r['profit_p50']:>8,.0f} mean {r['profit_mean']:>8,.0f}"
               f" peak p50/p90 {r['peak_cash_p50']:>6,.0f}/{r['peak_cash_p90']:>6,.0f} runs {r['runs_p50']:.0f} doors {r['doors_p50']:.0f}"
               f" c/can self {r['self_new']:.2f} dist {r['dist_new']:.2f} amz {r['amz_new']:.2f}")
print("decisions", D, "| meets original test:", best["meets_original"])
print("PERFECT ", f(best))
print("TODAY   ", f(today))
for k, r in drops.items():
    print(f"  minus {k:62} {f(r)}")
