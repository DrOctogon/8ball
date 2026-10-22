# /// script
# requires-python = ">=3.11,<3.14"
# dependencies = ["scipy>=1.15", "numpy>=2.2"]
# ///
"""Generate distribution oracle fixtures from SciPy.

Run:  uv run oracles/gen_distributions.py
Writes oracles/fixtures/distributions.json. Each case's `dist` uses the exact
8ball model syntax, so the fixture also pins 8ball's parameter conventions.
"""
import json
import math
from pathlib import Path

import numpy as np
import scipy
from scipy import stats

PS = [0.001, 0.01, 0.05, 0.25, 0.5, 0.75, 0.95, 0.99, 0.999]


def lognormal(mean, sd):
    # 8ball/Crystal Ball parameterize lognormal by arithmetic mean and sd.
    s2 = math.log1p((sd / mean) ** 2)
    return stats.lognorm(s=math.sqrt(s2), scale=math.exp(math.log(mean) - s2 / 2))


def pert(lo, mode, hi):
    a = 1 + 4 * (mode - lo) / (hi - lo)
    b = 1 + 4 * (hi - mode) / (hi - lo)
    return stats.beta(a, b, loc=lo, scale=hi - lo)


CASES = [
    ({"type": "normal", "mean": 15000, "sd": 1000}, stats.norm(15000, 1000)),
    ({"type": "triangular", "min": 450, "mode": 500, "max": 600},
     stats.triang(c=0.5 / 1.5, loc=450, scale=150)),
    ({"type": "uniform", "min": -2, "max": 5}, stats.uniform(-2, 7)),
    ({"type": "lognormal", "mean": 4.5, "sd": 0.6}, lognormal(4.5, 0.6)),
    ({"type": "beta", "alpha": 2, "beta": 5, "min": 10, "max": 20}, stats.beta(2, 5, loc=10, scale=10)),
    ({"type": "beta_pert", "min": 0.05, "mode": 0.1, "max": 0.2}, pert(0.05, 0.1, 0.2)),
    ({"type": "gamma", "shape": 2.5, "scale": 3, "location": 1}, stats.gamma(2.5, loc=1, scale=3)),
    ({"type": "weibull", "shape": 1.7, "scale": 10, "location": 0}, stats.weibull_min(1.7, loc=0, scale=10)),
    ({"type": "exponential", "rate": 0.25}, stats.expon(scale=4)),
    ({"type": "logistic", "mean": 3, "scale": 0.5}, stats.logistic(3, 0.5)),
    ({"type": "student_t", "midpoint": 1, "scale": 2, "dof": 5}, stats.t(5, loc=1, scale=2)),
    ({"type": "pareto", "location": 1, "shape": 3}, stats.pareto(3, scale=1)),
    ({"type": "max_extreme", "mode": 10, "scale": 2}, stats.gumbel_r(10, 2)),
    ({"type": "min_extreme", "mode": 10, "scale": 2}, stats.gumbel_l(10, 2)),
    ({"type": "binomial", "p": 0.3, "trials": 20}, stats.binom(20, 0.3)),
    ({"type": "poisson", "rate": 3}, stats.poisson(3)),
    # Convention: trials until (and including) the first success; support 1, 2, ...
    ({"type": "geometric", "p": 0.2}, stats.geom(0.2)),
    # scipy hypergeom(M=population, n=successes, N=draws)
    ({"type": "hypergeometric", "successes": 15, "draws": 10, "population": 50}, stats.hypergeom(50, 15, 10)),
    # Convention: trials until the r-th success; support r, r+1, ... (scipy counts failures → shift)
    ({"type": "negative_binomial", "p": 0.4, "successes": 3}, stats.nbinom(3, 0.4, loc=3)),
    ({"type": "uniform_discrete", "min": 30, "max": 40}, stats.randint(30, 41)),
    ({"type": "yes_no", "p": 0.7}, stats.bernoulli(0.7)),
]


def f(x):
    x = float(x)
    return x if math.isfinite(x) else None


def case(dist, rv):
    discrete = hasattr(rv.dist, "pmf")
    xs = sorted({float(v) for v in rv.ppf(PS)})
    density = rv.pmf if discrete else rv.pdf
    return {
        "dist": dist,
        "discrete": discrete,
        "mean": f(rv.mean()),
        "variance": f(rv.var()),
        "quantiles": [[p, f(q)] for p, q in zip(PS, rv.ppf(PS))],
        "points": [[x, f(density(x)), f(rv.cdf(x))] for x in xs],
    }


def main():
    out = {
        "generator": "oracles/gen_distributions.py",
        "scipy": scipy.__version__,
        "numpy": np.__version__,
        "note": "points are [x, pdf_or_pmf, cdf]; quantiles are [p, ppf(p)]",
        "cases": [case(d, rv) for d, rv in CASES],
    }
    path = Path(__file__).parent / "fixtures" / "distributions.json"
    path.write_text(json.dumps(out, indent=1) + "\n")
    print(f"wrote {len(out['cases'])} cases to {path}")


if __name__ == "__main__":
    main()
