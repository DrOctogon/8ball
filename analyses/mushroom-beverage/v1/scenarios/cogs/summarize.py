# Reads grid/*.opt.json and prints one row per (COGS, budget) cell.
import json
for c in ['0.80','0.90','0.94','0.95','1.00','1.10','1.20','1.30','1.50']:
    for b in ['0','50000','100000','250000']:
        d = json.load(open(f'grid/c{c}_b{b}.opt.json'))
        i = d.get('best'); x = d['candidates'][i] if i is not None else None
        if x and x['feasible']:
            p = x['decisions']
            print(c, b, 'FEAS', f"{p['retail_srp']:.2f}/{p['dtc_price_per_can']:.2f}/{p['amazon_price_per_can']:.2f}",
                  round(x['objectives'][0]), x['requirements'], x['trials'])
        else:
            print(c, b, 'INFEASIBLE', 'best=', i, x and x['violations'])
