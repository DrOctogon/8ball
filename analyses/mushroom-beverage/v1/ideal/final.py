#!/usr/bin/env python3
"""Re-run every reported point with `8ball run --seed 1` (5,000 trials) and write scenario.json.

Inputs: work/bp_results.json (from bp.py) for the break-point points; A's closest point is found
here with the same max-mean-profit search bp.py uses. Prints P10/P50/P90 per row for SUMMARY.md.
"""
import json, os
from opt import make, optimize
from probe import run, HERE

A = os.path.join(HERE, "ideal.8ball.yaml")
BM = os.path.join(HERE, "ideal-phased.8ball.yaml")
bp = json.load(open(os.path.join(HERE, "work", "bp_results.json")))
VOL = "    - maximize: { output: total_units, stat: mean }"
PROFIT_REQ = "    - { output: cumulative_profit_m18, stat: prob_above, threshold: 0, op: ge, value: 0.70 }\n"
MAXPROFIT = [f"sub:{VOL}=>    - maximize: {{ output: cumulative_profit_m18, stat: mean }}", f"sub:{PROFIT_REQ}=>"]
TIER = {25000: 1.20, 50000: 1.05, 100000: 0.92, 250000: 0.75}


def sets_of(dec):
    return {k: (int(v) if k == "production_run_size" else f"{v:.2f}") for k, v in dec.items()}


def point(model, tag, dec, edits=()):
    path = make(model, tag, list(edits))
    return run(path, sets_of(dec), tag)


# A: closest point = max mean profit under floors + velocity (profit requirement dropped).
pathA = make(A, "A_maxprofit", MAXPROFIT)
_, _, dA = optimize(pathA)
feasA = [c for c in dA["candidates"] if c["feasible"]]
decA = max(feasA, key=lambda c: (c["trials"], c["objectives"][0]))["decisions"]
decB = bp["plan"]["info"]["decisions"]
last_ok = lambda k: [e for e in bp[k][1] if e["feasible"]][-1]
dtc_pt, vel_pt = last_ok("unpaid_dtc"), last_ok("velocity")
cogs_pt = bp["cogs"][1][-1]  # 0.2x tiers, still infeasible

rows = [
    # scenario, model, dec, edits, cogs, budget, floor, status
    ("A: as specified (one run size from month 1)", A, decA, [], None, "$50k", "met in all 4 channels", "bad"),
    ("B: pilot phase m1-6, scale runs m7+ (pilot-phase floor exempt), closest point", BM, decB, [], "pilot", "$50k", "exempt m1-6 (pilot); met m7+", "warn"),
    ("B alt: 25k runs from m7, same prices", BM, {**decB, "production_run_size": 25000}, [], "pilot", "$50k", "exempt m1-6; distributor floor FAILS at $1.20 COGS", "bad"),
    ("B alt: 100k runs from m7, same prices", BM, {**decB, "production_run_size": 100000}, [], "pilot", "$50k", "exempt m1-6; met m7+", "bad"),
    ("B alt: 250k runs from m7, same prices", BM, {**decB, "production_run_size": 250000}, [], "pilot", "$50k", "exempt m1-6; met m7+", "bad"),
    (f"Break point: unpaid DTC >= {bp['unpaid_dtc'][0]:.0f} orders/month (12-packs at $3.00)", BM,
     dtc_pt["info"]["decisions"], [f"unpaid_dtc_orders={dtc_pt['x']:.2f}"], "pilot", "$50k", "exempt m1-6; met m7+", "warn"),
    (f"Break point: base velocity mode >= {1.75*bp['velocity'][0]:.2f} u/s/w (triangular x{bp['velocity'][0]:.3f})", BM,
     vel_pt["info"]["decisions"],
     [f"sub:dist: {{ type: triangular, min: 0.5, mode: 1.75, max: 4.0 }}=>dist: {{ type: triangular, min: {0.5*vel_pt['x']:.4f}, mode: {1.75*vel_pt['x']:.4f}, max: {4.0*vel_pt['x']:.4f} }}"],
     "pilot", "$50k", "exempt m1-6; met m7+", "warn"),
    ("Break point: scale COGS - none (tiers x0.2 = $0.15-0.24 still fails)", BM, cogs_pt["info"]["decisions"],
     ["sub:IF(production_run_size >= 250000, 0.75, IF(production_run_size >= 100000, 0.92, IF(production_run_size >= 50000, 1.05, 1.20)))=>IF(production_run_size >= 250000, 0.15, IF(production_run_size >= 100000, 0.184, IF(production_run_size >= 50000, 0.21, 0.24)))"],
     "x0.2", "$50k", "exempt m1-6; met m7+", "bad"),
    ("Break point: sellable window 12 months instead of 9 - not enough", BM, bp["sellable12"]["info"]["decisions"], ["sellable_months=12"], "pilot", "$50k", "exempt m1-6; met m7+", "bad"),
    ("Extra: launch budget $0 and overhead $0", BM, bp["budget0_overhead0"]["info"]["decisions"], ["launch_budget=0", "monthly_overhead=0"], "pilot", "$0 (+$0 overhead)", "exempt m1-6; met m7+", "bad"),
]

out, table = [], []
for i, (name, model, dec, edits, cogs, budget, floor, status) in enumerate(rows):
    path, r = point(model, f"row{i}", dec, edits)
    rs = int(dec["production_run_size"])
    if cogs == "pilot":
        cogs_s = f"$1.50 pilot (7.2k runs) m1-6; ${TIER[rs]:.2f} x tri(0.9,1,1.2) at {rs//1000}k runs m7+"
    elif cogs == "x0.2":
        cogs_s = f"$1.50 pilot m1-6; ${TIER[rs]*0.2:.2f} at {rs//1000}k runs m7+ (tiers x0.2)"
    else:
        cogs_s = f"${TIER[rs]:.2f} x tri(0.9,1,1.2) at {rs//1000}k runs from m1"
    prices = (f"retail ${dec['retail_srp']:.2f} / DTC ${dec['dtc_price_per_can']:.2f} / Amazon ${dec['amazon_price_per_can']:.2f}; "
              f"DTC ads ${dec['dtc_acquisition_per_month']:,.0f}/mo")
    pv, pb = r["retail_velocity"]["cert"], r["cumulative_profit_m18"]["cert"]
    out.append(dict(scenario=name, cogs=cogs_s, budget=budget, retail_floor=floor, prices=prices,
                    cans=round(r["total_units"]["mean"]), p_velocity=pv, p_breakeven=pb, status=status))
    table.append((name, path, r))

json.dump(dict(
    title="Mushroom beverage ideal launch plan: one model end to end (supply, phased retail, DTC cohorts, Amazon)",
    headline=("Infeasible as specified and with a pilot phase: best P(profit at m18 > 0) is 0% at the plan's $50k budget. "
              f"It becomes feasible only with ~{bp['unpaid_dtc'][0]:.0f} unpaid DTC orders/month or a base velocity mode of "
              f"~{1.75*bp['velocity'][0]:.1f} u/s/w; no scale COGS or 12-month shelf window is enough."),
    rows=out), open(os.path.join(HERE, "scenario.json"), "w"), indent=1)

K = ["total_units", "cumulative_profit_m18", "peak_cash_need", "breakeven_month", "inventory_writeoff",
     "ending_inventory", "blended_cogs", "retail_units_total", "dtc_units_total", "amazon_units_total",
     "final_doors", "dtc_ltv_to_cac", "self_dist_contribution", "distributor_contribution",
     "dtc_contribution", "amazon_contribution"]
for (name, path, r), row in zip(table, out):
    print(f"\n## {name}\n{os.path.relpath(path, HERE)}\n{row['prices']} | P(vel>=1.5) {row['p_velocity']} | P(profit>0) {row['p_breakeven']}")
    for k in K:
        s = r[k]
        print(f"  {k:26s} mean {s['mean']:>13,.2f}  P10 {s['p10']:>13,.2f}  P50 {s['p50']:>13,.2f}  P90 {s['p90']:>13,.2f}")
