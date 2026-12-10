#!/usr/bin/env python3
"""Break points that make ideal-phased.8ball.yaml feasible (P(profit m18 > 0) >= 0.70 with the floors
and P(velocity >= 1.5) >= 0.70). One lever at a time, everything else at the plan values.

Feasible at a lever value = the volume optimize (the model's own objective) finds a feasible point,
OR a max-mean-profit optimize (profit requirement dropped, floors + velocity kept) lands on a point
whose 5,000-trial P(profit > 0) >= 0.70. Both: CMA-ES, 600 candidates, seed 1.
Bisection between a known-infeasible and a known-feasible value. Results -> work/bp_results.json.
"""
import json, os, sys
from opt import make, optimize

M = os.path.join(os.path.dirname(os.path.abspath(__file__)), "ideal-phased.8ball.yaml")
VOL = "    - maximize: { output: total_units, stat: mean }"
PROFIT_REQ = "    - { output: cumulative_profit_m18, stat: prob_above, threshold: 0, op: ge, value: 0.70 }\n"
VEL_DIST = "dist: { type: triangular, min: 0.5, mode: 1.75, max: 4.0 }"
TIERS = "IF(production_run_size >= 250000, 0.75, IF(production_run_size >= 100000, 0.92, IF(production_run_size >= 50000, 1.05, 1.20)))"


def lever_edits(lever, x):
    if lever == "velocity":  # scale the whole triangular; reported as the mode
        return [f"sub:{VEL_DIST}=>dist: {{ type: triangular, min: {0.5*x:.4f}, mode: {1.75*x:.4f}, max: {4.0*x:.4f} }}"]
    if lever == "unpaid_dtc":
        return [f"unpaid_dtc_orders={x:.0f}"]
    if lever == "cogs":  # scale the tier table; reported per tier
        t = [round(c * x, 4) for c in (0.75, 0.92, 1.05, 1.20)]
        return [f"sub:{TIERS}=>IF(production_run_size >= 250000, {t[0]}, IF(production_run_size >= 100000, {t[1]}, IF(production_run_size >= 50000, {t[2]}, {t[3]})))"]
    return [x] if isinstance(x, str) else list(x)


def check(lever, x, tag):
    edits = lever_edits(lever, x)
    ok, best, _ = optimize(make(M, tag + "_vol", edits))
    if ok:
        return True, "volume-opt", best
    path = make(M, tag + "_prof", edits + [f"sub:{VOL}=>    - maximize: {{ output: cumulative_profit_m18, stat: mean }}", f"sub:{PROFIT_REQ}=>"])
    _, pbest, d = optimize(path)
    feas = [c for c in d["candidates"] if c["feasible"]]
    pb = max(feas, key=lambda c: (c["trials"], c["objectives"][0])) if feas else None
    # pb was simulated without the profit requirement: re-measure P(profit > 0) at that point.
    if pb:
        from probe import run
        sets = {k: (f"{v:.2f}" if k != "production_run_size" else int(v)) for k, v in pb["decisions"].items()}
        _, r = run(path, sets, tag + "_prof_best")
        pbe, pvel = r["cumulative_profit_m18"]["cert"], r["retail_velocity"]["cert"]
        info = dict(decisions=pb["decisions"], p_breakeven=pbe, p_velocity=pvel,
                    mean_units=r["total_units"]["mean"], mean_profit=r["cumulative_profit_m18"]["mean"])
        return (pbe >= 0.70 and pvel >= 0.70), "max-profit", info
    return False, "none", best


def bisect(lever, lo, hi, tol, flip=False):
    """lo infeasible, hi feasible (flip: feasible below). Returns (threshold value, log)."""
    log = []
    for x in (lo, hi):
        ok, how, info = check(lever, x, f"bp_{lever}_{x:g}")
        log.append(dict(x=x, feasible=ok, how=how, info=info))
    if log[0]["feasible"] or not log[1]["feasible"]:
        return None, log
    while abs(hi - lo) > tol:
        mid = (lo + hi) / 2
        ok, how, info = check(lever, mid, f"bp_{lever}_{mid:g}")
        log.append(dict(x=mid, feasible=ok, how=how, info=info))
        if ok:
            hi = mid
        else:
            lo = mid
    return hi, log


if __name__ == "__main__":
    out = {}
    which = sys.argv[1:] or ["unpaid_dtc", "velocity", "cogs", "single"]
    if "unpaid_dtc" in which:
        out["unpaid_dtc"] = bisect("unpaid_dtc", 0, 2000, 10)
    if "velocity" in which:
        out["velocity"] = bisect("velocity", 1.0, 6.0, 0.05)
    if "cogs" in which:  # feasible at low factor: search factor from 1.0 (infeasible) down to 0.2
        out["cogs"] = bisect("cogs", 1.0, 0.2, 0.02)
    if "single" in which:
        for name, edits in [("sellable12", ["sellable_months=12"]),
                            ("budget0_overhead0", ["launch_budget=0", "monthly_overhead=0"]),
                            ("plan", [])]:
            ok, how, info = check(name, edits, f"bp_{name}")
            out[name] = dict(feasible=ok, how=how, info=info)
    prev = {}
    p = os.path.join(os.path.dirname(M), "work", "bp_results.json")
    if os.path.exists(p):
        prev = json.load(open(p))
    prev.update(out)
    json.dump(prev, open(p, "w"), indent=1, default=str)
    for k, v in out.items():
        print(k, json.dumps(v, default=str)[:1500])
