# /// script
# requires-python = ">=3.11"
# dependencies = ["statsmodels>=0.14", "numpy>=2.0"]
# ///
"""Regression with ARIMA errors: oracle fixtures from statsmodels SARIMAX with exog (e44s01).

Fitted with `simple_differencing=True`, which differences y and every regressor before
estimation (8ball's likelihood). Per case the fixture records the MLE parameters (ARMA, mean,
β), β standard errors (cov_type="approx", numerical Hessian), the log-likelihood, AICc, and
12-step forecasts on the original scale given future regressor values. Forecasts come from the
identity y = Xβ + u: the ARIMA forecast of u = y − Xβ with the fitted parameters (statsmodels'
Kalman filter, differencing undone here) plus the future Xβ. For d = D = 0 the forecast standard
errors are recorded too; for constant-free differenced cases the forecasts are cross-checked
against statsmodels' own full-state model with future exog.

Run:  uv run oracles/gen_arima_xreg.py   → oracles/fixtures/arima_xreg.json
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

H = 12
rng = np.random.default_rng(44)
n = 120
N = n + H  # regressors include the 12 future values

# Price: a step function with occasional changes; ad spend: a positive AR(1); a promotion dummy.
price = 10 + np.cumsum(np.where(rng.random(N) < 0.08, rng.normal(0, 0.6, N), 0.0))
ad = np.zeros(N)
for t in range(1, N):
    ad[t] = 0.6 * ad[t - 1] + rng.normal(0, 1)
ad = 20 + 3 * ad
promo = (rng.random(N) < 0.15).astype(float)
month = np.arange(N) % 12


def arma_noise(phi, theta, size, sd):
    e = rng.normal(0, sd, size + 50)
    u = np.zeros(size + 50)
    for t in range(1, size + 50):
        u[t] = phi * u[t - 1] + e[t] + theta * e[t - 1]
    return u[50:]


# Demand driven by price and promotion with AR(1) errors (stationary).
demand = 500 - 18 * price[:n] + 40 * promo[:n] + arma_noise(0.6, 0.0, n, 8)
# Sales driven by ad spend with ARMA(1,1) errors.
sales = 100 + 2.5 * ad[:n] + arma_noise(0.5, 0.3, n, 5)
# A level that wanders (random walk errors) plus a price effect.
level = 300 - 12 * price[:n] + np.cumsum(rng.normal(0, 3, n))
# Monthly seasonal demand with a promotion effect (seasonal differencing).
seas = 200 + 30 * np.sin(2 * np.pi * month[:n] / 12) + 25 * promo[:n] + arma_noise(0.5, 0.0, n, 4)
# Airline passengers with a synthetic event dummy (seasonal airline model).
air_event = np.zeros(len(air) + H)
air_event[[30, 31, 90, 91, 150]] = 1.0
air_y = air + 25 * air_event[: len(air)]

SERIES = {"demand": demand, "sales": sales, "level": level, "seas": seas, "air_event": air_y}
REGS = {"price": price, "ad": ad, "promo": promo, "air_dummy": air_event}
CASES = [
    ("demand", ["price", "promo"], (1, 0, 0), (0, 0, 0, 0), True),
    ("sales", ["ad"], (1, 0, 1), (0, 0, 0, 0), True),
    ("level", ["price"], (0, 1, 1), (0, 0, 0, 0), False),
    ("level", ["price"], (1, 1, 0), (0, 0, 0, 0), True),
    ("seas", ["promo"], (1, 0, 0), (0, 1, 1, 12), False),
    ("air_event", ["air_dummy"], (0, 1, 1), (0, 1, 1, 12), False),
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


def undifference(y, w, delta):
    hist, out = list(y), []
    for wi in w:
        v = wi - sum(delta[k] * hist[-k] for k in range(1, len(delta)))
        hist.append(v)
        out.append(v)
    return out


out = []
for name, regs, (p, d, q), (P, D, Q, m), const in CASES:
    y = SERIES[name]
    n_y = len(y)
    X = np.column_stack([REGS[r][:n_y] for r in regs])
    Xf = np.column_stack([REGS[r][n_y:n_y + H] for r in regs])
    trend = "c" if const else "n"
    mod = SARIMAX(y, exog=X, order=(p, d, q), seasonal_order=(P, D, Q, m), trend=trend, simple_differencing=True)
    # The default L-BFGS stops early on the badly scaled demand case; polish with Nelder-Mead then
    # BFGS and keep the best likelihood.
    res = mod.fit(disp=False, maxiter=2000, cov_type="approx")
    nm = mod.fit(start_params=res.params, method="nm", disp=False, maxiter=20000, cov_type="approx")
    for cand in (nm, mod.fit(start_params=nm.params, method="bfgs", disp=False, maxiter=5000, gtol=1e-10,
                             cov_type="approx")):
        if cand.llf > res.llf:
            res = cand
    names = list(mod.param_names)
    prm = dict(zip(names, res.params.tolist()))
    bse = dict(zip(names, res.bse.tolist()))
    ar = [prm[f"ar.L{i}"] for i in range(1, p + 1)]
    ma = [prm[f"ma.L{i}"] for i in range(1, q + 1)]
    sar = [prm[f"ar.S.L{m * i}"] for i in range(1, P + 1)]
    sma = [prm[f"ma.S.L{m * i}"] for i in range(1, Q + 1)]
    beta = [prm[f"x{i}"] for i in range(1, len(regs) + 1)]
    beta_se = [bse[f"x{i}"] for i in range(1, len(regs) + 1)]
    c = prm.get("intercept", 0.0)
    mean = c / ((1 - sum(ar)) * (1 - sum(sar)))

    # Forecast through u = y − Xβ with the fitted ARMA parameters.
    u = y - X @ np.array(beta)
    umod = SARIMAX(u, order=(p, d, q), seasonal_order=(P, D, Q, m), trend=trend, simple_differencing=True)
    uparams = [prm[k] for k in umod.param_names]
    ures = umod.filter(uparams)
    assert abs(ures.llf - res.llf) < 1e-8 * abs(res.llf), (name, ures.llf, res.llf)
    ufc = ures.get_forecast(H)
    delta = diff_poly(d, D, m)
    yf = (np.array(undifference(u, ufc.predicted_mean, delta)) + Xf @ np.array(beta)).tolist()

    if not const and (d or D):
        full = SARIMAX(y, exog=X, order=(p, d, q), seasonal_order=(P, D, Q, m), trend="n")
        fres = full.filter(res.params.tolist())
        alt = fres.get_forecast(H, exog=Xf).predicted_mean
        assert np.max(np.abs(alt - yf)) < 1e-4 * max(1.0, np.max(np.abs(yf))), (name, alt, yf)

    case = {
        "series": name, "regressors": regs, "order": [p, d, q], "seasonal": [P, D, Q, m], "constant": const,
        "ar": ar, "ma": ma, "sar": sar, "sma": sma, "mean": mean, "beta": beta, "beta_se": beta_se,
        "sigma2": prm["sigma2"], "loglik": float(res.llf), "aicc": float(res.aicc), "forecast": yf,
    }
    if d == 0 and D == 0:
        case["se"] = np.sqrt(ufc.var_pred_mean).tolist()
    out.append(case)

dest = root / "oracles/fixtures/arima_xreg.json"
dest.write_text(json.dumps({
    "generator": f"statsmodels {statsmodels.__version__}", "horizon": H,
    "series": {k: v.tolist() for k, v in SERIES.items()},
    "regressors": {k: v.tolist() for k, v in REGS.items()},
    "cases": out,
}, indent=1))
print(f"wrote {dest} ({len(out)} cases)")
for c in out:
    print(c["series"], c["order"], c["seasonal"], round(c["loglik"], 4), [round(b, 4) for b in c["beta"]],
          [round(s, 4) for s in c["beta_se"]])
