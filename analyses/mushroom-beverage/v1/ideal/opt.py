#!/usr/bin/env python3
"""Optimize a variant of a model (CMA-ES default, <= 600 candidates, seed 1) and summarize.

usage: opt.py MODEL TAG [edit ...]   edit = name=value (input/decision initial, as probe.py)
                                     or  sub:OLD=>NEW (literal text replacement, must match once)
Writes work/TAG.8ball.yaml and work/TAG.opt.json; prints feasibility, the best feasible point
(5,000-trial refined) or the closest point (best P(profit>0) among P(velocity)>=0.70).
"""
import json, os, subprocess, sys
from probe import B, HERE, variant


def make(model, tag, edits):
    s = open(model).read()
    sets = {}
    for e in edits:
        if e.startswith("sub:"):
            old, new = e[4:].split("=>", 1)
            assert s.count(old) == 1, f"sub must match once: {old!r}"
            s = s.replace(old, new)
        else:
            k, v = e.split("=", 1)
            sets[k] = v
    path = os.path.join(HERE, "work", tag + ".8ball.yaml")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w").write(s)
    if sets:
        v = variant(path, sets)
        open(path, "w").write(v)
    return path


def optimize(path, apply=None):
    cmd = [B, "optimize", path, "--seed", "1", "--max-candidates", "600", "--json"]
    if apply:
        cmd += ["--apply", apply]
    out = subprocess.run(cmd, capture_output=True, text=True)
    jpath = path.replace(".8ball.yaml", ".opt.json")
    open(jpath, "w").write(out.stdout)
    d = json.loads(out.stdout)
    c = d["candidates"]
    feas = [x for x in c if x["feasible"]]
    if feas:
        best = max(feas, key=lambda x: (x["trials"], x["objectives"][0]))
        return True, best, d
    sim = [x for x in c if x["requirements"][0] is not None and x["requirements"][1] >= 0.70]
    best = max(sim, key=lambda x: (x["requirements"][0], x["objectives"][0])) if sim else None
    return False, best, d


if __name__ == "__main__":
    model, tag, *edits = sys.argv[1:]
    path = make(model, tag, edits)
    ok, best, d = optimize(path)
    print(path, "FEASIBLE" if ok else "INFEASIBLE", d["warnings"])
    if best:
        print(json.dumps({k: best[k] for k in ("decisions", "objectives", "requirements", "trials")}))
