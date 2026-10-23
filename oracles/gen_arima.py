# /// script
# requires-python = ">=3.11"
# dependencies = ["statsmodels>=0.14", "numpy>=2.0"]
# ///
"""(S)ARIMA oracle fixtures from statsmodels SARIMAX (exact Gaussian likelihood).

Models are fitted with `simple_differencing=True` (the ARMA part is estimated on the
differenced series with a stationary initialization), which is exactly 8ball's likelihood.
Per case the fixture records the MLE parameters, the log-likelihood, and 12-step forecasts on
the original scale (differencing undone here) plus standard errors when d = D = 0.

Run:  python oracles/gen_arima.py   → oracles/fixtures/arima.json
"""
import csv
import json
import warnings
from pathlib import Path

import numpy as np
import statsmodels
from statsmodels.tsa.statespace.sarimax import SARIMAX

warnings.filterwarnings("ignore")
root = Path(__file__).resolve().parent.parent
air = np.array([float(r["passengers"]) for r in csv.DictReader(open(root / "templates/data/airline-passengers.csv"))])

rng = np.random.default_rng(7)
n = 160
e = rng.normal(0, 1, n + 50)
ar2 = np.zeros(n + 50)
for t in range(2, n + 50):
    ar2[t] = 0.6 * ar2[t - 1] - 0.3 * ar2[t - 2] + e[t]
ar2 = 50 + ar2[50:]
arma = np.zeros(n + 50)
for t in range(1, n + 50):
    arma[t] = 0.7 * arma[t - 1] + e[t] + 0.4 * e[t - 1]
arma = 10 + arma[50:]
walk = 100 + np.cumsum(0.5 + rng.normal(0, 2, n))

SERIES = {"air": air, "ar2": ar2, "arma": arma, "walk": walk}
CASES = [
    ("air", (0, 1, 1), (0, 1, 1, 12), False),
    ("air", (2, 1, 1), (0, 1, 0, 12), False),
    ("air", (1, 0, 0), (1, 1, 0, 12), True),
    ("ar2", (2, 0, 0), (0, 0, 0, 0), True),
    ("arma", (1, 0, 1), (0, 0, 0, 0), True),
    ("walk", (1, 1, 0), (0, 0, 0, 0), True),
    ("walk", (0, 1, 2), (0, 0, 0, 0), False),
]


def diff_poly(d, D, m):
    p = np.array([1.0])
    for _ in range(d):
        p = np.convolve(p, [1.0, -1.0])
    for _ in range(D):
        s = np.zeros(m + 1)
        s[0], s[m] = 1.0, -1.0
        p = np.convolve(p, s)
    return p


out = []
for name, (p, d, q), (P, D, Q, m), const in CASES:
    y = SERIES[name]
    mod = SARIMAX(y, order=(p, d, q), seasonal_order=(P, D, Q, m), trend="c" if const else "n", simple_differencing=True)
    res = mod.fit(disp=False, maxiter=2000)
    names = list(mod.param_names)
    prm = dict(zip(names, res.params.tolist()))
    ar = [prm[f"ar.L{i}"] for i in range(1, p + 1)]
    ma = [prm[f"ma.L{i}"] for i in range(1, q + 1)]
    sar = [prm[f"ar.S.L{m * i}"] for i in range(1, P + 1)]
    sma = [prm[f"ma.S.L{m * i}"] for i in range(1, Q + 1)]
    c = prm.get("intercept", 0.0)
    mean = c / ((1 - sum(ar)) * (1 - sum(sar)))
    fc = res.get_forecast(12)
    w = fc.predicted_mean.tolist()
    delta = diff_poly(d, D, m)
    hist = list(y)
    yf = []
    for wi in w:
        v = wi - sum(delta[k] * hist[-k] for k in range(1, len(delta)))
        hist.append(v)
        yf.append(v)
    case = {
        "series": name, "order": [p, d, q], "seasonal": [P, D, Q, m], "constant": const,
        "ar": ar, "ma": ma, "sar": sar, "sma": sma, "mean": mean, "sigma2": prm["sigma2"],
        "loglik": float(res.llf), "aicc": float(res.aicc), "forecast": yf,
    }
    if d == 0 and D == 0:
        case["se"] = np.sqrt(fc.var_pred_mean).tolist()
    out.append(case)

dest = root / "oracles/fixtures/arima.json"
dest.write_text(json.dumps({"generator": f"statsmodels {statsmodels.__version__}",
                            "series": {k: v.tolist() for k, v in SERIES.items()}, "cases": out}, indent=1))
print(f"wrote {dest} ({len(out)} cases)")
for c in out:
    print(c["series"], c["order"], c["seasonal"], round(c["loglik"], 4))
