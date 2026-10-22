# /// script
# requires-python = ">=3.11"
# dependencies = ["scipy>=1.15", "numpy>=2.2"]
# ///
"""Generate distribution-fitting oracle fixtures (MLE parameters and KS statistics) from SciPy.

Run:  uv run oracles/gen_fits.py   → oracles/fixtures/fits.json
"""
import json
from pathlib import Path

import numpy as np
import scipy
from scipy import stats

rng = np.random.default_rng(20261022)
cases = []


def add(family, data, rv, params):
    data = [float(x) for x in data]
    ks = stats.kstest(data, rv.cdf).statistic
    cases.append({"family": family, "data": data, "params": params, "ks": float(ks)})


d = rng.normal(16, 4, 100)
mu, sd = stats.norm.fit(d)
add("normal", d, stats.norm(mu, sd), {"mean": mu, "sd": sd})

d = rng.lognormal(1.5, 0.4, 200)
s, _, scale = stats.lognorm.fit(d, floc=0)
rv = stats.lognorm(s, scale=scale)
add("lognormal", d, rv, {"mean": float(rv.mean()), "sd": float(rv.std())})

d = rng.gamma(2.5, 3.0, 300)
k, _, th = stats.gamma.fit(d, floc=0)
add("gamma", d, stats.gamma(k, scale=th), {"shape": k, "scale": th})

d = rng.weibull(1.7, 300) * 10
c, _, sc = stats.weibull_min.fit(d, floc=0)
add("weibull", d, stats.weibull_min(c, scale=sc), {"shape": c, "scale": sc})

d = rng.exponential(4.0, 150)
_, sc = stats.expon.fit(d, floc=0)
add("exponential", d, stats.expon(scale=sc), {"rate": 1 / sc})

d = rng.poisson(3.0, 200)
add("poisson", d, stats.poisson(d.mean()), {"rate": float(d.mean())})

out = {"generator": "oracles/gen_fits.py", "scipy": scipy.__version__, "cases": cases}
p = Path(__file__).parent / "fixtures" / "fits.json"
p.write_text(json.dumps(out) + "\n")
print(f"wrote {len(cases)} cases to {p}")
