# Print the optimize result of every grid run: best decisions, objective, requirement probabilities;
# for infeasible runs, the smallest violation of each constraint/requirement across candidates.
import json, glob
for f in sorted(glob.glob('grid/*.opt.json')):
    d = json.load(open(f)); c = d['candidates']
    b = c[d['best']] if d.get('best') is not None else None  # 'best' is a 0-based index, not an id
    if b and b['feasible']:
        dec = b['decisions']
        print(f"{f}: FEASIBLE #{b['id']} retail {dec['retail_srp']:.2f} dtc {dec['dtc_price_per_can']:.2f} amz {dec['amazon_price_per_can']:.2f} "
              f"cans {b['objectives'][0]:,.0f} P(be) {b['requirements'][0]:.3f} P(vel) {b['requirements'][1]:.3f} trials {b['trials']}")
    else:
        n = len(d['candidates'][0]['violations'])
        mins = [min((x['violations'][i] for x in d['candidates'] if x['violations'][i] is not None), default=None) for i in range(n)]
        print(f"{f}: INFEASIBLE ({len(c)} candidates, best={d.get('best')}) min violation per constraint/requirement: {mins}")

# Infeasible runs: best P(break-even) and best P(velocity) each reached separately among candidates
# that pass every per-can floor (requirements are only simulated for those), plus the SRP at best velocity.
print("\nbest-seen requirement values among candidates passing the per-can floors:")
for f in sorted(glob.glob('grid/*.opt.json')):
    ok = [x for x in json.load(open(f))['candidates'] if x['requirements'][0] is not None]
    if not ok: print(f"{f}: no candidate passes the per-can floors"); continue
    be = max(ok, key=lambda x: x['requirements'][0]); ve = max(ok, key=lambda x: x['requirements'][1])
    print(f"{f}: max P(be) {be['requirements'][0]:.3f} at {be['decisions']} [{be['trials']} trials]; "
          f"max P(vel) {ve['requirements'][1]:.3f} at retail {ve['decisions']['retail_srp']:.2f} [{ve['trials']} trials]")

# Joint points for the scenario table. Floor kept: best P(break-even) among candidates at the lowest
# grid SRP that meets the floor (velocity is as high as the floor allows there). Floor dropped: best
# P(break-even) among candidates that keep P(velocity) >= 0.70. 
print("\njoint points:")
for f in sorted(glob.glob('grid/*.opt.json')):
    ok = [x for x in json.load(open(f))['candidates'] if x['requirements'][0] is not None]
    best_trials = {}  # same decisions simulated twice (1,000 then 5,000 trials): keep the 5,000-trial result
    for x in ok:
        k = tuple(sorted(x['decisions'].items()))
        if k not in best_trials or x['trials'] > best_trials[k]['trials']: best_trials[k] = x
    ok = list(best_trials.values())
    if not ok: print(f"{f}: no candidate passes the per-can floors"); continue
    if 'flooryes' in f:
        lo = min(x['decisions']['retail_srp'] for x in ok)
        pool = [x for x in ok if abs(x['decisions']['retail_srp'] - lo) < 1e-9]
    else:
        pool = [x for x in ok if x['requirements'][1] >= 0.70]
    x = max(pool, key=lambda x: x['requirements'][0])
    d = x['decisions']
    print(f"{f}: #{x['id']} retail {d['retail_srp']:.2f} dtc {d['dtc_price_per_can']:.2f} amz {d['amazon_price_per_can']:.2f} "
          f"cans {x['objectives'][0]:,.0f} P(be) {x['requirements'][0]:.3f} P(vel) {x['requirements'][1]:.3f} [{x['trials']} trials]")
