"""Paid-DTC sweep on plan.8ball.yaml (copy of v2/plan.8ball.yaml, unchanged): DTC ad spend x DTC price,
Amazon held at $5.00 (the v2 closest plan), launch budget $0. Every cell is one `8ball run --seed 1`
(5,000 trials). Then the CAC break points, with CAC pinned in sed-style copies under work/cac/.
Usage: python3 sweep.py   -> work/sweep.json"""
import json, re, subprocess
from pathlib import Path

CLI = "/Users/tylerkrebs/workspace/8ball/target/release/8ball"
HERE = Path(__file__).parent
WORK = HERE / "work"
(WORK / "cac").mkdir(parents=True, exist_ok=True)
SRC = (HERE / "plan.8ball.yaml").read_text()
SPENDS = [0, 2000, 5000, 10000, 20000]
PRICES = [3.00, 3.50, 4.00, 5.00]
AMAZON = 5.0


def pct(o, p):
    return next(v for q, v in o["percentiles"] if abs(q - p) < 1e-9)


def run(path, spend, price):
    args = [CLI, "run", str(path), "--seed", "1", "--json",
            "--decision", f"amazon_price_per_can={AMAZON}",
            "--decision", f"dtc_price_per_can={price}",
            "--decision", f"dtc_acquisition_per_month={spend}"]
    out = json.loads(subprocess.run(args, capture_output=True, text=True, check=True).stdout)
    o = {x["name"]: x for x in out["outputs"]}
    m = lambda n: o[n]["summary"]["mean"]
    return dict(spend=spend, price=price, cmd=" ".join(["8ball"] + args[1:]).replace(str(HERE) + "/", ""),
                ltv_cac_mean=m("dtc_ltv_to_cac"), ltv_cac_p10=pct(o["dtc_ltv_to_cac"], 0.1),
                ltv_cac_p90=pct(o["dtc_ltv_to_cac"], 0.9),
                dtc_cans=m("dtc_units_total"), total_cans=m("total_units"),
                p_be=o["cumulative_profit_m18"]["certainty"]["certainty"],
                p_velocity=o["retail_velocity"]["certainty"]["certainty"],
                profit_mean=m("cumulative_profit_m18"), profit_p50=pct(o["cumulative_profit_m18"], 0.5),
                peak_cash_p50=pct(o["peak_cash_need"], 0.5),
                dtc_contribution_later=m("dtc_contribution_later"),
                dtc_contribution_first_run=m("dtc_contribution_first_run"))


grid = [run(HERE / "plan.8ball.yaml", s, p) for p in PRICES for s in SPENDS]
print(f"{'price':>5} {'spend':>6} {'LTV/CAC':>8} {'DTC cans':>9} {'cans':>8} {'P(BE)':>6} {'P(vel)':>6} {'profit':>9}")
for r in grid:
    print(f"{r['price']:5.2f} {r['spend']:6d} {r['ltv_cac_mean']:8.3f} {r['dtc_cans']:9.0f} {r['total_cans']:8.0f} "
          f"{r['p_be']:6.4f} {r['p_velocity']:6.4f} {r['profit_mean']:9.0f}")


def pin_cac(value):
    """sed-style copy with CAC pinned to a fixed input."""
    block = re.compile(r"\n  cac:\n    label: [^\n]*\n    dist: [^\n]*")
    assert len(block.findall(SRC)) == 1
    text = block.sub("", SRC).replace("inputs:\n", f"inputs:\n  cac: {value} # pinned for break point\n", 1)
    path = WORK / "cac" / f"cac-{value:g}.8ball.yaml"
    path.write_text(text)
    return path


def gain(cac, price, spend=5000):
    """Mean m18 profit with ads minus without, CAC pinned."""
    path = pin_cac(cac)
    on, off = run(path, spend, price), run(path, 0, price)
    return on["profit_mean"] - off["profit_mean"], on


def bisect(test, good, bad, tol=0.05):
    """good passes, bad fails; CAC falls toward good."""
    while abs(bad - good) > tol:
        mid = (good + bad) / 2
        good, bad = (mid, bad) if test(mid) else (good, mid)
    return good


cac_break = {}
for price in PRICES:
    # Paid DTC "pays back by m18": mean profit with $5k/month ads beats $0 ads.
    assert gain(5, price)[0] > 0 and gain(80, price)[0] < 0, price
    b = bisect(lambda c: gain(c, price)[0] > 0, 5, 80)
    g, on = gain(b, price)
    cac_break[f"{price:.2f}"] = dict(cac_payback=b, gain=g, ltv_cac=on["ltv_cac_mean"], p_be=on["p_be"],
                                     dtc_cans=on["dtc_cans"], total_cans=on["total_cans"])
    print(f"price {price:.2f}: paid DTC adds m18 profit at CAC <= {b:.2f} (gain {g:.0f}, LTV/CAC {on['ltv_cac_mean']:.3f}, "
          f"P(BE) {on['p_be']:.4f})", flush=True)

# CAC at which $5k/month of ads at DTC $5.00 lifts P(BE) to 70% (the owner's bar).
assert run(pin_cac(5), 5000, 5.0)["p_be"] >= 0.70 and run(pin_cac(80), 5000, 5.0)["p_be"] < 0.70
b70 = bisect(lambda c: run(pin_cac(c), 5000, 5.0)["p_be"] >= 0.70, 5, 80)
r70 = run(pin_cac(b70), 5000, 5.0)
cac_break["p_be_70_at_5.00_5k"] = dict(cac=b70, **{k: r70[k] for k in ("p_be", "ltv_cac_mean", "dtc_cans", "total_cans", "profit_mean", "cmd")})
print(f"P(BE) >= 70% with $5k/mo at $5.00 needs CAC <= {b70:.2f}: {r70}")

(WORK / "sweep.json").write_text(json.dumps(dict(grid=grid, cac_break=cac_break), indent=1))
