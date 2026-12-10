# Build scenario.json from the seed-1 optimize runs in grid/ (run_grid.sh). Feasible: the optimizer's
# best point. Infeasible: the closest joint point the optimizer simulated —
#   floor kept:    best P(break-even) at the lowest grid SRP that meets the retail floor
#                  (velocity is as high as the floor allows there);
#   floor dropped: best P(break-even) among points with P(velocity >= 1.5) >= 70%.
# 5,000-trial refined results are preferred over 1,000-trial search results when the pool has any.
import json

def pct(p): return f"{100 * p:.0f}%"

def row(route, prefix, cogs, budget, floor):
    d = json.load(open(f"grid/{prefix}c{cogs}_b{budget}_floor{floor}.opt.json"))
    r = {"scenario": route, "cogs": f"${cogs}", "budget": f"${budget // 1000}k",
         "retail_floor": "Yes" if floor == "yes" else "No"}
    if d.get("best") is not None and d["candidates"][d["best"]]["feasible"]:
        b = d["candidates"][d["best"]]; x = b["decisions"]  # 'best' is a 0-based index
        return r | {"prices": f"${x['retail_srp']:.2f} / ${x['dtc_price_per_can']:.2f} / ${x['amazon_price_per_can']:.2f}",
                    "cans": f"{b['objectives'][0] / 1000:.0f}k", "p_velocity": pct(b["requirements"][1]),
                    "p_breakeven": pct(b["requirements"][0]), "status": "good"}
    ok = [c for c in d["candidates"] if c["requirements"][0] is not None]
    if floor == "yes" and ok:
        lo = min(c["decisions"]["retail_srp"] for c in ok)
        pool = [c for c in ok if abs(c["decisions"]["retail_srp"] - lo) < 1e-9]
    else:
        pool = [c for c in ok if c["requirements"][1] >= 0.70]
    pool = [c for c in pool if c.get("refined")] or pool
    r |= {"prices": "Infeasible", "cans": "—"}
    if not pool:  # no price in range meets the retail floor
        return r | {"p_velocity": "—", "p_breakeven": "—", "status": "bad"}
    c = max(pool, key=lambda c: c["requirements"][0])
    pb, pv = c["requirements"]
    return r | {"p_velocity": pct(pv), "p_breakeven": pct(pb),
                "status": "warn" if min(pb, pv) >= 0.65 else "bad"}

rows = [row(route, prefix, cogs, b, fl)
        for route, prefix in [("Direct to store", ""), ("Distributor (comparison)", "dist_")]
        for fl in ("yes", "no") for cogs in ("1.50", "1.20") for b in (250000, 100000, 50000)]
out = {"title": "Direct-to-store retail vs distributor: feasibility at $1.50 and $1.20 COGS",
       "headline": "Going direct to store cuts the shelf price needed for the $0.25 floor to $4.71 (COGS $1.50) "
                   "or $4.06 (COGS $1.20), but 70% velocity holds only up to about $3.59-3.74, so the floor is still "
                   "infeasible at every budget; without the floor it works only at a $50k budget, with fewer cans than "
                   "the distributor route.",
       "rows": rows}
json.dump(out, open("scenario.json", "w"), indent=2, ensure_ascii=False)
for r in rows: print(r)
