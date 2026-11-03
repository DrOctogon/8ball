# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy>=2.0"]
# ///
"""Hierarchical reconciliation oracle fixtures, computed independently with dense numpy linear
algebra from the textbook formulas (Hyndman & Athanasopoulos, FPP3 §11; Wickramasuriya,
Athanasopoulos & Hyndman 2019). MinT shrinkage follows R `hts::shrink.estim`.

    ỹ = S (Sᵀ W⁻¹ S)⁻¹ Sᵀ W⁻¹ ŷ

Run:  python oracles/gen_reconcile.py   → oracles/fixtures/reconcile.json
"""
import json
from pathlib import Path

import numpy as np

rng = np.random.default_rng(13)
edges = [("total", "east"), ("total", "west"), ("east", "e1"), ("east", "e2"),
         ("west", "w1"), ("west", "w2"), ("west", "w3")]
nodes = sorted({n for e in edges for n in e})
parents = {c: p for p, c in edges}
leaves = sorted(n for n in nodes if n not in {p for p, _ in edges})


def under(node, leaf):
    while leaf != node:
        if leaf not in parents:
            return False
        leaf = parents[leaf]
    return True


S = np.array([[1.0 if under(n, leaf) else 0.0 for leaf in leaves] for n in nodes])
H, T, R = 2, 24, 3  # horizon, residual length, scenario rows
leaf_base = rng.uniform(5, 20, size=(len(leaves), H))
base = S @ leaf_base + rng.normal(0, 2, size=(len(nodes), H))  # incoherent base forecasts
paths = S @ rng.uniform(5, 20, size=(len(leaves), R * H)) + rng.normal(0, 2, size=(len(nodes), R * H))
paths = paths.reshape(len(nodes), R, H)
common = rng.normal(0, 1, size=T)
resid = np.array([rng.normal(0, 1 + i % 3, size=T) + 0.7 * common * (S[i].sum()) for i in range(len(nodes))])


def project(W):
    Wi = np.linalg.inv(W)
    G = np.linalg.solve(S.T @ Wi @ S, S.T @ Wi)
    return lambda y: S @ (G @ y)


def shrink(x):  # x: T × p residual matrix (hts::shrink.estim)
    n = x.shape[0]
    covm = x.T @ x / n
    sd = np.sqrt(np.diag(covm))
    corm = covm / np.outer(sd, sd)
    xs = x / sd
    v = (1 / (n * (n - 1))) * ((xs ** 2).T @ (xs ** 2) - (1 / n) * (xs.T @ xs) ** 2)
    np.fill_diagonal(v, 0)
    d = (corm - np.eye(len(sd))) ** 2
    lam = max(min(v.sum() / d.sum(), 1.0), 0.0)
    return lam * np.diag(np.diag(covm)) + (1 - lam) * covm, lam


def proportions(level):
    depth = {n: 0 for n in nodes}
    for n in nodes:
        x = n
        while x in parents:
            depth[n] += 1
            x = parents[x]
    out = np.zeros((len(leaves), H))
    out_paths = np.zeros((len(leaves), R, H))
    idx = {n: i for i, n in enumerate(nodes)}
    for j, leaf in enumerate(leaves):
        chain = [leaf]
        while chain[-1] in parents:
            chain.append(parents[chain[-1]])
        chain.reverse()
        if len(chain) - 1 <= level:
            out[j] = base[idx[leaf]]
            out_paths[j] = paths[idx[leaf]]
            continue
        share = np.ones(H)
        for par, node in zip(chain[level:], chain[level + 1:]):
            sibs = [c for p, c in edges if p == par]
            share *= base[idx[node]] / sum(base[idx[s]] for s in sibs)
        out[j] = base[idx[chain[level]]] * share
        out_paths[j] = paths[idx[chain[level]]] * share
    return S @ out, np.einsum("nl,lrh->nrh", S, out_paths)


expected = {}
W_shrink, lam = shrink(resid.T)
for name, W in [("ols", np.eye(len(nodes))), ("wls_struct", np.diag(S.sum(axis=1))),
                ("wls_var", np.diag((resid ** 2).mean(axis=1))), ("mint_shrink", W_shrink)]:
    f = project(W)
    expected[name] = {"forecast": f(base).tolist(),
                      "paths": np.stack([f(paths[:, r, :]) for r in range(R)], axis=1).tolist()}
for name, level in [("top_down", 0), ("middle_out", 1)]:
    pts, pth = proportions(level)
    expected[name] = {"forecast": pts.tolist(), "paths": pth.tolist()}

fixture = {
    "source": "numpy " + np.__version__ + " dense formulas; shrinkage as hts::shrink.estim",
    "nodes": nodes,
    "hierarchy": [{"parent": p, "child": c} for p, c in edges],
    "series": [{"id": n, "labels": ["t1", "t2"], "forecast": base[i].tolist(),
                "paths": paths[i].tolist(), "residuals": resid[i].tolist()} for i, n in enumerate(nodes)],
    "shrink_lambda": lam,
    "expected": expected,
}
out = Path(__file__).parent / "fixtures" / "reconcile.json"
out.write_text(json.dumps(fixture, indent=1) + "\n")
print("wrote", out, "lambda", lam)

# Grouped (cross-classified) case: 2 regions × 2 products, aggregated by region, by product and in
# total. Each leaf has two "parents", so this is not a tree.
g_leaves = ["n_a", "n_b", "s_a", "s_b"]
g_aggs = {"north": ["n_a", "n_b"], "south": ["s_a", "s_b"], "prod_a": ["n_a", "s_a"],
          "prod_b": ["n_b", "s_b"], "total": g_leaves}
g_nodes = sorted(g_leaves + list(g_aggs))
Sg = np.array([[1.0 if (n == leaf or leaf in g_aggs.get(n, [])) else 0.0 for leaf in g_leaves] for n in g_nodes])
g_base = Sg @ rng.uniform(5, 20, size=(4, H)) + rng.normal(0, 2, size=(len(g_nodes), H))
g_resid = np.array([rng.normal(0, 1 + i % 2, size=T) + 0.5 * common * Sg[i].sum() for i in range(len(g_nodes))])
g_expected = {}
for name, W in [("ols", np.eye(len(g_nodes))), ("wls_struct", np.diag(Sg.sum(axis=1))),
                ("mint_shrink", shrink(g_resid.T)[0])]:
    Wi = np.linalg.inv(W)
    G = np.linalg.solve(Sg.T @ Wi @ Sg, Sg.T @ Wi)
    g_expected[name] = (Sg @ (G @ g_base)).tolist()
fixture["grouped"] = {
    "nodes": g_nodes,
    "aggregates": [{"id": k, "leaves": v} for k, v in g_aggs.items()],
    "series": [{"id": n, "labels": ["t1", "t2"], "forecast": g_base[i].tolist(),
                "residuals": g_resid[i].tolist()} for i, n in enumerate(g_nodes)],
    "expected": g_expected,
}
out.write_text(json.dumps(fixture, indent=1) + "\n")
print("grouped case added")
