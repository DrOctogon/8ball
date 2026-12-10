"""Stress cases and kill-criteria data for plan.8ball.yaml (copy of ../../plan-closest.8ball.yaml).
Writes model copies to work/, CLI run JSON to out/, prints a summary; results in out/stress.json.
Every number comes from `8ball run <model> --seed 1 --json` (5,000 trials).
Usage: python3 stress.py"""
import json, re, subprocess
from pathlib import Path

CLI = "/Users/tylerkrebs/workspace/8ball/target/release/8ball"
HERE = Path(__file__).parent
WORK, OUT = HERE / "work", HERE / "out"
WORK.mkdir(exist_ok=True)
OUT.mkdir(exist_ok=True)
SRC = (HERE / "plan.8ball.yaml").read_text()


def pin(name, value, text=SRC):
    """Replace an assumption with a fixed input."""
    block = re.compile(rf"\n  {name}:\n    label: [^\n]*\n    dist: [^\n]*")
    assert len(block.findall(text)) == 1, name
    text = block.sub("", text)
    return text.replace("inputs:\n", f"inputs:\n  {name}: {value} # pinned for stress\n", 1)


def replace_once(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new)


# Case 5: retail sells at 1.0 u/s/w in months 1-6 (self-distribution, when the first run sells),
# then the normal base_velocity draw from month 7. retail_velocity (door gating, P(velocity)) is the m7+ draw.
SLOW_START = replace_once(SRC, "  retail_srp: 3.49", "  slow_start_velocity: 1.0 # stress: months 1-6 only\n  retail_srp: 3.49")
SLOW_START = replace_once(
    SLOW_START, "  retail_units: doors * retail_velocity * weeks_per_month",
    "  retail_velocity_month: IF(PERIOD() < distributor_start_month, slow_start_velocity * (retail_srp / retail_reference_price) ^ elasticity, retail_velocity)\n"
    "  retail_units: doors * retail_velocity_month * weeks_per_month")

# Leading indicators for kill criteria (base plan plus outputs only; formulas and draws unchanged).
INDICATORS = replace_once(SRC, "\noutputs:\n", """
  sold_by_m3: IF(PERIOD() <= 3, sold, 0)
  sold_by_m6: IF(PERIOD() <= 6, sold, 0)
  retail_by_m3: IF(PERIOD() <= 3, retail_units, 0)
  cash_by_m6: IF(PERIOD() <= 6, monthly_cash, 0)
  profit_by_m6: IF(PERIOD() <= 6, monthly_profit, 0)
  cans_m3: SUM(sold_by_m3)
  cans_m6: SUM(sold_by_m6)
  retail_cans_m3: SUM(retail_by_m3)
  amazon_packs_per_month: amazon_units / pack_size
  cash_m6: SUM(cash_by_m6)
  profit_m6: SUM(profit_by_m6)

outputs:
  cans_m3: { label: Cans sold months 1-3 }
  cans_m6: { label: Cans sold months 1-6 }
  retail_cans_m3: { label: Retail cans sold months 1-3 }
  amazon_packs_per_month: { label: Amazon 12-packs per month at the plan price }
  cash_m6: { label: Cumulative cash at month 6, format: currency }
  profit_m6: { label: Cumulative profit at month 6, format: currency }
""")

DTC_ON = ("dtc_acquisition_per_month=5000", "dtc_price_per_can=5.0")
CASES = [
    # key, label, model text, decisions
    ("base", "Plan as is (plan-closest)", SRC, ()),
    ("velocity-1.0", "Base velocity pinned at 1.0 u/s/w, all months", pin("base_velocity", 1.0), ()),
    ("cac-80", "CAC pinned at $80 (plan has $0 DTC ads)", pin("cac", 80), ()),
    ("dtc5k", "Reference: $5k/mo DTC ads at $5.00, CAC as planned", SRC, DTC_ON),
    ("dtc5k-cac-80", "CAC pinned at $80 with $5k/mo DTC ads at $5.00", pin("cac", 80), DTC_ON),
    ("elasticity-2.2", "Elasticity pinned at -2.2", pin("elasticity", -2.2), ()),
    ("selfdist-0.50", "Self-distribution cost pinned at $0.50/can", pin("self_dist_cost", 0.50), ()),
    ("slow-start", "Velocity 1.0 in months 1-6 (slow first-run sell-out), normal draw from m7", SLOW_START, ()),
]

OUTS = ["total_units", "cumulative_profit_m18", "retail_velocity", "peak_cash_need", "first_run_sellout_month",
        "breakeven_month", "contribution_m18", "costs_m18", "first_run_floor_shortfall", "dtc_units_total",
        "amazon_units_total", "retail_units_total"]


def pct(o, p):
    return next(v for q, v in o["percentiles"] if abs(q - p) < 1e-9)


def run(key, text, decisions=(), extra=()):
    path = WORK / f"stress-{key}.8ball.yaml"
    path.write_text(text)
    args = [CLI, "run", str(path), "--seed", "1", "--json", *extra]
    for d in decisions:
        args += ["--decision", d]
    print("$", " ".join(args[0:1] + ["run", str(path.relative_to(HERE))] + args[3:]), flush=True)
    raw = subprocess.run(args, capture_output=True, text=True, check=True).stdout
    (OUT / f"run-{key}.json").write_text(raw)
    o = {x["name"]: x for x in json.loads(raw)["outputs"]}
    r = {}
    for n in OUTS:
        r[n] = dict(mean=o[n]["summary"]["mean"], p10=pct(o[n], .1), p50=pct(o[n], .5), p90=pct(o[n], .9))
    r["p_breakeven"] = o["cumulative_profit_m18"]["certainty"]["certainty"]
    r["p_velocity"] = o["retail_velocity"]["certainty"]["certainty"]
    return r


results = {}
for key, label, text, dec in CASES:
    r = run(key, text, dec)
    r["label"], r["decisions"] = label, list(dec)
    results[key] = r
    print(f"  {label}: P(BE) {r['p_breakeven']:.1%}  P(vel) {r['p_velocity']:.1%}  cans {r['total_units']['mean']:,.0f}  "
          f"profit mean {r['cumulative_profit_m18']['mean']:,.0f}  peak cash P50 {r['peak_cash_need']['p50']:,.0f} "
          f"P90 {r['peak_cash_need']['p90']:,.0f}  sell-out P50 m{r['first_run_sellout_month']['p50']:.0f} "
          f"(P10 m{r['first_run_sellout_month']['p10']:.0f}, P90 m{r['first_run_sellout_month']['p90']:.0f})", flush=True)

# Indicators: same draws as base (check), trials.csv for conditional odds (see kill.py).
ind_path = WORK / "plan-indicators.8ball.yaml"
ind_path.write_text(INDICATORS)
cmd = [CLI, "run", str(ind_path), "--seed", "1", "--out", str(OUT / "indicators")]
print("$ 8ball run work/plan-indicators.8ball.yaml --seed 1 --out out/indicators", flush=True)
subprocess.run(cmd, capture_output=True, text=True, check=True)
(OUT / "stress.json").write_text(json.dumps(results, indent=1))
