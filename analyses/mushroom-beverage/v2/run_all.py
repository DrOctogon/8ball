"""Write the optimize variants into work/, run every optimize (CMA-ES default, 600 candidates, seed 1),
and re-run each formulation's best point (feasible best, else closest = highest P(profit > 0) among
candidates that meet every floor constraint) at the model's 5,000 trials.
Usage: python3 run_all.py   (prints every command it runs; JSON lands in work/)."""
import json, subprocess
from pathlib import Path

CLI = "/Users/tylerkrebs/workspace/8ball/target/release/8ball"
HERE = Path(__file__).parent
WORK = HERE / "work"
WORK.mkdir(exist_ok=True)

STRICT = """  # STRICT: every channel floor at the $1.30 first-run COGS (all channels sell first-run cans).
  constraints:
    - retail_srp * (1 - retailer_margin) * (1 - trade_spend - deductions_rate) - freight_per_can - self_dist_cost_planned - first_run_cogs >= 0.25
    - retail_srp * (1 - retailer_margin) * (1 - distributor_margin) * (1 - trade_spend - deductions_rate) - freight_per_can - first_run_cogs >= 0.25
    - dtc_price_per_can * (1 - payment_rate) - (payment_fixed_per_order + dtc_packaging_per_order + dtc_ship_planned) / pack_size - first_run_cogs >= 0.25
    - amazon_price_per_can * (1 - amazon_referral_rate - amazon_tacos) - fba_fee_per_pack / pack_size - first_run_cogs >= 0.25
"""
BASE_RETAIL_FLOOR = "    - retail_srp * (1 - retailer_margin) * (1 - distributor_margin) * (1 - trade_spend - deductions_rate) - freight_per_can - later_run_cogs >= 0.25\n"


def variant(src, name, edits):
    text = (HERE / src).read_text()
    for old, new in edits:
        assert text.count(old) == 1, (name, old)
        text = text.replace(old, new)
    path = WORK / f"{name}.8ball.yaml"
    path.write_text(text)
    return path


def replace_constraints(src):
    text = (HERE / src).read_text()
    start = text.index("  # FIRST-RUN-EXCEPTED")
    end = text.index("  requirements:")
    return text[start:end]


def sh(args, out=None):
    print("$", " ".join(str(a) for a in args) + (f" > {out}" if out else ""), flush=True)
    res = subprocess.run([str(a) for a in args], capture_output=True, text=True)
    # optimize exits 1 when no candidate is feasible but still prints the full JSON.
    if res.returncode not in (0, 1) or not res.stdout:
        raise SystemExit(res.stderr)
    if out:
        Path(out).write_text(res.stdout)
    return res.stdout


plan_constraints = replace_constraints("plan.8ball.yaml")
models = {
    "strict-0": variant("plan.8ball.yaml", "plan-strict", [(plan_constraints, STRICT)]),
    # Information only: strict with the two fixed retail checks dropped (DTC/Amazon floors at $1.30).
    "strict-0-dtc-amazon-only": variant("plan.8ball.yaml", "plan-strict-dtc-amazon-only", [(plan_constraints, "\n".join(STRICT.splitlines()[:2] + STRICT.splitlines()[4:]) + "\n")]),
    "excepted-0": HERE / "plan.8ball.yaml",
    "excepted-25k": variant("plan.8ball.yaml", "plan-budget25k", [("  launch_budget: 0 ", "  launch_budget: 25000 ")]),
    "excepted-50k": variant("plan.8ball.yaml", "plan-budget50k", [("  launch_budget: 0 ", "  launch_budget: 50000 ")]),
    "base": HERE / "base.8ball.yaml",
    # Information only: base with its failing retail floor dropped, to see what the route would earn.
    "base-retail-floor-waived": variant("base.8ball.yaml", "base-retail-floor-waived", [(BASE_RETAIL_FLOOR, "")]),
}

results = {}
for key, path in models.items():
    out = WORK / f"opt-{key}.json"
    sh([CLI, "optimize", path, "--seed", 1, "--max-candidates", 600, "--json"], out)
    cands = json.loads(out.read_text())["candidates"]
    n_constraints = len(cands[0]["violations"]) - 2  # violations = constraints then the 2 requirements
    feasible = [c for c in cands if c["feasible"]]
    floor_ok = [c for c in cands if all(v == 0 for v in c["violations"][:n_constraints])]
    if feasible:
        best, kind = max(feasible, key=lambda c: c["objectives"][0]), "feasible best"
    elif floor_ok:
        best, kind = max(floor_ok, key=lambda c: (c["requirements"][0], c["objectives"][0])), "closest (max P(profit>0) meeting floors)"
    else:
        results[key] = dict(model=str(path.relative_to(HERE)), feasible_count=0, floor_ok_count=0, candidates=len(cands),
                            point="none: no candidate meets the floor constraints (none simulated)")
        print(json.dumps(results[key]), flush=True)
        continue
    args = [CLI, "run", path, "--seed", 1, "--json"]
    for k, v in best["decisions"].items():
        args += ["--decision", f"{k}={round(v, 4)}"]
    run_out = WORK / f"run-{key}.json"
    sh(args, run_out)
    results[key] = dict(model=str(path.relative_to(HERE)), feasible_count=len(feasible), floor_ok_count=len(floor_ok),
                        candidates=len(cands), point=kind, decisions=best["decisions"],
                        optimizer_requirements=best["requirements"], run_json=str(run_out.relative_to(HERE)))
    print(json.dumps(results[key]), flush=True)

(WORK / "results.json").write_text(json.dumps(results, indent=1))

# No formulation is feasible, so --apply writes nothing: plan-closest.8ball.yaml carries the $0
# excepted closest point instead (the scenario agents copy it when plan-optimized does not exist).
assert results["excepted-0"]["feasible_count"] == 0
closest = {k: round(v, 4) for k, v in results["excepted-0"]["decisions"].items()}
text = (HERE / "plan.8ball.yaml").read_text()
text = text.replace("dtc_price_per_can: { type: continuous, min: 2.50, max: 5.00, step: 0.10, initial: 5.00 }",
                    f"dtc_price_per_can: {{ type: continuous, min: 2.50, max: 5.00, step: 0.10, initial: {closest['dtc_price_per_can']:.2f} }}")
text = text.replace("amazon_price_per_can: { type: continuous, min: 2.50, max: 5.00, step: 0.10, initial: 4.50 }",
                    f"amazon_price_per_can: {{ type: continuous, min: 2.50, max: 5.00, step: 0.10, initial: {closest['amazon_price_per_can']:.2f} }}")
text = text.replace("dtc_acquisition_per_month: { type: continuous, min: 0, max: 20000, step: 500, initial: 0 }",
                    f"dtc_acquisition_per_month: {{ type: continuous, min: 0, max: 20000, step: 500, initial: {closest['dtc_acquisition_per_month']:.0f} }}")
header = ("# INFEASIBLE: CLOSEST POINT, NOT AN OPTIMIZED PLAN. No candidate of `8ball optimize plan.8ball.yaml --seed 1\n"
          "# --max-candidates 600` meets P(profit at m18 > 0) >= 70%. These decisions are the candidate with the\n"
          "# highest P(profit > 0) among those meeting every floor (written by run_all.py):\n"
          f"# Amazon ${closest['amazon_price_per_can']:.2f}/can, $" f"{closest['dtc_acquisition_per_month']:.0f}/month DTC ads, DTC ${closest['dtc_price_per_can']:.2f}/can\n"
          "# (DTC is dormant with no ad spend, so its price is not determined by the search).\n")
assert text.count("initial:") == 3 and f"initial: {closest['amazon_price_per_can']:.2f}" in text
(HERE / "plan-closest.8ball.yaml").write_text(header + text)
print("wrote plan-closest.8ball.yaml", closest)
