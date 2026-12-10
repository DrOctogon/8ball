"""Print one line per scenario in runs/: optimizer decisions and 5,000-trial stats at the best point."""
import glob, json, os

def stat(run, name):
    o = next(o for o in run["outputs"] if o["name"] == name)
    c = o["certainty"]["certainty"] if o.get("certainty") else None  # P(x >= certainty.min)
    return o["summary"]["mean"], o["summary"]["median"], c

for opt in sorted(glob.glob("runs/*.opt.json")):
    sid = os.path.basename(opt)[: -len(".opt.json")]
    d = json.load(open(opt))
    feas = [c for c in d["candidates"] if c["feasible"]]
    if not feas:
        viol = min((c["violations"] for c in d["candidates"]), key=lambda v: sum(x or 0 for x in v))
        print(f"{sid}: INFEASIBLE warnings={d['warnings']} least-violation={viol}")
        sim = [c for c in d["candidates"] if c["requirements"][0] is not None]  # passed the per-can floors, so simulated
        ok = [c for c in sim if c["requirements"][1] >= 0.70]
        print(f"   simulated={len(sim)} of {len(d['candidates'])}")
        if sim:
            print("   best P(BE) any velocity:", max(sim, key=lambda c: c["requirements"][0]))
        if ok:
            print("   best P(BE) with P(vel>=1.5)>=70%:", max(ok, key=lambda c: c["requirements"][0]))
        continue
    print(f"{sid}: feasible candidates={len(feas)}")
    run_path = f"runs/{sid}.run.json"
    if os.path.exists(run_path):
        run = json.load(open(run_path))
        print("   applied:", open(f"runs/{sid}.opt.8ball.yaml").read().split("decisions:")[1].split("formulas:")[0].strip())
        for n in ["total_units", "dtc_total_units", "cumulative_profit_m18", "dtc_profit_m18", "dtc_ltv_to_cac", "retail_velocity"]:
            m, med, c = stat(run, n)
            print(f"   {n}: mean={m:,.2f} median={med:,.2f}" + (f" P(>=certainty.min)={c:.4f}" if c is not None else ""))
