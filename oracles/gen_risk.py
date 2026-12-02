# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy>=2.0", "empyrical-reloaded>=0.5.10"]
# ///
"""Tail-risk oracle fixtures: VaR / CVaR from empyrical, max drawdown from numpy.

Lower tail is empyrical as-is (`value_at_risk`, `conditional_value_at_risk` with
cutoff = 1 − confidence). Upper tail is the same applied to the negated sample.
Max drawdown is absolute: max(maximum.accumulate(x) − x).

Run:  uv run oracles/gen_risk.py   → oracles/fixtures/risk.json
"""
import json
from pathlib import Path

import empyrical
import numpy as np

rng = np.random.default_rng(20261104)
samples = {
    "normal_1000": rng.normal(100, 25, size=1000),
    "lognormal_1001": rng.lognormal(0, 0.8, size=1001) - 1.5,
    "small_37": rng.normal(0, 1, size=37),
    "one": np.array([3.0]),
}
tail = []
for name, x in samples.items():
    # Exact cutoffs: `1 - 0.9` is 0.09999999999999998, which shifts empyrical's tail index by one.
    for c, cut in ((0.9, 0.1), (0.95, 0.05), (0.99, 0.01)):
        tail.append({
            "sample": name, "confidence": c,
            "lower": {"var": float(empyrical.value_at_risk(x, cutoff=cut)),
                      "cvar": float(empyrical.conditional_value_at_risk(x, cutoff=cut))},
            "upper": {"var": float(-empyrical.value_at_risk(-x, cutoff=cut)),
                      "cvar": float(-empyrical.conditional_value_at_risk(-x, cutoff=cut))},
        })

paths = [np.cumsum(rng.normal(0.5, 3, size=n)) for n in (1, 2, 12, 60)]
paths += [np.arange(10.0), -np.arange(10.0), np.array([5.0, 9.0, 2.0, 7.0, -4.0, 3.0])]
drawdown = [{"path": p.tolist(), "max_drawdown": float(np.max(np.maximum.accumulate(p) - p))} for p in paths]

out = Path(__file__).parent / "fixtures" / "risk.json"
out.write_text(json.dumps({
    "generator": f"empyrical-reloaded {empyrical.__version__}, numpy {np.__version__}",
    "samples": {k: v.tolist() for k, v in samples.items()},
    "tail": tail,
    "drawdown": drawdown,
}, indent=1) + "\n")
print(f"{len(tail)} tail cases, {len(drawdown)} drawdown paths → {out}")
