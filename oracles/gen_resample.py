# /// script
# requires-python = ">=3.11"
# dependencies = ["pandas>=2.2", "numpy>=2.0"]
# ///
"""Frequency alignment oracle fixtures: pandas calendar resampling and as-of joins.

Resampling is `Series.resample(rule).agg(how)` with rules `D`, `W-<DAY>` (labelled by the
week's last day), `MS`, `QS` and `YS` (labelled by the first day), and `sum(min_count=1)` so
periods without values are missing, as in 8ball. As-of joins are
`pandas.merge_asof(direction="backward")`.

Run:  uv run --with pandas --with pyyaml python oracles/gen_resample.py
      → oracles/fixtures/resample.json
"""
import json
import math
from pathlib import Path

import numpy as np
import pandas as pd

rng = np.random.default_rng(20)


def series(dates, values):
    return pd.Series(values, index=pd.DatetimeIndex(dates), dtype="float64")


def iso(index):
    return [d.strftime("%Y-%m-%d") for d in index]


def plain(values):
    return [None if (v is None or (isinstance(v, float) and math.isnan(v))) else float(v) for v in values]


# Daily, spanning a leap day (2024-02-29), month and year ends; a missing June 2024 (empty
# month, empty weeks), missing values, and a duplicated day (first/last keep file order).
days = pd.date_range("2023-12-20", "2025-03-10", freq="D")
days = days[~((days >= "2024-06-01") & (days <= "2024-06-30"))]
vals = np.round(rng.normal(100, 15, len(days)), 2)
vals[rng.choice(len(days), 25, replace=False)] = np.nan
dates = list(days)
values = list(vals)
dup = dates.index(pd.Timestamp("2024-02-29"))
dates.insert(dup + 1, dates[dup])
values.insert(dup + 1, 7.25)
daily = series(dates, values)

# Business days with prices that sit at month ends (weekly and monthly from irregular input).
bdays = pd.bdate_range("2023-01-02", "2024-12-31")
business = series(bdays, np.round(rng.normal(50, 5, len(bdays)), 3))

# Weekly (Sunday) data, resampled to months, quarters and years.
weekly = series(pd.date_range("2022-01-02", "2024-12-29", freq="W-SUN"),
                np.round(rng.normal(1000, 80, 157), 1))

inputs = {"daily": daily, "business": business, "weekly": weekly}
rules = {
    "daily": ["D", "W-SUN", "W-MON", "W-WED", "W-SAT", "MS", "QS", "YS"],
    "business": ["W-SUN", "W-FRI", "MS", "QS", "YS"],
    "weekly": ["MS", "QS", "YS"],
}
names = {"D": "daily", "MS": "monthly", "QS": "quarterly", "YS": "yearly"}
weekdays = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"]
hows = ["sum", "mean", "first", "last", "max", "min"]

cases = []
for name, rs in rules.items():
    s = inputs[name]
    for rule in rs:
        for how in hows:
            r = s.resample(rule)
            out = r.sum(min_count=1) if how == "sum" else getattr(r, how)()
            week = rule.startswith("W-")
            cases.append({
                "input": name,
                "rule": rule,
                "to": "weekly" if week else names[rule],
                "week_end": weekdays.index(rule[2:]) if week else None,
                "how": how,
                "labels": iso(out.index),
                "values": plain(out.values),
            })

# As-of joins: each left date takes the latest right row on or before it.
monthly_left = pd.date_range("2023-11-01", "2025-06-01", freq="MS")
right_dates = sorted(pd.to_datetime(rng.choice(pd.date_range("2023-12-15", "2025-04-20"), 30, replace=False)))
right_dates.insert(10, right_dates[10])  # duplicate date: the later row wins
right_vals = list(np.round(rng.normal(3, 1, len(right_dates)), 3))
right_vals[4] = np.nan  # a missing value is taken as missing
joins = [
    ("monthly_on_irregular", monthly_left, right_dates, right_vals),
    ("weekly_on_monthly", pd.date_range("2024-01-07", "2024-06-30", freq="W-SUN"),
     list(pd.date_range("2023-12-01", "2024-05-01", freq="MS")), list(np.arange(6) * 1.5 + 0.25)),
    ("daily_on_weekly", pd.date_range("2024-02-20", "2024-03-20", freq="D"),
     list(pd.date_range("2024-02-25", "2024-03-17", freq="W-SUN")), [1.0, 2.0, 3.0, 4.0]),
]
as_of = []
for name, left, rd, rv in joins:
    merged = pd.merge_asof(pd.DataFrame({"date": left}), pd.DataFrame({"date": rd, "x": rv}),
                           on="date", direction="backward")
    as_of.append({
        "name": name,
        "on": iso(pd.DatetimeIndex(left)),
        "labels": iso(pd.DatetimeIndex(rd)),
        "values": plain(rv),
        "expected": plain(merged["x"].values),
    })

out = {
    "pandas": pd.__version__,
    "inputs": {k: {"labels": iso(v.index), "values": plain(v.values)} for k, v in inputs.items()},
    "resample": cases,
    "as_of": as_of,
}
path = Path(__file__).parent / "fixtures" / "resample.json"
path.write_text(json.dumps(out, separators=(",", ":")) + "\n")
print(f"wrote {path} ({len(cases)} resample cases, {len(as_of)} as-of joins)")
