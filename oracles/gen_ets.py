# /// script
# requires-python = ">=3.11"
# dependencies = ["statsmodels>=0.14", "numpy>=2.0"]
# ///
"""Exponential-smoothing oracle fixtures from statsmodels Holt-Winters.

Each case fixes the smoothing parameters and the initial states (8ball's heuristic
initialization, computed identically here), so the recursions must agree exactly. An
`optimized_sse` from statsmodels (smoothing parameters optimized, same initial states) lets the
Rust tests check that 8ball's optimizer is at least as good.

Run:  python oracles/gen_ets.py   → oracles/fixtures/ets.json
"""
import json
import warnings
from pathlib import Path

import numpy as np
import statsmodels
from statsmodels.tsa.holtwinters import ExponentialSmoothing

warnings.filterwarnings("ignore")
rng = np.random.default_rng(42)
t = np.arange(72)
y = 100 + 1.5 * t + 15 * np.sin(2 * np.pi * t / 12) * (1 + 0.01 * t) + rng.normal(0, 3, 72)
m = 12


def init(trend, seasonal):
    if seasonal is None:
        return {"level": y[0], "trend": (y[1] - y[0]) if trend else 0.0, "seasonal": []}
    l0 = y[:m].mean()
    b0 = (y[m:2 * m].mean() - l0) / m if trend else 0.0
    s = (y[:m] / l0) if seasonal == "mul" else (y[:m] - l0)
    return {"level": l0, "trend": b0, "seasonal": list(s)}


CASES = [
    ("single_exponential_smoothing", None, False, None, {"alpha": 0.3}),
    ("damped_trend", "add", True, None, {"alpha": 0.4, "beta": 0.2, "phi": 0.9}),
    ("seasonal_additive", None, False, "add", {"alpha": 0.3, "gamma": 0.2}),
    ("seasonal_multiplicative", None, False, "mul", {"alpha": 0.3, "gamma": 0.2}),
    ("holt_winters_additive", "add", False, "add", {"alpha": 0.3, "beta": 0.1, "gamma": 0.2}),
    ("holt_winters_multiplicative", "add", False, "mul", {"alpha": 0.3, "beta": 0.1, "gamma": 0.2}),
    ("damped_trend_additive", "add", True, "add", {"alpha": 0.3, "beta": 0.1, "gamma": 0.2, "phi": 0.9}),
    ("damped_trend_multiplicative", "add", True, "mul", {"alpha": 0.3, "beta": 0.1, "gamma": 0.2, "phi": 0.9}),
]

out = []
for name, trend, damped, seasonal, p in CASES:
    ini = init(trend, seasonal)
    kw = dict(trend=trend, damped_trend=damped, seasonal=seasonal, seasonal_periods=m if seasonal else None,
              initialization_method="known", initial_level=ini["level"])
    if trend:
        kw["initial_trend"] = ini["trend"]
    if seasonal:
        kw["initial_seasonal"] = ini["seasonal"]
    model = ExponentialSmoothing(y, **kw)
    fixed = dict(smoothing_level=p["alpha"])
    if "beta" in p:
        fixed["smoothing_trend"] = p["beta"]
    if "gamma" in p:
        fixed["smoothing_seasonal"] = p["gamma"]
    if "phi" in p:
        fixed["damping_trend"] = p["phi"]
    res = model.fit(**fixed, optimized=False)
    opt = model.fit(optimized=True)
    out.append({
        "method": name, "period": m, "params": p, "init": ini,
        "fitted": list(res.fittedvalues), "forecast": list(res.forecast(12)),
        "optimized_sse": float(opt.sse),
    })

p = Path(__file__).parent / "fixtures" / "ets.json"
p.write_text(json.dumps({"generator": "oracles/gen_ets.py", "statsmodels": statsmodels.__version__, "y": list(y), "cases": out}) + "\n")
print(f"wrote {len(out)} cases to {p}")
