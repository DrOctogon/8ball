#!/usr/bin/env python3
"""Three robustness checks on v2/plan-closest.8ball.yaml (seed 1, 5,000 trials, fixed decisions, `8ball run` only):
1. horizon: break-even judged at month 18..36 instead of 18
2. payment terms: retail invoices paid 30/60 days late; 2 months of stock held (lead-time proxy)
3. Amazon price capped near market instead of $5.00
Run: python3 checks.py   (writes results.json; variants land in work/)"""
import json, pathlib, subprocess

HERE = pathlib.Path(__file__).parent
CLI = str(HERE / "../../../../target/release/8ball")
BASE = (HERE / "../plan-closest.8ball.yaml").read_text()
WORK = HERE / "work"
WORK.mkdir(exist_ok=True)


def variant(name, edits):
    """Copy of the plan with exact-string edits; each old string must occur exactly once."""
    s = BASE
    for old, new in edits:
        assert s.count(old) == 1, (name, old, s.count(old))
        s = s.replace(old, new)
    p = WORK / f"{name}.8ball.yaml"
    p.write_text(s)
    return p


def run(path, amazon=5.0):
    out = subprocess.run([CLI, "run", str(path), "--seed", "1", "--json",
                          "--decision", f"amazon_price_per_can={amazon}",
                          "--decision", "dtc_price_per_can=4.9", "--decision", "dtc_acquisition_per_month=0"],
                         check=True, capture_output=True, text=True).stdout
    o = {x["name"]: x for x in json.loads(out)["outputs"]}
    pct = lambda name, p: dict((round(a, 2), b) for a, b in o[name]["percentiles"])[p]
    return {
        "p_profit": o["cumulative_profit_m18"]["certainty"]["certainty"],
        "profit_mean": o["cumulative_profit_m18"]["summary"]["mean"],
        "profit_p50": o["cumulative_profit_m18"]["summary"]["median"],
        "cans_mean": o["total_units"]["summary"]["mean"],
        "amazon_cans_mean": o["amazon_units_total"]["summary"]["mean"],
        "peak_cash_p50": o["peak_cash_need"]["summary"]["median"],
        "peak_cash_p90": pct("peak_cash_need", 0.9),
        "p_velocity": o["retail_velocity"]["certainty"]["certainty"],
        "amazon_contribution_later": o["amazon_contribution_later"]["summary"]["mean"],
        "amazon_contribution_first_run": o["amazon_contribution_first_run"]["summary"]["mean"],
    }


HORIZON = lambda n: [("timeline: { periods: 18, start: 1 }", f"timeline: {{ periods: {n}, start: 1 }}")]
CASH = "  monthly_cash: monthly_profit + cogs_expense - production_cost\n"
# Retail invoice = what the store/distributor owes the brand (net per can before the brand's own freight).
RECV = ("  retail_receivable: self_dist_units * (self_dist_net + freight_per_can) + distributor_units * (distributor_net + freight_per_can)\n"
        "  receivable_lag1: PREV(retail_receivable, 0)\n"
        "  receivable_lag2: PREV(receivable_lag1, 0)\n")
TERMS = lambda lag: [(CASH, RECV + CASH.rstrip("\n") + f" - retail_receivable + receivable_lag{lag}\n")]
STOCK2 = [("  cover_months: 1\n", "  cover_months: 2\n")]

res = {"base": run(variant("base", []))}
assert abs(res["base"]["p_profit"] - 0.3662) < 1e-9, res["base"]  # must reproduce the audited plan

res["horizon"] = {n: run(variant(f"h{n}", HORIZON(n))) for n in (18, 21, 24, 27, 30, 36)}
res["terms"] = {
    "net30": run(variant("net30", TERMS(1))),
    "net60": run(variant("net60", TERMS(2))),
    "stock2": run(variant("stock2", STOCK2)),
    "net60_stock2": run(variant("net60_stock2", TERMS(2) + STOCK2)),
}
# Payment timing moves cash, never profit.
for k in ("net30", "net60"):
    assert abs(res["terms"][k]["profit_mean"] - res["base"]["profit_mean"]) < 1e-6, k
    assert res["terms"][k]["peak_cash_p50"] >= res["base"]["peak_cash_p50"], k
res["amazon"] = {p: run(variant("base", []), amazon=p) for p in (2.5, 2.9, 3.0, 3.5, 4.0, 4.5, 5.0)}
res["amazon_h24"] = {p: run(variant("h24", HORIZON(24)), amazon=p) for p in (2.9, 3.0, 3.5, 4.0, 5.0)}
res["h24_overhead"] = {o: run(variant(f"h24_o{o}", HORIZON(24) + [("monthly_overhead: 1500", f"monthly_overhead: {o}")]))
                       for o in (875, 1000, 1250, 2000)}

(HERE / "results.json").write_text(json.dumps(res, indent=1))
f = lambda r: f"P={r['p_profit']*100:5.1f}%  profit mean {r['profit_mean']:>9,.0f} p50 {r['profit_p50']:>9,.0f}  cans {r['cans_mean']:>8,.0f}  peak cash p50 {r['peak_cash_p50']:>7,.0f} p90 {r['peak_cash_p90']:>7,.0f}"
print("base        ", f(res["base"]))
for sec in ("horizon", "terms", "amazon", "amazon_h24", "h24_overhead"):
    print(sec)
    for k, r in res[sec].items():
        extra = f"  amz contrib later {r['amazon_contribution_later']:.3f} first {r['amazon_contribution_first_run']:.3f} amz cans {r['amazon_cans_mean']:,.0f}" if sec.startswith("amazon") else ""
        print(f"  {str(k):12}", f(r), extra)
