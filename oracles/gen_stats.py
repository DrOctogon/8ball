# /// script
# requires-python = ">=3.11"
# dependencies = ["scipy>=1.15", "numpy>=2.2"]
# ///
"""Inferential-statistics oracle fixtures from SciPy (two-sided tests, SciPy defaults).

Methods are SciPy's `method="auto"` choices; each case records the method and the script
checks that the explicit method reproduces the auto p-value:
- Mann-Whitney U: exact when there are no ties and either sample has ≤ 8 values, else
  normal approximation with tie correction and continuity correction.
- Wilcoxon signed-rank (zero_method="wilcox", the only one 8ball implements; no continuity
  correction): exact when n ≤ 50 with no ties and no zero differences; exact sign-flip
  permutation when there are ties or zeros and n ≤ 13; otherwise normal approximation with
  tie correction. n counts the zero differences.
- Kendall tau-b: exact when there are no ties and n ≤ 33 or at most one pair is discordant
  (or concordant), else normal approximation.
- chi2_contingency: Yates continuity correction when df = 1; Cramér's V uncorrected.
- t-tests: Welch is `equal_var=False`, Student is `equal_var=True`.
- Levene: center="median" (Brown-Forsythe).
Effect sizes are formulas on the same data (numpy): Cohen's d with the pooled SD (paired:
mean/sd of differences), rank-biserial r, eta squared (ANOVA SS ratio; Kruskal-Wallis
(H − k + 1)/(n − k)), Cramér's V (`scipy.stats.contingency.association`).

Run:  uv run --with scipy --with numpy python oracles/gen_stats.py  → oracles/fixtures/stats.json
"""
import json
from pathlib import Path

import numpy as np
import scipy
from scipy import stats
from scipy.stats.contingency import association

rng = np.random.default_rng(20261203)
S = {
    "a30": rng.normal(10, 2, 30),
    "b25": rng.normal(11.2, 3.1, 25),
    "s6": rng.normal(0, 1, 6),
    "s7": rng.normal(0.9, 1, 7),
    "tie12": rng.integers(0, 6, 12).astype(float),
    "tie15": rng.integers(1, 7, 15).astype(float),
    "tiny4": rng.normal(1, 1, 4),
    "big40": rng.normal(0, 1, 40),
    "pre20": rng.normal(50, 8, 20),
    "c1": rng.normal(5, 1, 12),
    "c2": rng.normal(5.6, 1.3, 15),
    "c3": rng.normal(4.4, 0.8, 9),
    "k1": np.round(rng.normal(3, 1, 14)),
    "k2": np.round(rng.normal(3.6, 1, 11)),
    "k3": np.round(rng.normal(2.8, 1, 16)),
    "x40": rng.normal(0, 1, 40),
    "x15": rng.normal(0, 1, 15),
    "xt25": np.round(rng.normal(0, 2, 25)),
    "w60a": rng.normal(0, 1, 60),
    "w60b": rng.normal(0.3, 1, 60),
    "sw3": rng.normal(0, 1, 3),
    "sw5": rng.exponential(1, 5),
    "sw8": rng.normal(0, 1, 8),
    "sw11": rng.uniform(0, 1, 11),
    "sw12": rng.normal(0, 1, 12),
    "sw200": rng.lognormal(0, 0.5, 200),
}
S["post20"] = S["pre20"] + rng.normal(2, 3, 20)
S["y40"] = 0.5 * S["x40"] + rng.normal(0, 1, 40)
S["y15"] = -0.4 * S["x15"] + rng.normal(0, 1, 15)
S["yt25"] = np.round(S["xt25"] + rng.normal(0, 2, 25))
# Paired with ties and zero differences, n ≤ 13 (permutation) and n > 13 (normal).
S["p10a"] = np.array([3, 5, 2, 8, 6, 4, 7, 5, 9, 4], float)
S["p10b"] = np.array([4, 5, 1, 6, 6, 2, 5, 4, 6, 3], float)
S["p20a"] = np.round(rng.normal(10, 3, 20))
S["p20b"] = np.round(S["p20a"] + rng.normal(0.8, 1.5, 20))
# Branch edges (e21s01). Mann-Whitney with ties and a sample of ≤ 8 values (asymptotic), and
# the exact U at the centre of its null distribution (p clipped to 1).
S["mt5"] = np.array([1, 2, 2, 3, 5], float)
S["mt7"] = np.array([2.5, 4, 6, 7, 8, 9, 11], float)
S["mx4"] = np.array([1, 3, 6, 8], float)
S["mx6"] = np.array([2, 4, 5, 6, 9, 10], float)
S["mc2"] = np.array([1, 4], float)
S["mc2b"] = np.array([2, 3], float)
S["mt20"] = np.round(rng.normal(3, 1, 20))
# Wilcoxon: R+ at the centre (exact and permutation p clipped to 1), zeros without ties
# (n ≤ 13 permutation, n > 13 asymptotic), ties without zeros (n > 13), the n = 50 / 51
# boundary, and ties with zeros beyond 50.
S["wc4"] = np.array([1, -2, -3, 4], float)
S["wc4t"] = np.array([1, -1, 2, -2], float)
S["wz9"] = np.array([0.4, -1.3, 0, 2.2, 0.9, -0.1, 1.7, 0, 3.1])
S["wz20"] = np.concatenate([rng.normal(0.4, 1, 17), [0.0, 0.0, 0.0]])
S["wt16"] = np.round(rng.normal(0.5, 2, 16)) + 0.5
S["w50"] = rng.normal(0.2, 1, 50)
S["w51"] = rng.normal(0.2, 1, 51)
S["wt60"] = np.round(rng.normal(0.3, 1.5, 60))
# Kendall n > 33: no ties with at most one discordant pair (exact), n = 33 / 34 boundary,
# and ties (asymptotic).
S["kx40"] = rng.normal(0, 1, 40)
S["ky40"] = 2 * S["kx40"] + 1
_o = np.argsort(S["kx40"])
S["ky40s"] = S["ky40"].copy()
S["ky40s"][_o[10]], S["ky40s"][_o[11]] = S["ky40"][_o[11]], S["ky40"][_o[10]]
S["kn40"] = -S["ky40s"]
S["kx33"] = rng.normal(0, 1, 33)
S["ky33"] = 0.3 * S["kx33"] + rng.normal(0, 1, 33)
S["kx34"] = rng.normal(0, 1, 34)
S["ky34"] = 0.3 * S["kx34"] + rng.normal(0, 1, 34)
S["kt40"] = np.round(rng.normal(0, 2, 40))
S["kt40y"] = np.round(S["kt40"] + rng.normal(0, 2, 40))

T = {
    "t2x2": [[12, 5], [7, 14]],
    "t3x4": [[10, 4, 6, 9], [3, 12, 7, 5], [8, 6, 11, 2]],
}

cases = []


def f(v):
    return float(v)


def cohen_d(x, y):
    nx, ny = len(x), len(y)
    sp = np.sqrt(((nx - 1) * np.var(x, ddof=1) + (ny - 1) * np.var(y, ddof=1)) / (nx + ny - 2))
    return (np.mean(x) - np.mean(y)) / sp


def ttests():
    for x, y in (("a30", "b25"), ("s6", "s7"), ("c1", "c3")):
        for equal_var in (False, True):
            r = stats.ttest_ind(S[x], S[y], equal_var=equal_var)
            cases.append({"kind": "t", "x": x, "y": y, "equal_var": equal_var, "statistic": f(r.statistic),
                          "df": f(r.df), "p_value": f(r.pvalue), "effect": f(cohen_d(S[x], S[y]))})
    for x, y in (("pre20", "post20"), ("p20a", "p20b")):
        r = stats.ttest_rel(S[x], S[y])
        d = S[x] - S[y]
        cases.append({"kind": "paired_t", "x": x, "y": y, "statistic": f(r.statistic), "df": f(r.df),
                      "p_value": f(r.pvalue), "effect": f(np.mean(d) / np.std(d, ddof=1))})
    for x, mu in (("a30", 10.5), ("s6", 0.0), ("big40", -0.2)):
        r = stats.ttest_1samp(S[x], mu)
        cases.append({"kind": "one_sample_t", "x": x, "mu": mu, "statistic": f(r.statistic), "df": f(r.df),
                      "p_value": f(r.pvalue), "effect": f((np.mean(S[x]) - mu) / np.std(S[x], ddof=1))})


def mann_whitney():
    for x, y, method in (("a30", "b25", "asymptotic"), ("s6", "s7", "exact"), ("tie12", "tie15", "asymptotic"),
                         ("tiny4", "big40", "exact"), ("big40", "tiny4", "exact"),
                         ("mt5", "mt7", "asymptotic"), ("mx4", "mx6", "asymptotic"),
                         ("mt5", "mt20", "asymptotic"), ("mt20", "mt5", "asymptotic"),
                         ("mc2", "mc2b", "exact"), ("s6", "mt7", "exact")):
        r = stats.mannwhitneyu(S[x], S[y])
        assert r.pvalue == stats.mannwhitneyu(S[x], S[y], method=method).pvalue, (x, y)
        n1, n2 = len(S[x]), len(S[y])
        cases.append({"kind": "mann_whitney", "x": x, "y": y, "method": method, "statistic": f(r.statistic),
                      "p_value": f(r.pvalue), "effect": f(2 * r.statistic / (n1 * n2) - 1)})


def wilcoxon():
    pairs = (("pre20", "post20", 0.0, "exact"), ("w60a", "w60b", 0.0, "asymptotic"),
             ("p10a", "p10b", 0.0, "permutation"), ("p20a", "p20b", 0.0, "asymptotic"),
             ("s7", None, 0.25, "exact"), ("wc4", None, 0.0, "exact"),
             ("wc4t", None, 0.0, "permutation"), ("wz9", None, 0.0, "permutation"),
             ("wz20", None, 0.0, "asymptotic"), ("wt16", None, 0.0, "asymptotic"),
             ("w50", None, 0.0, "exact"), ("w51", None, 0.0, "asymptotic"),
             ("wt60", None, 0.0, "asymptotic"))
    for x, y, mu, method in pairs:
        d = S[x] - (S[y] if y else mu)
        r = stats.wilcoxon(d)
        m = stats.PermutationMethod() if method == "permutation" else method
        assert r.pvalue == stats.wilcoxon(d, zero_method="wilcox", method=m).pvalue, (x, y)
        nz = d[d != 0]
        rk = stats.rankdata(np.abs(nz))
        rp, rm = rk[nz > 0].sum(), rk[nz < 0].sum()
        case = {"kind": "wilcoxon", "x": x, "method": method, "statistic": f(r.statistic),
                "p_value": f(r.pvalue), "effect": f((rp - rm) / (rp + rm))}
        case.update({"y": y} if y else {"mu": mu})
        cases.append(case)


def groups():
    for gs in (("c1", "c2", "c3"), ("a30", "b25")):
        data = [S[g] for g in gs]
        r = stats.f_oneway(*data)
        allv = np.concatenate(data)
        sst = np.sum((allv - allv.mean()) ** 2)
        ssb = sum(len(g) * (g.mean() - allv.mean()) ** 2 for g in data)
        n, k = len(allv), len(data)
        cases.append({"kind": "anova", "groups": list(gs), "statistic": f(r.statistic), "df": k - 1,
                      "df2": n - k, "p_value": f(r.pvalue), "effect": f(ssb / sst)})
    for gs in (("k1", "k2", "k3"), ("c1", "c2", "c3"), ("s6", "s7")):
        data = [S[g] for g in gs]
        r = stats.kruskal(*data)
        n, k = sum(map(len, data)), len(data)
        cases.append({"kind": "kruskal", "groups": list(gs), "statistic": f(r.statistic), "df": k - 1,
                      "p_value": f(r.pvalue), "effect": f((r.statistic - k + 1) / (n - k))})


def chi_square():
    for name, t in T.items():
        r = stats.chi2_contingency(t)
        cases.append({"kind": "chi_square", "table": name, "statistic": f(r.statistic), "df": int(r.dof),
                      "p_value": f(r.pvalue), "effect": f(association(t, method="cramer")),
                      "expected": r.expected_freq.tolist()})


def correlations():
    for x, y in (("x40", "y40"), ("x15", "y15"), ("xt25", "yt25")):
        n = len(S[x])
        r = stats.pearsonr(S[x], S[y])
        cases.append({"kind": "pearson", "x": x, "y": y, "statistic": f(r.statistic), "df": n - 2,
                      "p_value": f(r.pvalue), "effect": f(r.statistic)})
        r = stats.spearmanr(S[x], S[y])
        cases.append({"kind": "spearman", "x": x, "y": y, "statistic": f(r.statistic), "df": n - 2,
                      "p_value": f(r.pvalue), "effect": f(r.statistic)})
        kendall(x, y)
    for x, y in (("kx40", "ky40"), ("kx40", "ky40s"), ("kx40", "kn40"), ("kx33", "ky33"),
                 ("kx34", "ky34"), ("kt40", "kt40y")):
        kendall(x, y)


def kendall(x, y):
    a, b = S[x], S[y]
    n = len(a)
    r = stats.kendalltau(a, b)
    ties = len(np.unique(a)) < n or len(np.unique(b)) < n
    i, j = np.triu_indices(n, 1)
    dis = int(np.sum(np.sign(a[i] - a[j]) * np.sign(b[i] - b[j]) < 0))
    tot = n * (n - 1) // 2
    method = "exact" if not ties and (n <= 33 or min(dis, tot - dis) <= 1) else "asymptotic"
    assert r.pvalue == stats.kendalltau(a, b, method=method).pvalue, (x, y)
    cases.append({"kind": "kendall", "x": x, "y": y, "method": method, "statistic": f(r.statistic),
                  "p_value": f(r.pvalue), "effect": f(r.statistic)})


ttests()
mann_whitney()
wilcoxon()
groups()
chi_square()
correlations()

shapiro = []
for x in ("sw3", "sw5", "sw8", "sw11", "sw12", "a30", "sw200", "tie15"):
    r = stats.shapiro(S[x])
    shapiro.append({"x": x, "statistic": f(r.statistic), "p_value": f(r.pvalue)})
levene = []
for gs in (("a30", "b25"), ("c1", "c2", "c3"), ("s6", "s7")):
    r = stats.levene(*[S[g] for g in gs])
    levene.append({"groups": list(gs), "statistic": f(r.statistic), "p_value": f(r.pvalue)})

out = Path(__file__).parent / "fixtures" / "stats.json"
out.write_text(json.dumps({
    "generator": f"scipy {scipy.__version__}, numpy {np.__version__}",
    "samples": {k: v.tolist() for k, v in S.items()},
    "tables": T,
    "cases": cases,
    "shapiro": shapiro,
    "levene": levene,
}, indent=1) + "\n")
print(f"{len(cases)} test cases, {len(shapiro)} Shapiro-Wilk, {len(levene)} Levene → {out}")
