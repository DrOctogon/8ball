# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy>=2.0", "scipy>=1.11"]
# ///
"""Non-negative reconciliation oracle: the constrained problem of Wickramasuriya, Turlach &
Hyndman (2020),

    min_b (ŷ − S b)ᵀ W⁻¹ (ŷ − S b)   subject to b ≥ 0,   ỹ = S b,

solved independently as a plain NNLS problem with scipy.optimize.nnls after whitening by the
Cholesky factor W = L Lᵀ: min ‖L⁻¹ S b − L⁻¹ ŷ‖ subject to b ≥ 0. MinT shrinkage follows
R `hts::shrink.estim`, as in gen_reconcile.py.

Run:  uv run --with numpy --with scipy python oracles/gen_reconcile_nonneg.py
      → oracles/fixtures/reconcile_nonneg.json
"""
import json
from pathlib import Path

import numpy as np
from scipy.optimize import nnls

rng = np.random.default_rng(26)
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
H, T, R = 3, 24, 4  # horizon, residual length, scenario rows
# Intermittent-looking leaves near zero plus noisy, partly negative base forecasts, so the
# unconstrained projections go below zero.
truth = rng.uniform(0, 3, size=(len(leaves), (1 + R) * H)) * (rng.uniform(size=(len(leaves), (1 + R) * H)) < 0.6)
noisy = S @ truth + rng.normal(0, 2.5, size=(len(nodes), (1 + R) * H))
base = noisy[:, :H]
paths = noisy[:, H:].reshape(len(nodes), R, H)
common = rng.normal(0, 1, size=T)
resid = np.array([rng.normal(0, 1 + i % 3, size=T) + 0.7 * common * S[i].sum() for i in range(len(nodes))])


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
    return lam * np.diag(np.diag(covm)) + (1 - lam) * covm


def solver(W):
    L = np.linalg.cholesky(W)
    A = np.linalg.solve(L, S)
    Wi = np.linalg.inv(W)
    G = np.linalg.solve(S.T @ Wi @ S, S.T @ Wi)

    def nonneg(y):
        return S @ nnls(A, np.linalg.solve(L, y), maxiter=1000)[0]

    def free(y):
        return S @ (G @ y)

    def apply(f, block):  # block: nodes × H
        return np.stack([f(block[:, k]) for k in range(H)], axis=1)

    return lambda block: apply(nonneg, block), lambda block: apply(free, block)


expected = {}
negative_free = 0
for name, W in [("ols", np.eye(len(nodes))), ("wls_struct", np.diag(S.sum(axis=1))),
                ("wls_var", np.diag((resid ** 2).mean(axis=1))), ("mint_shrink", shrink(resid.T))]:
    nonneg, free = solver(W)
    expected[name] = {"forecast": nonneg(base).tolist(),
                      "paths": np.stack([nonneg(paths[:, r, :]) for r in range(R)], axis=1).tolist()}
    negative_free += int((free(base) < 0).sum()) + sum(int((free(paths[:, r, :]) < 0).sum()) for r in range(R))
assert negative_free > 0, "fixture must exercise the constraint"

labels = [f"t{k + 1}" for k in range(H)]
fixture = {
    "source": "scipy.optimize.nnls on the Cholesky-whitened problem; shrinkage as hts::shrink.estim",
    "nodes": nodes,
    "hierarchy": [{"parent": p, "child": c} for p, c in edges],
    "series": [{"id": n, "labels": labels, "forecast": base[i].tolist(),
                "paths": paths[i].tolist(), "residuals": resid[i].tolist()} for i, n in enumerate(nodes)],
    "unconstrained_negative_values": negative_free,
    "expected": expected,
}
out = Path(__file__).parent / "fixtures" / "reconcile_nonneg.json"
out.write_text(json.dumps(fixture, indent=1) + "\n")
print("wrote", out, "negative unconstrained values:", negative_free)
