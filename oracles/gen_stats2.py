# /// script
# requires-python = ">=3.11"
# dependencies = ["scipy>=1.15", "numpy>=2.2", "statsmodels>=0.14", "pandas>=2.2"]
# ///
"""Statistics follow-up oracle fixtures (e17): post-hoc comparisons, one-sided tests, OLS and
logistic regression.

- Studentized range: `scipy.stats.studentized_range` sf (scipy computes 1 − cdf by `nquad`
  with epsabs 1e-11) and ppf (generic root find of the cdf).
- Tukey HSD: `scipy.stats.tukey_hsd` (equal variances), 95% `confidence_interval()`.
  Pairs are (i, j) with i < j in group order; the difference is mean_i − mean_j.
- Dunn: written here from scikit-posthocs' `posthoc_dunn` formula (mean-rank difference over
  sqrt((N(N+1)/12 − Σ(t³ − t)/(12(N − 1)))(1/n_i + 1/n_j)), two-sided normal p), adjusted by
  `statsmodels.stats.multitest.multipletests` (holm, bonferroni). z is signed (i − j).
- One-sided tests: scipy's `alternative="less"|"greater"` on the same data as gen_stats.py's
  kinds (method="auto"; the expected method is recorded and checked).
- OLS: `statsmodels.OLS` on a design built here: an `Intercept` column, numeric columns, and
  treatment dummies `col[T.level]` for every level but the reference (default: the first in
  sorted order, as patsy). Residual checks: `scipy.stats.shapiro` on the residuals and
  `statsmodels het_breuschpagan` (robust=True, Koenker's n·R²).
- Logit: `statsmodels.Logit(...).fit(method="newton", tol=1e-12, maxiter=100)` on the same
  kind of design; McFadden pseudo-R² is `prsquared`, the LR test `llr`/`llr_pvalue`.

Run:  uv run --with scipy --with statsmodels --with numpy --with pandas python oracles/gen_stats2.py
      → oracles/fixtures/stats2.json
"""
import json
from pathlib import Path

import numpy as np
import scipy
import statsmodels
import statsmodels.api as sm
from scipy import stats
from statsmodels.stats.diagnostic import het_breuschpagan
from statsmodels.stats.multitest import multipletests

rng = np.random.default_rng(20261206)


def f(v):
    return float(v)


S = {
    "g1": rng.normal(10, 2, 10),
    "g2": rng.normal(12.5, 2, 10),
    "g3": rng.normal(10.8, 2, 10),
    "u1": rng.normal(5, 1, 8),
    "u2": rng.normal(6.4, 1.2, 13),
    "u3": rng.normal(5.2, 0.9, 11),
    "u4": rng.normal(4.1, 1.1, 6),
    "n1": rng.normal(0, 1, 12),
    "n2": rng.normal(0.1, 1, 9),
    "k1": np.round(rng.normal(3, 1, 14)),
    "k2": np.round(rng.normal(4.2, 1, 11)),
    "k3": np.round(rng.normal(2.9, 1, 16)),
    "k4": np.round(rng.normal(3.4, 1, 9)),
    "a30": rng.normal(10, 2, 30),
    "b25": rng.normal(11.2, 3.1, 25),
    "s6": rng.normal(0, 1, 6),
    "s7": rng.normal(0.9, 1, 7),
    "tie12": rng.integers(0, 6, 12).astype(float),
    "tie15": rng.integers(1, 7, 15).astype(float),
    "pre20": rng.normal(50, 8, 20),
    "w60a": rng.normal(0, 1, 60),
    "w60b": rng.normal(0.3, 1, 60),
    "x40": rng.normal(0, 1, 40),
    "x15": rng.normal(0, 1, 15),
    "xt25": np.round(rng.normal(0, 2, 25)),
}
S["post20"] = S["pre20"] + rng.normal(2, 3, 20)
S["y40"] = 0.5 * S["x40"] + rng.normal(0, 1, 40)
S["y15"] = -0.4 * S["x15"] + rng.normal(0, 1, 15)
S["yt25"] = np.round(S["xt25"] + rng.normal(0, 2, 25))
S["p10a"] = np.array([3, 5, 2, 8, 6, 4, 7, 5, 9, 4], float)
S["p10b"] = np.array([4, 5, 1, 6, 6, 2, 5, 4, 6, 3], float)

# ---------- studentized range

srange = []
for k in (2, 3, 5, 10):
    for df in (3, 10, 30, 120):
        for q in (0.5, 2.0, 3.5, 5.0, 8.0):
            srange.append({"q": q, "k": k, "df": df, "sf": f(stats.studentized_range.sf(q, k, df))})
        for p in (0.95, 0.99):
            srange.append({"p": p, "k": k, "df": df, "ppf": f(stats.studentized_range.ppf(p, k, df))})

# ---------- post-hoc

posthoc = []
for gs in (("g1", "g2", "g3"), ("u1", "u2", "u3", "u4"), ("n1", "n2")):
    data = [S[g] for g in gs]
    r = stats.tukey_hsd(*data)
    ci = r.confidence_interval(0.95)
    pairs = [{"i": i, "j": j, "difference": f(r.statistic[i, j]), "p_value": f(r.pvalue[i, j]),
              "ci_low": f(ci.low[i, j]), "ci_high": f(ci.high[i, j])}
             for i in range(len(gs)) for j in range(i + 1, len(gs))]
    posthoc.append({"kind": "tukey", "groups": list(gs), "pairs": pairs})


def dunn(data, adjust):
    allv = np.concatenate(data)
    n = len(allv)
    ranks = stats.rankdata(allv)
    bounds = np.cumsum([0] + [len(g) for g in data])
    mean_ranks = [ranks[bounds[i]:bounds[i + 1]].mean() for i in range(len(data))]
    _, counts = np.unique(allv, return_counts=True)
    ties = np.sum(counts ** 3 - counts) / (12 * (n - 1))
    pairs = []
    for i in range(len(data)):
        for j in range(i + 1, len(data)):
            se = np.sqrt((n * (n + 1) / 12 - ties) * (1 / len(data[i]) + 1 / len(data[j])))
            z = (mean_ranks[i] - mean_ranks[j]) / se
            pairs.append({"i": i, "j": j, "difference": f(mean_ranks[i] - mean_ranks[j]), "z": f(z),
                          "p_unadjusted": f(2 * stats.norm.sf(abs(z)))})
    adj = multipletests([p["p_unadjusted"] for p in pairs], method=adjust)[1]
    for p, a in zip(pairs, adj):
        p["p_value"] = f(a)
    return pairs


for gs in (("k1", "k2", "k3", "k4"), ("u1", "u2", "u3", "u4"), ("g1", "g2", "g3")):
    for adjust in ("holm", "bonferroni"):
        posthoc.append({"kind": "dunn", "groups": list(gs), "p_adjust": adjust,
                        "pairs": dunn([S[g] for g in gs], adjust)})

# ---------- one-sided tests

one_sided = []
for alt in ("less", "greater"):
    for x, y in (("a30", "b25"), ("s6", "s7")):
        for equal_var in (False, True):
            r = stats.ttest_ind(S[x], S[y], equal_var=equal_var, alternative=alt)
            one_sided.append({"kind": "t", "x": x, "y": y, "equal_var": equal_var, "alternative": alt,
                              "statistic": f(r.statistic), "p_value": f(r.pvalue)})
    r = stats.ttest_rel(S["pre20"], S["post20"], alternative=alt)
    one_sided.append({"kind": "paired_t", "x": "pre20", "y": "post20", "alternative": alt,
                      "statistic": f(r.statistic), "p_value": f(r.pvalue)})
    r = stats.ttest_1samp(S["a30"], 10.5, alternative=alt)
    one_sided.append({"kind": "one_sample_t", "x": "a30", "mu": 10.5, "alternative": alt,
                      "statistic": f(r.statistic), "p_value": f(r.pvalue)})
    for x, y, method in (("a30", "b25", "asymptotic"), ("s6", "s7", "exact"), ("s7", "s6", "exact"),
                         ("tie12", "tie15", "asymptotic")):
        r = stats.mannwhitneyu(S[x], S[y], alternative=alt)
        assert r.pvalue == stats.mannwhitneyu(S[x], S[y], alternative=alt, method=method).pvalue
        one_sided.append({"kind": "mann_whitney", "x": x, "y": y, "alternative": alt, "method": method,
                          "statistic": f(r.statistic), "p_value": f(r.pvalue)})
    for x, y, method in (("pre20", "post20", "exact"), ("w60a", "w60b", "asymptotic"),
                         ("p10a", "p10b", "permutation"), ("post20", "pre20", "exact")):
        d = S[x] - S[y]
        r = stats.wilcoxon(d, alternative=alt)
        m = stats.PermutationMethod() if method == "permutation" else method
        assert r.pvalue == stats.wilcoxon(d, alternative=alt, method=m).pvalue, (x, y)
        one_sided.append({"kind": "wilcoxon", "x": x, "y": y, "alternative": alt, "method": method,
                          "statistic": f(r.statistic), "p_value": f(r.pvalue)})
    for x, y in (("x40", "y40"), ("x15", "y15"), ("xt25", "yt25")):
        r = stats.pearsonr(S[x], S[y], alternative=alt)
        one_sided.append({"kind": "pearson", "x": x, "y": y, "alternative": alt,
                          "statistic": f(r.statistic), "p_value": f(r.pvalue)})
        r = stats.spearmanr(S[x], S[y], alternative=alt)
        one_sided.append({"kind": "spearman", "x": x, "y": y, "alternative": alt,
                          "statistic": f(r.statistic), "p_value": f(r.pvalue)})
        r = stats.kendalltau(S[x], S[y], alternative=alt)
        n = len(S[x])
        ties = len(np.unique(S[x])) < n or len(np.unique(S[y])) < n
        method = "asymptotic" if ties or n > 33 else "exact"
        assert r.pvalue == stats.kendalltau(S[x], S[y], alternative=alt, method=method).pvalue
        one_sided.append({"kind": "kendall", "x": x, "y": y, "alternative": alt, "method": method,
                          "statistic": f(r.statistic), "p_value": f(r.pvalue)})

# ---------- regression data

n = 48
reg = {
    "x1": rng.normal(5, 2, n),
    "x2": rng.uniform(0, 10, n),
    "region": rng.choice(["north", "east", "west"], n).tolist(),
}
effect = {"east": 0.0, "north": 1.4, "west": -0.9}
reg["y"] = (2 + 1.5 * reg["x1"] - 0.8 * reg["x2"] + np.array([effect[r] for r in reg["region"]])
            + rng.normal(0, 1.5, n))

m = 160
logit_data = {
    "x1": rng.normal(0, 1, m),
    "x2": rng.normal(2, 1.5, m),
    "plan": rng.choice(["basic", "plus", "pro"], m).tolist(),
}
plan_effect = {"basic": 0.0, "plus": 0.6, "pro": -0.8}
eta = (-0.4 + 1.1 * logit_data["x1"] - 0.5 * logit_data["x2"]
       + np.array([plan_effect[p] for p in logit_data["plan"]]))
logit_data["churn"] = (rng.uniform(0, 1, m) < 1 / (1 + np.exp(-eta))).astype(float)


def design(data, x, reference):
    cols, names = [np.ones(len(data[x[0]]))], ["Intercept"]
    for c in x:
        v = data[c]
        if isinstance(v, list):
            levels = sorted(set(v))
            ref = reference.get(c, levels[0])
            for lv in levels:
                if lv != ref:
                    cols.append(np.array([1.0 if s == lv else 0.0 for s in v]))
                    names.append(f"{c}[T.{lv}]")
        else:
            cols.append(np.asarray(v, float))
            names.append(c)
    return np.column_stack(cols), names


def coef_table(res, names):
    ci = res.conf_int(0.05)
    return [{"term": t, "estimate": f(res.params[i]), "std_error": f(res.bse[i]),
             "statistic": f(res.tvalues[i]), "p_value": f(res.pvalues[i]),
             "ci_low": f(ci[i][0]), "ci_high": f(ci[i][1])} for i, t in enumerate(names)]


ols = []
for x, reference in ((["x1", "x2", "region"], {}), (["x1", "x2", "region"], {"region": "west"}), (["x1"], {})):
    X, names = design(reg, x, reference)
    res = sm.OLS(reg["y"], X).fit()
    sw = stats.shapiro(res.resid)
    bp = het_breuschpagan(res.resid, X)
    ols.append({"x": x, "reference": reference, "coefficients": coef_table(res, names), "n": int(res.nobs),
                "r2": f(res.rsquared), "adj_r2": f(res.rsquared_adj), "f": f(res.fvalue),
                "f_p_value": f(res.f_pvalue), "df_model": f(res.df_model), "df_resid": f(res.df_resid),
                "sigma": f(np.sqrt(res.scale)), "shapiro": [f(sw.statistic), f(sw.pvalue)],
                "breusch_pagan": [f(bp[0]), f(bp[1])]})

logit = []
for x, reference in ((["x1", "x2", "plan"], {}), (["x1"], {}), (["x2", "plan"], {"plan": "pro"})):
    X, names = design(logit_data, x, reference)
    res = sm.Logit(logit_data["churn"], X).fit(method="newton", tol=1e-12, maxiter=100, disp=0)
    assert res.mle_retvals["converged"]
    logit.append({"x": x, "reference": reference, "coefficients": coef_table(res, names), "n": int(res.nobs),
                  "odds_ratios": [f(v) for v in np.exp(res.params)], "log_likelihood": f(res.llf),
                  "ll_null": f(res.llnull), "pseudo_r2": f(res.prsquared), "lr": f(res.llr),
                  "lr_p_value": f(res.llr_pvalue)})

out = Path(__file__).parent / "fixtures" / "stats2.json"
out.write_text(json.dumps({
    "generator": f"scipy {scipy.__version__}, statsmodels {statsmodels.__version__}, numpy {np.__version__}",
    "samples": {k: v.tolist() for k, v in S.items()},
    "studentized_range": srange,
    "posthoc": posthoc,
    "one_sided": one_sided,
    "regression_data": {k: (v if isinstance(v, list) else v.tolist()) for k, v in reg.items()},
    "ols": ols,
    "logit_data": {k: (v if isinstance(v, list) else v.tolist()) for k, v in logit_data.items()},
    "logit": logit,
}, indent=1) + "\n")
print(f"{len(srange)} studentized range, {len(posthoc)} post-hoc, {len(one_sided)} one-sided, "
      f"{len(ols)} OLS, {len(logit)} logit → {out}")
