"""Break points on plan-closest.8ball.yaml: one lever at a time, everything else at plan values, find the
value where P(cumulative profit at m18 >= 0) reaches 70% (8ball run, 5,000 trials, seed 1).
A grid scan finds the first passing value (and checks every larger grid value also passes), then
bisection narrows it. Copies land in work/bp/; results in work/bp/results.json.
Usage: python3 breakpoints.py"""
import json, re, subprocess
from pathlib import Path

CLI = "/Users/tylerkrebs/workspace/8ball/target/release/8ball"
HERE = Path(__file__).parent
BP = HERE / "work" / "bp"
BP.mkdir(parents=True, exist_ok=True)
SRC = (HERE / "plan-closest.8ball.yaml").read_text()
TARGET = 0.70


def pin(name, value, text=SRC):
    """Replace an assumption with a fixed input."""
    block = re.compile(rf"\n  {name}:\n    label: [^\n]*\n    dist: [^\n]*")
    assert len(block.findall(text)) == 1, name
    text = block.sub("", text)
    return text.replace("inputs:\n", f"inputs:\n  {name}: {value} # pinned for break point\n", 1)


def set_input(name, value, text=SRC):
    pat = re.compile(rf"\n  {name}: [0-9.]+")
    assert len(pat.findall(text)) == 1, name
    return pat.sub(f"\n  {name}: {value}", text)


def run(text, tag, decisions=()):
    path = BP / f"{tag}.8ball.yaml"
    path.write_text(text)
    args = [CLI, "run", str(path), "--seed", "1", "--json"]
    for d in decisions:
        args += ["--decision", d]
    out = json.loads(subprocess.run(args, capture_output=True, text=True, check=True).stdout)
    o = {x["name"]: x for x in out["outputs"]}
    return dict(p_profit=o["cumulative_profit_m18"]["certainty"]["certainty"],
                p_velocity=o["retail_velocity"]["certainty"]["certainty"],
                mean_profit=o["cumulative_profit_m18"]["summary"]["mean"],
                mean_cans=o["total_units"]["summary"]["mean"])


def breakpoint(label, make, grid, tol, increasing=True):
    """First grid value (in the direction that helps) reaching TARGET, refined by bisection."""
    scan = [(x, run(make(x), f"{label}-{x:g}")) for x in grid]
    for x, r in scan:
        print(f"  {label} {x:g}: P(profit>0)={r['p_profit']:.4f} mean profit={r['mean_profit']:.0f}", flush=True)
    ok = [r["p_profit"] >= TARGET for _, r in scan]
    if not any(ok):
        return dict(lever=label, break_point=None, scan=[(x, r["p_profit"]) for x, r in scan])
    i = ok.index(True)
    monotone = all(ok[i:])
    if i == 0:
        return dict(lever=label, break_point=grid[0], note="passes at the first grid value", **scan[0][1])
    lo, hi = grid[i - 1], grid[i]  # lo fails, hi passes
    best = scan[i][1]
    while abs(hi - lo) > tol:
        mid = (lo + hi) / 2
        r = run(make(mid), f"{label}-{mid:g}")
        if r["p_profit"] >= TARGET:
            hi, best = mid, r
        else:
            lo = mid
    return dict(lever=label, break_point=hi, monotone_on_grid=monotone, **best)


results = {"plan_closest": run(SRC, "plan-closest")}
print("plan-closest", results["plan_closest"], flush=True)

results["base_velocity"] = breakpoint("base_velocity", lambda x: pin("base_velocity", x), [1.5, 2, 2.5, 3, 4, 5, 6, 8], 0.01)
results["amazon_base_packs"] = breakpoint("amazon_base_packs", lambda x: pin("amazon_base_packs", x), [150, 200, 250, 300, 400, 600, 800], 1)
results["target_doors"] = breakpoint("target_doors", lambda x: pin("target_doors", x), [500, 800, 1200, 2000, 3000, 5000], 5)
# Overhead helps as it falls: scan downward (grid in the helping direction).
results["monthly_overhead"] = breakpoint("monthly_overhead", lambda x: set_input("monthly_overhead", x), [1500, 1250, 1000, 750, 500, 250, 0], 10)

# Co-packer setup: the plan reads the $1.30 first run as all-in (no separate fee). Adding $5k back in month 1:
setup = SRC.replace("  monthly_overhead: 1500", "  monthly_overhead: 1500\n  copacker_setup: 5000").replace(
    "fixed_costs: monthly_overhead + IF(PERIOD() <= 6, launch_budget / 6, 0)",
    "fixed_costs: monthly_overhead + IF(PERIOD() <= 6, launch_budget / 6, 0) + IF(PERIOD() = 1, copacker_setup, 0)")
assert setup.count("copacker_setup") == 2
results["with_copacker_setup_5k"] = run(setup, "copacker-setup-5k")

# Paid DTC: with CAC pinned, does $5k/month of ads raise mean m18 profit? DTC price $5.00 (the bound;
# LTV/CAC rises with price up to ~$7.50 at elasticity -1.5). Break point = highest CAC where it does.
def dtc_gain(cac):
    text = pin("cac", cac)
    on = run(text, f"cac-{cac:g}-on", ["dtc_price_per_can=5.0", "dtc_acquisition_per_month=5000"])
    off = run(text, f"cac-{cac:g}-off", ["dtc_price_per_can=5.0", "dtc_acquisition_per_month=0"])
    return on["mean_profit"] - off["mean_profit"], on

cac_scan = []
for c in [45, 35, 30, 25, 20, 15, 10]:
    g, on = dtc_gain(c)
    cac_scan.append((c, g, on["p_profit"]))
    print(f"  cac {c}: mean profit gain from $5k/mo ads={g:.0f}, P(profit>0) with ads={on['p_profit']:.4f}", flush=True)
i = next(k for k, (_, g, _) in enumerate(cac_scan) if g > 0)
hi, lo = cac_scan[i - 1][0], cac_scan[i][0]  # hi loses, lo gains
while hi - lo > 0.1:
    mid = (hi + lo) / 2
    if dtc_gain(mid)[0] > 0:
        lo = mid
    else:
        hi = mid
g, on = dtc_gain(lo)
results["dtc_cac"] = dict(lever="cac", break_point=lo, gain_at_break=g, p_profit_with_ads=on["p_profit"], scan=cac_scan)

(BP / "results.json").write_text(json.dumps(results, indent=1))
print(json.dumps(results, indent=1))
