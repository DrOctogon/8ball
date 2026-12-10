#!/usr/bin/env python3
"""Grid search of the v4 operating model (operating.8ball.yaml): which lever settings meet success?
`8ball run --decision ...`, seed 1, 5,000 trials. Writes results.json (every grid point) and prints the
best plan per scenario. Run: python3 plan.py"""
import itertools, json, pathlib, subprocess
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).parent
CLI = str(HERE / "../../../target/release/8ball")
BASE = (HERE / "operating.8ball.yaml").read_text()
WORK = HERE / "work"
WORK.mkdir(exist_ok=True)

# Validation: no stock, v2 launch structure -> must equal v2/actual-cogs central m18 (Amazon $5) exactly.
VALIDATE = [("  stock_cans: 35057", "  stock_cans: 0"), ("  committed_cash_due: 5050.89", "  committed_cash_due: 0"),
            ("  existing_doors: 1 ", "  existing_doors: 0 ")]
OWNER = []
BETTER = [("  retailer_margin: 0.35", "  retailer_margin: 0.30"), ("  distributor_margin: 0.25", "  distributor_margin: 0.20"),
          ("  trade_spend: 0.15", "  trade_spend: 0.10")]  # best cell of v2/scenarios/terms
DEMAND = {"research": 1, "mid": 2, "observed_pace": 2.8}  # 2.8 ~ 4,200 cans/mo actually sold vs ~1,500 modeled (PLAN.md)


def model(name, edits):
    s = BASE
    for old, new in edits:
        assert s.count(old) == 1, (name, old)
        s = s.replace(old, new)
    p = WORK / f"{name}.8ball.yaml"
    p.write_text(s)
    return p


def run(path, d):
    args = [CLI, "run", str(path), "--seed", "1", "--json"]
    for k, v in d.items():
        args += ["--decision", f"{k}={v}"]
    o = {x["name"]: x for x in json.loads(subprocess.run(args, check=True, capture_output=True, text=True).stdout)["outputs"]}
    pct = lambda n, p: dict((round(a, 2), b) for a, b in o[n]["percentiles"])[p]
    med = lambda n: o[n]["summary"]["median"]
    mean = lambda n: o[n]["summary"]["mean"]
    return {
        **d,
        "p_velocity": o["retail_velocity"]["certainty"]["certainty"],
        "p_cash": o["cash_m18"]["certainty"]["certainty"],
        "p_profit": o["cumulative_profit_m18"]["certainty"]["certainty"],
        "cans_mean": mean("total_units"), "cans_p50": med("total_units"),
        "cash_p10": pct("cash_m18", 0.1), "cash_p50": med("cash_m18"),
        "profit_p50": med("cumulative_profit_m18"), "profit_mean": mean("cumulative_profit_m18"),
        "peak_cash_p50": med("peak_cash_need"), "peak_cash_p90": pct("peak_cash_need", 0.9),
        "runs_p50": med("production_runs"), "first_run_p50": med("first_new_run_month"),
        "stock_sellout_p50": med("stock_sellout_month"), "doors_p50": med("final_doors"),
        "self_new": mean("self_dist_contribution_new"), "dist_new": mean("distributor_contribution_new"),
        "amz_new": mean("amazon_contribution_new"),
    }


def success(r, floor=0.25):
    floors = r["self_new"] >= floor - 1e-9 and r["amz_new"] >= floor - 1e-9
    if r["distributor_start_month"] <= 18:
        floors = floors and r["dist_new"] >= floor - 1e-9
    return floors and r["p_velocity"] >= 0.70 and r["p_cash"] >= 0.70


if __name__ == "__main__":
    v = run(model("validate", VALIDATE), {"retail_srp": 3.49, "new_run_cogs": 1.9084, "dsd_doors_m12": 0,
                                         "distributor_start_month": 7, "amazon_price_per_can": 5})
    ref = json.loads((HERE / "../v2/actual-cogs/results.json").read_text())["cases"]["central"]["m18_amazon5"]
    assert abs(v["profit_mean"] - ref["profit_mean"]) < 1e-6 and v["cans_mean"] == ref["cans_mean"], (v, ref)

    GRID = {"retail_srp": [3.49, 3.79, 3.99],
            "new_run_cogs": [0.90, 1.00, 1.10, 1.20, 1.30, 1.40, 1.50, 1.60, 1.75, 1.91],
            "dsd_doors_m12": [0, 50, 100, 150, 200],
            "distributor_start_month": [7, 13, 19],
            "amazon_price_per_can": [3.5, 4.0, 4.5, 5.0]}
    keys = list(GRID)
    jobs = []
    for tname, tedits in (("owner_terms", OWNER), ("better_terms", BETTER)):
        for dname, scale in DEMAND.items():
            path = model(f"{tname}_{dname}", tedits + [("  demand_scale: 1\n", f"  demand_scale: {scale}\n")])
            for combo in itertools.product(*GRID.values()):
                jobs.append((tname, dname, path, dict(zip(keys, combo))))
    with ThreadPoolExecutor(10) as ex:
        rows = list(ex.map(lambda j: {"terms": j[0], "demand": j[1], **run(j[2], j[3])}, jobs))
    for r in rows:
        r["success"] = success(r)
    (HERE / "results.json").write_text(json.dumps(rows))
    print(f"{len(rows)} grid points, {sum(r['success'] for r in rows)} meet success")
    for t in ("owner_terms", "better_terms"):
        for d in DEMAND:
            ok = [r for r in rows if r["terms"] == t and r["demand"] == d and r["success"]]
            if not ok:
                print(f"{t:13} {d:14} none")
                continue
            b = max(ok, key=lambda r: (r["cans_mean"], -r["new_run_cogs"]))
            hi = max(r["new_run_cogs"] for r in ok)
            print(f"{t:13} {d:14} max cogs {hi:.2f} | best: srp {b['retail_srp']} cogs {b['new_run_cogs']} dsd {b['dsd_doors_m12']}"
                  f" dist m{b['distributor_start_month']} amz {b['amazon_price_per_can']} -> cans {b['cans_mean']:,.0f}"
                  f" P(cash) {b['p_cash']:.3f} P(vel) {b['p_velocity']:.3f} P(profit) {b['p_profit']:.3f} runs {b['runs_p50']:.0f}")
