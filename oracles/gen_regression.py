# /// script
# requires-python = ">=3.11"
# dependencies = ["statsmodels>=0.14", "numpy>=2.0"]
# ///
"""Multiple linear regression oracle fixtures from statsmodels OLS.

Synthetic monthly data in the shape of Crystal Ball Predictor's Toledo Gas tutorial: usage
driven by occupancy permits (lagged one month), temperature and price, plus a pure-noise
regressor that stepwise regression should leave out.

Run:  python oracles/gen_regression.py   → oracles/fixtures/regression.json
"""
import json
from pathlib import Path

import numpy as np
import statsmodels
import statsmodels.api as sm
from statsmodels.stats.outliers_influence import variance_inflation_factor
from statsmodels.stats.stattools import durbin_watson

rng = np.random.default_rng(11)
n = 72
t = np.arange(n)
temp = 50 + 22 * np.sin(2 * np.pi * (t - 3) / 12) + rng.normal(0, 3, n)
permits = 40 + 0.3 * t + rng.normal(0, 4, n)
price = 6 + 0.02 * t + rng.normal(0, 0.3, n)
noise = rng.normal(0, 1, n)
lag = 1
permits_l = np.r_[np.nan, permits[:-1]]
usage = 9000 - 85 * temp + 30 * permits_l - 250 * price + rng.normal(0, 150, n)
usage[0] = 9000 - 85 * temp[0] + 30 * permits[0] - 250 * price[0]

rows = slice(lag, n)
X = np.column_stack([permits_l[rows], temp[rows], price[rows], noise[rows]])
names = ["permits_lag1", "temperature", "price", "noise"]
Xc = sm.add_constant(X)
res = sm.OLS(usage[rows], Xc).fit()
vif = [variance_inflation_factor(Xc, i) for i in range(1, Xc.shape[1])]
res_nc = sm.OLS(usage[rows], X).fit()

out = {
    "generator": f"statsmodels {statsmodels.__version__}",
    "series": {"usage": usage.tolist(), "permits": permits.tolist(), "temperature": temp.tolist(),
               "price": price.tolist(), "noise": noise.tolist()},
    "lags": {"permits": 1, "temperature": 0, "price": 0, "noise": 0},
    "with_constant": {
        "names": ["const"] + names, "coef": res.params.tolist(), "se": res.bse.tolist(),
        "t": res.tvalues.tolist(), "p": res.pvalues.tolist(), "r2": res.rsquared, "adj_r2": res.rsquared_adj,
        "f": res.fvalue, "f_p": res.f_pvalue, "sigma": float(np.sqrt(res.scale)), "vif": vif,
        "dw": float(durbin_watson(res.resid)), "n": int(res.nobs),
    },
    "no_constant": {"names": names, "coef": res_nc.params.tolist(), "se": res_nc.bse.tolist(),
                    "r2": res_nc.rsquared},
}
dest = Path(__file__).resolve().parent / "fixtures/regression.json"
dest.write_text(json.dumps(out, indent=1))
print(f"wrote {dest}")
print(res.summary().tables[1])
