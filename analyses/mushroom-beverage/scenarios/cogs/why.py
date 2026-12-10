# For each infeasible cell: did any candidate pass the 3 per-can floors, and the best chance-constraint values among those.
import json, glob, sys
for f in sorted(glob.glob('grid/*.opt.json')):
    d = json.load(open(f)); cs = d['candidates']
    if d.get('best') is not None and cs[d['best']]['feasible']: continue
    ok = [x for x in cs if all(v == 0 for v in x['violations'][:3])]
    mins = [min(x['violations'][k] for x in cs) for k in range(3)]
    s = f"{f}: n={len(cs)} pass_floors={len(ok)} min_floor_viol={[round(m,4) for m in mins]}"
    if ok:
        s += f" maxP(BE)={max(x['requirements'][0] for x in ok)} maxP(vel)={max(x['requirements'][1] for x in ok)}"
        both = [x for x in ok if x['requirements'][1] >= 0.7]
        s += f" maxP(BE | vel>=0.7)={max((x['requirements'][0] for x in both), default=None)}"
        s += f" maxP(vel | BE>=0.7)={max((x['requirements'][1] for x in ok if x['requirements'][0]>=0.7), default=None)}"
    print(s)
