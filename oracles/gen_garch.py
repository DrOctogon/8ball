# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy>=2.0", "arch>=7.0"]
# ///
"""GARCH(1,1) oracle: a simulated daily return series (percent) fitted with the `arch` package
(constant mean, GARCH(1,1), normal innovations, default backcast).

Run:  uv run oracles/gen_garch.py
      → oracles/fixtures/garch.json and templates/data/garch-returns.csv
"""
import json
from pathlib import Path

import arch
import numpy as np
from arch import arch_model

rng = np.random.default_rng(20261201)
n, mu, omega, alpha, beta = 1500, 0.05, 0.05, 0.08, 0.90
y = np.empty(n)
s2 = omega / (1 - alpha - beta)
eps = 0.0
for t in range(n):
    s2 = omega + alpha * eps**2 + beta * s2
    eps = np.sqrt(s2) * rng.standard_normal()
    y[t] = mu + eps

res = arch_model(y, mean="Constant", vol="GARCH", p=1, q=1, dist="normal").fit(disp="off")
h = 10
fc = res.forecast(horizon=h, reindex=False)
root = Path(__file__).parent
(root / "fixtures" / "garch.json").write_text(json.dumps({
    "generator": f"arch {arch.__version__}, numpy {np.__version__}",
    "true": {"mu": mu, "omega": omega, "alpha": alpha, "beta": beta},
    "y": y.tolist(),
    "fit": {k: float(v) for k, v in zip(["mu", "omega", "alpha", "beta"], res.params)},
    "loglik": float(res.loglikelihood),
    "variance_forecast": fc.variance.values[-1].tolist(),
    "last_conditional_variance": float(res.conditional_volatility[-1] ** 2),
}, indent=1) + "\n")
dates = np.datetime64("2021-01-04") + np.arange(n)
(root.parent / "templates" / "data" / "garch-returns.csv").write_text(
    "date,ret\n" + "".join(f"{d},{v:.6f}\n" for d, v in zip(dates, y)))
print(res.params.to_dict(), res.loglikelihood, fc.variance.values[-1][:3])
