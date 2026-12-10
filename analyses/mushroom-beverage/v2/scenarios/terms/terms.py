"""Trade-term / self-distribution-cost scenarios on the v2 staged plan (plan.8ball.yaml, a copy of ../../plan.8ball.yaml).
1. Closed form: first-run ($1.30) retail contribution per can for every grid cell (no CLI needed).
2. Grid: sed copies of plan.8ball.yaml into work/grid/, each run with `8ball run --seed 1` at the v2 closest point
   (Amazon $5.00, DTC $4.90, $0/month DTC ads, $0 launch budget).
3. Optimize (first-run-excepted constraints as written in plan.8ball.yaml, $0 budget, CMA-ES default, 600 candidates,
   seed 1) for the main cells, then re-run each best (feasible best, else closest) point at 5,000 trials.
Usage: python3 terms.py   (prints every CLI command; results in work/results.json)."""
import itertools, json, subprocess
from pathlib import Path

CLI = "/Users/tylerkrebs/workspace/8ball/target/release/8ball"
HERE = Path(__file__).parent
GRID = HERE / "work" / "grid"
GRID.mkdir(parents=True, exist_ok=True)
SRP, DED, FREIGHT, FIRST, LATER, FLOOR = 3.49, 0.02, 0.10, 1.30, 0.90, 0.25
CLOSEST = {"amazon_price_per_can": 5.0, "dtc_price_per_can": 4.9, "dtc_acquisition_per_month": 0}

RETAILER, TRADE, SELF_COST, DISTRIBUTOR = (0.30, 0.35, 0.40), (0.10, 0.15, 0.20), (0.15, 0.23, 0.30, 0.50), (0.20, 0.25, 0.30)
MAIN = {  # (retailer, trade, self-dist cost, distributor)
    "base": (0.35, 0.15, 0.30, 0.25),
    "selfcost-0.23": (0.35, 0.15, 0.23, 0.25),
    "selfcost-0.15": (0.35, 0.15, 0.15, 0.25),
    "trade-10": (0.35, 0.10, 0.30, 0.25),
    "retailer-30": (0.30, 0.15, 0.30, 0.25),
    "distributor-20": (0.35, 0.15, 0.30, 0.20),
    "both-routes-clear": (0.30, 0.10, 0.30, 0.20),
    "best-terms": (0.30, 0.10, 0.15, 0.20),
    "worst-terms": (0.40, 0.20, 0.50, 0.30),
}


def self_dist_contribution(r, t, s, cogs):
    return SRP * (1 - r) * (1 - t - DED) - FREIGHT - s - cogs


def distributor_contribution(r, t, d, cogs):
    return SRP * (1 - r) * (1 - d) * (1 - t - DED) - FREIGHT - cogs


# Acceptance checks at the owner's terms (hand values from the brief).
assert round(self_dist_contribution(0.35, 0.15, 0.30, FIRST), 4) == 0.1829
assert round(self_dist_contribution(0.35, 0.15, 0.30, LATER), 4) == 0.5829
assert round(distributor_contribution(0.35, 0.15, 0.25, FIRST), 4) == 0.0121
assert round(distributor_contribution(0.35, 0.15, 0.25, LATER), 4) == 0.4121


def key(r, t, s, d):
    return f"r{round(r*100)}-t{round(t*100)}-s{s:.2f}-d{round(d*100)}"


def sh(args, out):
    print("$", " ".join(str(a) for a in args), ">", out.relative_to(HERE), flush=True)
    res = subprocess.run([str(a) for a in args], capture_output=True, text=True)
    # optimize exits 1 when no candidate is feasible but still prints the full JSON.
    if res.returncode not in (0, 1) or not res.stdout:
        raise SystemExit(res.stderr)
    out.write_text(res.stdout)
    return json.loads(res.stdout)


def write_copy(r, t, s, d):
    path = GRID / f"{key(r, t, s, d)}.8ball.yaml"
    # Self-dist cost: planned value and triangular mode both set to s (min 0.15 / max 0.50 kept).
    seds = [f"s/^  retailer_margin: 0.35$/  retailer_margin: {r}/",
            f"s/^  trade_spend: 0.15$/  trade_spend: {t}/",
            f"s/^  distributor_margin: 0.25$/  distributor_margin: {d}/",
            f"s/^  self_dist_cost_planned: 0.30 /  self_dist_cost_planned: {s} /",
            f"s/min: 0.15, mode: 0.30, max: 0.50/min: 0.15, mode: {s}, max: 0.50/"]
    text = subprocess.run(["sed"] + sum((["-e", e] for e in seds), []) + [str(HERE / "plan.8ball.yaml")],
                          capture_output=True, text=True, check=True).stdout
    for needle in (f"retailer_margin: {r}\n", f"trade_spend: {t}\n", f"distributor_margin: {d}\n",
                   f"self_dist_cost_planned: {s} ", f"mode: {s}, max: 0.50"):
        assert needle in text, (path, needle)
    path.write_text(text)
    return path


def stats(run):
    out = {o["name"]: o for o in run["outputs"]}
    cert = lambda n: out[n]["certainty"]["certainty"]
    mean = lambda n: out[n]["summary"]["mean"]
    return dict(cans=mean("total_units"), p_profit=cert("cumulative_profit_m18"), p_velocity=cert("retail_velocity"),
                profit_mean=mean("cumulative_profit_m18"), shortfall=mean("first_run_floor_shortfall"),
                sd_first=mean("self_dist_contribution_first_run"), dist_first=mean("distributor_contribution_first_run"))


results = {"closed_form": {}, "grid": {}, "optimize": {}}
for r, t, s, d in itertools.product(RETAILER, TRADE, SELF_COST, DISTRIBUTOR):
    k = key(r, t, s, d)
    results["closed_form"][k] = dict(
        self_dist_first=self_dist_contribution(r, t, s, FIRST), self_dist_later=self_dist_contribution(r, t, s, LATER),
        distributor_first=distributor_contribution(r, t, d, FIRST), distributor_later=distributor_contribution(r, t, d, LATER),
        max_self_cost_first=SRP * (1 - r) * (1 - t - DED) - FREIGHT - FIRST - FLOOR)
    path = write_copy(r, t, s, d)
    args = [CLI, "run", path, "--seed", 1, "--json"]
    for n, v in CLOSEST.items():
        args += ["--decision", f"{n}={v}"]
    g = stats(sh(args, GRID / f"run-{k}.json"))
    # The CLI's formulas must equal the closed form in every cell.
    assert abs(g["sd_first"] - results["closed_form"][k]["self_dist_first"]) < 1e-9, k
    assert abs(g["dist_first"] - results["closed_form"][k]["distributor_first"]) < 1e-9, k
    results["grid"][k] = g

for name, cell in MAIN.items():
    k = key(*cell)
    path = GRID / f"{k}.8ball.yaml"
    opt = sh([CLI, "optimize", path, "--seed", 1, "--max-candidates", 600, "--json"], HERE / "work" / f"opt-{name}.json")
    cands = opt["candidates"]
    feasible = [c for c in cands if c["feasible"]]
    floor_ok = [c for c in cands if all(v == 0 for v in c["violations"][:-2])]  # violations = constraints, then 2 requirements
    entry = dict(cell=k, candidates=len(cands), feasible_count=len(feasible), floor_ok_count=len(floor_ok))
    if feasible:
        best, entry["point"] = max(feasible, key=lambda c: c["objectives"][0]), "feasible best"
    elif floor_ok:
        best, entry["point"] = max(floor_ok, key=lambda c: (c["requirements"][0], c["objectives"][0])), "closest"
    else:
        entry["point"] = "none: $0.90 retail floor fails, no candidate simulated"
        results["optimize"][name] = entry
        print(json.dumps(entry), flush=True)
        continue
    args = [CLI, "run", path, "--seed", 1, "--json"]
    for n, v in best["decisions"].items():
        args += ["--decision", f"{n}={round(v, 4)}"]
    entry.update(decisions=best["decisions"], optimizer_requirements=best["requirements"],
                 **stats(sh(args, HERE / "work" / f"run-{name}.json")))
    results["optimize"][name] = entry
    print(json.dumps(entry), flush=True)

(HERE / "work" / "results.json").write_text(json.dumps(results, indent=1))
