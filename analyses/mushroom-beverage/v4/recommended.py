#!/usr/bin/env python3
"""The recommended operating plan (PLAN.md), evaluated on operating.8ball.yaml across the three demand
scenarios, plus single-lever sensitivities. Writes recommended.8ball.yaml (plan as initial decisions) and
recommended.json. Run after plan.py: python3 recommended.py"""
import json, pathlib
from plan import HERE, WORK, model, run, success, DEMAND

TERMS = [("  trade_spend: 0.15", "  trade_spend: 0.10")]  # the one term change the plan asks for
PLAN = {"retail_srp": 3.49, "new_run_cogs": 1.30, "dsd_doors_m12": 200, "distributor_start_month": 19,
        "amazon_price_per_can": 4.5}

# Deterministic floor arithmetic (hand check of the model's per-can economics)
self_net = 3.49 * 0.65 * (1 - 0.10 - 0.02) - 0.10
dist_net = 3.49 * 0.65 * 0.75 * (1 - 0.10 - 0.02) - 0.10
amz_net = 4.5 * (1 - 0.15 - 0.18) - 9.30 / 12
ceil = {"self_dist": self_net - 0.30 - 0.25, "distributor": dist_net - 0.25, "amazon_4.50": amz_net - 0.25}

out = {"plan": PLAN, "cogs_ceiling": ceil, "scenarios": {}, "sensitivity": {}}
paths = {d: model(f"rec_{d}", TERMS + [("  demand_scale: 1\n", f"  demand_scale: {s}\n")]) for d, s in DEMAND.items()}
for d, p in paths.items():
    r = run(p, PLAN)
    r["success"] = success(r)
    out["scenarios"][d] = r
SENS = {
    "cogs_1.20": {"new_run_cogs": 1.20}, "cogs_1.35": {"new_run_cogs": 1.35}, "cogs_1.50_fails_floor": {"new_run_cogs": 1.50},
    "amazon_4.00": {"amazon_price_per_can": 4.0}, "amazon_5.00": {"amazon_price_per_can": 5.0},
    "dsd_100": {"dsd_doors_m12": 100}, "dsd_0": {"dsd_doors_m12": 0},
    "gateB_distributor_m13_cogs_1.10": {"new_run_cogs": 1.10, "distributor_start_month": 13},
}
for name, ch in SENS.items():
    out["sensitivity"][name] = {}
    for d, p in paths.items():
        r = run(p, {**PLAN, **ch})
        r["success"] = success(r)
        out["sensitivity"][name][d] = r
# Owner's original terms (trade 15%) at the same plan, for contrast
out["owner_terms_trade15"] = {d: (lambda r: {**r, "success": success(r)})(run(model(f"rec15_{d}", [("  demand_scale: 1\n", f"  demand_scale: {s}\n")]), PLAN))
                              for d, s in DEMAND.items()}

# Plan file: the operating model with trade 10% and the plan's decisions as initial values.
s = (HERE / "operating.8ball.yaml").read_text()
for old, new in TERMS + [
    ("  retail_srp: { type: continuous, min: 3.49, max: 3.99, step: 0.10, initial: 3.99 }",
     "  retail_srp: { type: continuous, min: 3.49, max: 3.99, step: 0.10, initial: 3.49 }"),
    ("  new_run_cogs: { type: continuous, min: 0.90, max: 1.91, step: 0.01, initial: 1.25 }",
     "  new_run_cogs: { type: continuous, min: 0.90, max: 1.91, step: 0.01, initial: 1.30 }"),
    ("  dsd_doors_m12: { type: continuous, min: 0, max: 200, step: 10, initial: 100 }",
     "  dsd_doors_m12: { type: continuous, min: 0, max: 200, step: 10, initial: 200 }"),
    ("  amazon_price_per_can: { type: continuous, min: 3.00, max: 5.00, step: 0.10, initial: 4.00 }",
     "  amazon_price_per_can: { type: continuous, min: 3.00, max: 5.00, step: 0.10, initial: 4.50 }"),
    ("# v4 OPERATING MODEL:", "# RECOMMENDED PLAN (PLAN.md): trade spend 10%, SRP $3.49, batch 4 only at landed COGS <= $1.30, +200 DSD doors\n"
     "# by month 12, no distributor unless landed COGS <= $1.15, Amazon $4.50, no paid DTC. Written by recommended.py.\n# v4 OPERATING MODEL:"),
]:
    assert s.count(old) == 1, old
    s = s.replace(old, new)
(HERE / "recommended.8ball.yaml").write_text(s)
assert run(HERE / "recommended.8ball.yaml", PLAN) == {k: v for k, v in out["scenarios"]["research"].items() if k != "success"}

(HERE / "recommended.json").write_text(json.dumps(out, indent=1))
print("COGS ceilings (floor $0.25):", {k: round(v, 3) for k, v in ceil.items()})
f = lambda r: (f"ok={str(r['success']):5} P(cash) {r['p_cash']:.3f} P(profit) {r['p_profit']:.3f} P(vel) {r['p_velocity']:.3f} cans {r['cans_mean']:>8,.0f}"
               f" cash p10/50 {r['cash_p10']:>8,.0f}/{r['cash_p50']:>8,.0f} profit p50 {r['profit_p50']:>8,.0f} peak p50/p90 {r['peak_cash_p50']:>6,.0f}/{r['peak_cash_p90']:>6,.0f}"
               f" runs {r['runs_p50']:.0f} 1st m{r['first_run_p50']:.0f} sellout m{r['stock_sellout_p50']:.0f} doors {r['doors_p50']:.0f}"
               f" c/can self {r['self_new']:.2f} dist {r['dist_new']:.2f} amz {r['amz_new']:.2f}")
print("PLAN"); [print(f"  {d:14}", f(r)) for d, r in out["scenarios"].items()]
print("owner terms (trade 15%)"); [print(f"  {d:14}", f(r)) for d, r in out["owner_terms_trade15"].items()]
for n, v in out["sensitivity"].items():
    print(n); [print(f"  {d:14}", f(r)) for d, r in v.items()]
