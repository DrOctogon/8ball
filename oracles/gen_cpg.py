# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy>=2.2", "statsmodels>=0.14", "pandas>=2.2"]
# ///
"""CPG analytics oracle fixtures (e24): price elasticity and promotion lift on the synthetic
weekly beauty sales in templates/data (scripts/gen_beauty_sales.py).

- Design, built here with pandas as 8ball builds it: rows in file order; `month` = calendar
  month ("01".."12") and `week` = ISO week (`dt.isocalendar().week`, "01".."53") of the `week`
  date, treatment coded against the first level in sorted order (`month[T.02]`, as patsy);
  `holiday` = 1 in a week (Monday + 6 days) that contains a date of
  templates/data/us-retail-holidays.csv; `trend` = 1, 2, … (row number); `promotion` = 1 where
  the flag is non-zero.
- Elasticity: `statsmodels.OLS(log(units), [Intercept, log_price, promotion?, depth?,
  season dummies?, holiday?])`; coefficients with standard errors, t, p and 95% CIs, R²,
  adjusted R², F, residual SE.
- Lift: OLS of units on [Intercept, trend?, season dummies?, holiday?] over the clean weeks (not
  promoted and not within `dip_periods` after a promotion), `predict` for every week; per
  promotion (run of consecutive promoted weeks) lift = Σ units / Σ baseline − 1, dip the same
  over the next min(dip_periods, weeks before the next promotion) weeks; averages are the mean
  over promotions with a t interval (`scipy`-free: `statsmodels` `DescrStatsW.tconfint_mean`).

Run:  uv run --with statsmodels --with pandas --with numpy python oracles/gen_cpg.py
      → oracles/fixtures/cpg.json
"""
import json
from pathlib import Path

import numpy as np
import pandas as pd
import statsmodels
import statsmodels.api as sm
from statsmodels.stats.weightstats import DescrStatsW

ROOT = Path(__file__).resolve().parent.parent
HOLIDAYS = "templates/data/us-retail-holidays.csv"


def season(df, kind):
    d = pd.to_datetime(df["week"])
    if kind == "month":
        return d.dt.month.map(lambda m: f"{m:02d}")
    return d.dt.isocalendar().week.astype(int).map(lambda w: f"{w:02d}")


def holiday_flags(df):
    days = pd.to_datetime(pd.read_csv(ROOT / HOLIDAYS)["date"])
    starts = pd.to_datetime(df["week"])
    return np.array([float(any((h >= s) and (h < s + pd.Timedelta(days=7)) for h in days)) for s in starts])


def design(df, terms, seasonality, holidays):
    cols, names = [np.ones(len(df))], ["Intercept"]
    for name, values in terms:
        cols.append(np.asarray(values, float))
        names.append(name)
    if seasonality:
        s = season(df, seasonality).to_numpy()
        for lv in sorted(set(s))[1:]:
            cols.append((s == lv).astype(float))
            names.append(f"{seasonality}[T.{lv}]")
    if holidays:
        cols.append(holiday_flags(df))
        names.append("holiday")
    return np.column_stack(cols), names


def table(res, names):
    ci = res.conf_int(0.05)
    return [{"term": n, "estimate": float(res.params[i]), "std_error": float(res.bse[i]),
             "statistic": float(res.tvalues[i]), "p_value": float(res.pvalues[i]),
             "ci_low": float(ci[i][0]), "ci_high": float(ci[i][1])} for i, n in enumerate(names)]


def fit_summary(res, names):
    return {"coefficients": table(res, names), "r2": float(res.rsquared), "adj_r2": float(res.rsquared_adj),
            "f": float(res.fvalue), "f_p_value": float(res.f_pvalue), "sigma": float(np.sqrt(res.scale)),
            "df_resid": float(res.df_resid), "n": int(res.nobs)}


def elasticity(case):
    df = pd.read_csv(ROOT / case["file"])
    terms = [("log_price", np.log(df[case["price"]]))]
    if case.get("promotion"):
        terms.append(("promotion", (df[case["promotion"]] != 0).astype(float)))
    if case.get("depth"):
        terms.append(("depth", df[case["depth"]]))
    X, names = design(df, terms, case.get("seasonality"), case.get("holidays"))
    res = sm.OLS(np.log(df[case["units"]].to_numpy(float)), X).fit()
    return fit_summary(res, names)


def average(v):
    if len(v) < 2:
        return None
    d = DescrStatsW(np.asarray(v))
    lo, hi = d.tconfint_mean(0.05)
    return {"estimate": float(d.mean), "std_error": float(d.std_mean), "df": len(v) - 1.0,
            "ci_low": float(lo), "ci_high": float(hi), "n": len(v)}


def lift(case):
    df = pd.read_csv(ROOT / case["file"])
    n, dip = len(df), case.get("dip_periods", 0)
    promoted = (df[case["promotion"]] != 0).to_numpy()
    runs = []
    for i in np.flatnonzero(promoted):
        if runs and runs[-1][1] + 1 == i:
            runs[-1][1] = i
        else:
            runs.append([i, i])
    clean = ~promoted
    for _, end in runs:
        clean[end + 1:end + 1 + dip] = False
    terms = [("trend", np.arange(1, n + 1))] if case.get("trend", True) else []
    X, names = design(df, terms, case.get("seasonality"), case.get("holidays"))
    y = df[case["units"]].to_numpy(float)
    res = sm.OLS(y[clean], X[clean]).fit()
    base = res.predict(X)
    promos = []
    for k, (s, e) in enumerate(runs):
        nxt = runs[k + 1][0] if k + 1 < len(runs) else n
        post = min(dip, nxt - e - 1)
        p = {"start": df["week"][s], "end": df["week"][e], "periods": int(e - s + 1),
             "units": float(y[s:e + 1].sum()), "baseline": float(base[s:e + 1].sum()),
             "lift": float(y[s:e + 1].sum() / base[s:e + 1].sum() - 1), "dip_periods": int(post)}
        if post:
            p["dip"] = float(y[e + 1:e + 1 + post].sum() / base[e + 1:e + 1 + post].sum() - 1)
        promos.append(p)
    return {"promotions": promos, "average_lift": average([p["lift"] for p in promos]),
            "average_dip": average([p["dip"] for p in promos if "dip" in p]),
            "baseline": fit_summary(res, names), "baseline_periods": int(clean.sum())}


MASCARA = "templates/data/beauty-mascara-weekly-sales.csv"
SERUM = "templates/data/beauty-serum-weekly-sales.csv"
elasticity_cases = [
    {"file": MASCARA, "units": "units", "price": "price"},
    {"file": MASCARA, "units": "units", "price": "price", "promotion": "promotion", "seasonality": "month",
     "holidays": HOLIDAYS},
    # Week dummies absorb these holidays (each falls in the same ISO week every year), so no holidays here.
    {"file": MASCARA, "units": "units", "price": "price", "promotion": "promotion", "depth": "depth",
     "seasonality": "week"},
]
lift_cases = [
    {"file": SERUM, "units": "units", "promotion": "promotion", "seasonality": "month", "dip_periods": 2},
    {"file": SERUM, "units": "units", "promotion": "promotion", "trend": False, "seasonality": "month"},
    {"file": MASCARA, "units": "units", "promotion": "promotion", "seasonality": "month", "holidays": HOLIDAYS,
     "dip_periods": 1},
]
out = ROOT / "oracles" / "fixtures" / "cpg.json"
out.write_text(json.dumps({
    "versions": {"statsmodels": statsmodels.__version__, "pandas": pd.__version__, "numpy": np.__version__},
    "elasticity": [{"case": c, "expected": elasticity(c)} for c in elasticity_cases],
    "lift": [{"case": c, "expected": lift(c)} for c in lift_cases],
}, indent=1) + "\n")
print(f"{len(elasticity_cases)} elasticity, {len(lift_cases)} lift → {out}")
