# /// script
# requires-python = ">=3.11"
# dependencies = ["scipy>=1.15", "numpy>=2.2"]
# ///
"""Kendall tau-b on large samples (e26s03), above the pair-by-pair limit where 8ball switches
to Knight's O(n log n) count: `scipy.stats.kendalltau` (variant "b", method "auto") for every
alternative.

The data are integers from a 64-bit LCG, so the Rust test regenerates them exactly instead of
storing tens of thousands of values: state ← state · 6364136223846793005 + 1442695040888963407
(mod 2⁶⁴), draw = state >> 33.

Run:  uv run --with scipy --with numpy python oracles/gen_kendall_large.py
      → oracles/fixtures/kendall_large.json
"""
import json
from pathlib import Path

import numpy as np
import scipy
from scipy import stats

MASK = (1 << 64) - 1


def draws(seed):
    state = seed
    while True:
        state = (state * 6364136223846793005 + 1442695040888963407) & MASK
        yield state >> 33


def case(kind, n, seed):
    """Must match `kendall_large_case` in crates/eightball-stats/tests/inference.rs."""
    d = draws(seed)
    x, y = [], []
    for i in range(n):
        if kind == "ties":  # few levels, positively related
            a = next(d) % 50
            b = (a * 3 + next(d) % 40) % 60
        elif kind == "continuous":  # 31-bit values, y = x / 128 + noise (weak association)
            a = next(d)
            b = a // 128 + next(d)
        elif kind == "independent":
            a, b = next(d), next(d)
        else:  # "one_swap": y = x except one adjacent swap (exact p-value branch)
            a = i
            b = {1000: 1001, 1001: 1000}.get(i, i)
        x.append(float(a))
        y.append(float(b))
    return np.array(x), np.array(y)


cases = []
for kind, n, seed in [("ties", 5000, 1), ("continuous", 40000, 2), ("independent", 3000, 3),
                      ("one_swap", 2000, 4)]:
    x, y = case(kind, n, seed)
    out = {"kind": kind, "n": n, "seed": seed}
    for alt in ["two-sided", "less", "greater"]:
        r = stats.kendalltau(x, y, alternative=alt)
        out["tau"] = float(r.statistic)
        out[alt] = float(r.pvalue)
    cases.append(out)

fixture = {"source": f"scipy {scipy.__version__} kendalltau (tau-b, method auto)", "cases": cases}
path = Path(__file__).parent / "fixtures" / "kendall_large.json"
path.write_text(json.dumps(fixture, indent=1) + "\n")
print("wrote", path)
