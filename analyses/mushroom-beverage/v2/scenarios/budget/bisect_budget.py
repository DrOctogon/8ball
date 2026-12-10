"""How much launch/trade marketing can the plan afford? For each monthly overhead, bisect launch_budget on
[-$150k, $150k] for the largest budget with P(cumulative profit m18 > 0) >= 70%, at the first-run-excepted
optimum point (Amazon $5.00, DTC $4.90, $0 DTC ads). The budget is a pure cost, so that point is the max-P(profit)
point at every budget (confirmed by the earlier `8ball optimize` runs in work/opt-oh*-b*.json). With the same
seed every trial shifts by the same dollars, so P is monotone in the budget. A negative budget is a cash subsidy
(information only: it sizes the gap when even $0 fails). 5,000 trials, seed 1.
Usage: python3 bisect_budget.py   (prints every command; results in work/results.json)."""
import json, subprocess
from pathlib import Path

CLI = "/Users/tylerkrebs/workspace/8ball/target/release/8ball"
HERE = Path(__file__).parent
WORK = HERE / "work"
WORK.mkdir(exist_ok=True)
DECISIONS = ["amazon_price_per_can=5.0", "dtc_price_per_can=4.9", "dtc_acquisition_per_month=0"]
TOL = 100  # $


def run(overhead, budget):
    text = (HERE / "plan.8ball.yaml").read_text()
    for old, new in [("  launch_budget: 0 ", f"  launch_budget: {budget} "), ("  monthly_overhead: 1500 ", f"  monthly_overhead: {overhead} ")]:
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    path = WORK / f"fixed-oh{overhead}-b{budget}.8ball.yaml"
    path.write_text(text)
    args = [CLI, "run", path, "--seed", 1, "--json"] + [a for d in DECISIONS for a in ("--decision", d)]
    print("$", " ".join(str(a) for a in args), flush=True)
    res = subprocess.run([str(a) for a in args], capture_output=True, text=True, check=True)
    o = {x["name"]: x for x in json.loads(res.stdout)["outputs"]}
    return dict(budget=budget, p_be=o["cumulative_profit_m18"]["certainty"]["certainty"],
                p_velocity=o["retail_velocity"]["certainty"]["certainty"], cans=o["total_units"]["summary"]["mean"],
                profit_mean=o["cumulative_profit_m18"]["summary"]["mean"], model=str(path.relative_to(HERE)))


results = {}
for overhead in (1500, 3000, 875):
    lo, hi = -150000, 150000
    lo_pt, hi_pt = run(overhead, lo), run(overhead, hi)
    assert lo_pt["p_be"] >= 0.70 > hi_pt["p_be"], (overhead, lo_pt, hi_pt)
    while hi - lo > TOL:
        mid = (lo + hi) // 2
        pt = run(overhead, mid)
        if pt["p_be"] >= 0.70:
            lo, lo_pt = mid, pt
        else:
            hi, hi_pt = mid, pt
    results[overhead] = dict(at_zero=run(overhead, 0), largest_ok=lo_pt, first_fail=hi_pt)
    print(json.dumps(results[overhead], indent=1), flush=True)

(WORK / "results.json").write_text(json.dumps(results, indent=1))
