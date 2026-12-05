# /// script
# requires-python = ">=3.11"
# dependencies = ["scipy>=1.15", "numpy>=2.2"]
# ///
"""Oracle fixtures for the e18 distributions: Johnson SU, Gaussian kernel density, mixtures.

Run:  uv run --with scipy --with numpy python oracles/gen_dists_e18.py
Writes oracles/fixtures/dists_e18.json. Each case's `dist` uses 8ball model syntax.

- johnson_su: scipy.stats.johnsonsu(a=gamma, b=delta, loc=xi, scale=lambda).
- kde: scipy.stats.gaussian_kde. 8ball's numeric `bandwidth` is the kernel's standard deviation h,
  i.e. scipy's bw_method = h / std(data, ddof=1); `scott` and `silverman` are scipy's factors.
  gaussian_kde has no ppf: quantiles are brentq roots of integrate_box_1d.
- mixture: weighted sums of scipy pdfs/cdfs; quantiles are brentq roots of the mixture cdf.
- fits: Johnson SU maximum likelihood (scipy's fit), with the log-likelihood it reaches.
"""
import json
import math
from pathlib import Path

import numpy as np
import scipy
from scipy import optimize, stats

PS = [0.001, 0.01, 0.05, 0.25, 0.5, 0.75, 0.95, 0.99, 0.999]


def f(x):
    return float(x)


def root(cdf, p, lo, hi):
    while cdf(lo) > p:
        lo -= hi - lo
    while cdf(hi) < p:
        hi += hi - lo
    return optimize.brentq(lambda x: cdf(x) - p, lo, hi, xtol=1e-15, rtol=8.9e-16, maxiter=500)


def case(dist, pdf, cdf, ppf, xs, mean, var):
    return {
        "dist": dist,
        "discrete": False,
        "quantiles": [[p, f(ppf(p))] for p in PS],
        "points": [[f(x), f(pdf(x)), f(cdf(x))] for x in xs],
        "mean": f(mean),
        "variance": f(var),
    }


def johnson_su_cases():
    out = []
    for g, d, xi, lam in [(0.0, 1.0, 0.0, 1.0), (-1.2, 2.5, 10.0, 3.0), (0.8, 0.7, -5.0, 0.4)]:
        rv = stats.johnsonsu(g, d, loc=xi, scale=lam)
        xs = list(rv.ppf(PS)) + [xi - 3 * lam, xi, xi + 3 * lam]
        dist = {"type": "johnson_su", "gamma": g, "delta": d, "xi": xi, "lambda": lam}
        out.append(case(dist, rv.pdf, rv.cdf, rv.ppf, xs, rv.mean(), rv.var()))
    return out


def kde_cases(rng):
    out = []
    data_sets = [
        ("scott", np.round(rng.normal(10, 2, 40), 6)),
        ("silverman", np.round(np.concatenate([rng.normal(0, 1, 30), rng.normal(6, 0.5, 20)]), 6)),
        (0.7, np.round(rng.gamma(2.0, 3.0, 25), 6)),
    ]
    for bw, data in data_sets:
        sd = np.std(data, ddof=1)
        kde = stats.gaussian_kde(data, bw_method=bw if isinstance(bw, str) else bw / sd)
        h = math.sqrt(kde.covariance[0, 0])
        cdf = lambda x, kde=kde: kde.integrate_box_1d(-np.inf, x)
        pdf = lambda x, kde=kde: kde.evaluate([x])[0]
        lo, hi = data.min() - 10 * h, data.max() + 10 * h
        ppf = lambda p, cdf=cdf, lo=lo, hi=hi: root(cdf, p, lo, hi)
        xs = list(np.linspace(data.min() - 3 * h, data.max() + 3 * h, 9)) + [float(data[0])]
        dist = {"type": "kde", "values": [float(v) for v in data], "bandwidth": bw}
        c = case(dist, pdf, cdf, ppf, xs, data.mean(), np.var(data) + h * h)
        c["h"] = h
        out.append(c)
    return out


def mixture_cases():
    def lognormal(mean, sd):
        s2 = math.log1p((sd / mean) ** 2)
        return stats.lognorm(s=math.sqrt(s2), scale=math.exp(math.log(mean) - s2 / 2))

    specs = [
        ([2, 6], [({"type": "normal", "mean": 0, "sd": 1}, stats.norm(0, 1)),
                  ({"type": "lognormal", "mean": 5, "sd": 2}, lognormal(5, 2))]),
        ([0.5, 0.3, 0.2], [({"type": "normal", "mean": -3, "sd": 0.5}, stats.norm(-3, 0.5)),
                           ({"type": "student_t", "midpoint": 1, "scale": 2, "dof": 5}, stats.t(5, loc=1, scale=2)),
                           ({"type": "johnson_su", "gamma": -1.2, "delta": 2.5, "xi": 10, "lambda": 3},
                            stats.johnsonsu(-1.2, 2.5, loc=10, scale=3))]),
    ]
    out = []
    for weights, comps in specs:
        w = np.array(weights, float) / sum(weights)
        rvs = [rv for _, rv in comps]
        cdf = lambda x, rvs=rvs, w=w: sum(wi * rv.cdf(x) for wi, rv in zip(w, rvs))
        pdf = lambda x, rvs=rvs, w=w: sum(wi * rv.pdf(x) for wi, rv in zip(w, rvs))
        ppf = lambda p, cdf=cdf, rvs=rvs: root(cdf, p, min(rv.ppf(p) for rv in rvs), max(rv.ppf(p) for rv in rvs) + 1e-9)
        mean = sum(wi * rv.mean() for wi, rv in zip(w, rvs))
        var = sum(wi * (rv.var() + rv.mean() ** 2) for wi, rv in zip(w, rvs)) - mean ** 2
        xs = [ppf(p) for p in PS] + [0.0]
        dist = {"type": "mixture", "components": [{"weight": wt, "dist": d} for wt, (d, _) in zip(weights, comps)]}
        out.append(case(dist, pdf, cdf, ppf, xs, mean, var))
    return out


def fits(rng):
    out = []
    for g, d, xi, lam, n in [(-1.0, 1.5, 2.0, 1.5, 400), (0.5, 2.0, 50.0, 8.0, 300)]:
        data = np.round(stats.johnsonsu(g, d, loc=xi, scale=lam).rvs(n, random_state=rng), 6)
        a, b, loc, scale = stats.johnsonsu.fit(data)
        ll = float(np.sum(stats.johnsonsu(a, b, loc=loc, scale=scale).logpdf(data)))
        out.append({"family": "johnson_su", "data": [float(x) for x in data],
                    "params": {"gamma": a, "delta": b, "xi": loc, "lambda": scale}, "log_likelihood": ll})
    return out


def main():
    rng = np.random.default_rng(20261218)
    out = {
        "generator": "oracles/gen_dists_e18.py",
        "scipy": scipy.__version__,
        "numpy": np.__version__,
        "note": "points are [x, pdf, cdf]; quantiles are [p, ppf(p)]; kde cases carry the kernel sd h",
        "cases": johnson_su_cases() + kde_cases(rng) + mixture_cases(),
        "fits": fits(rng),
    }
    path = Path(__file__).parent / "fixtures" / "dists_e18.json"
    path.write_text(json.dumps(out, indent=1) + "\n")
    print(f"wrote {len(out['cases'])} cases and {len(out['fits'])} fits to {path}")


if __name__ == "__main__":
    main()
