# /// script
# requires-python = ">=3.11"
# dependencies = ["pandas>=2.2", "numpy>=2.0"]
# ///
"""Data preparation oracle fixtures: every `prepare:` step kind against pandas.

Each case is an input CSV, the steps as written in a model (`data.<name>.prepare`) and the
table pandas produces, plus rows in → out per step. The pandas equivalents:

  compute       DataFrame.eval (IF → numpy.where); non-finite results are missing
  recode        Series.map with a default (map), pandas.cut(right=True) (bins)
  filter        boolean indexing; missing never matches (`not_in` keeps only non-missing)
  sort          sort_values(kind="stable", na_position="last")
  aggregate     groupby(sort=False, dropna=False).agg (sum with min_count=1; first/last skip NaN)
  pivot_wider   pivot, rows and columns in first-seen order
  pivot_longer  melt (column by column)
  rename, select, drop_missing (dropna), fill_missing (fillna / ffill / bfill / mean)

Run:  uv run --with pandas --with pyyaml python oracles/gen_prepare.py
      → oracles/fixtures/prepare.json
"""
import io
import json
import math
from pathlib import Path

import numpy as np
import pandas as pd

SALES = """region,store,month,units,price,cost,channel
West,w1,2024-01,10,2.5,1.5,online
East,e1,2024-01,,3.0,2.0,store
West,w2,2024-01,7,2.5,,online
East,e1,2024-02,12,3.0,2.0,
West,w1,2024-02,10,2.75,1.5,store
North,n1,2024-02,3,4.0,3.5,online
,x1,2024-03,5,1.0,0.5,store
West,w2,2024-03,10,2.5,1.0,online
East,e2,2024-03,8,,2.0,store
North,n1,2024-03,,4.0,3.0,online
East,e3,2024-03,0,2.0,2.5,store
West,w3,2024-03,25,1.5,1.0,
"""

WIDE = """store,2023,2024,2025,note
a,1.5,2,,x
b,,3.25,4,y
c,7,8,9,
"""

INPUTS = {"sales": SALES, "wide": WIDE}


def read(name):
    return pd.read_csv(io.StringIO(INPUTS[name]))


def plain(v):
    if v is None or (isinstance(v, float) and (math.isnan(v) or math.isinf(v))):
        return None
    if isinstance(v, (bool, np.bool_)):
        return float(v)
    if isinstance(v, (int, float, np.integer, np.floating)):
        return None if not np.isfinite(v) else float(v)
    if v is pd.NA or v is pd.NaT:
        return None
    return str(v)


def table(df):
    return {
        "columns": [str(c) for c in df.columns],
        "rows": [[plain(v) for v in row] for row in df.itertuples(index=False, name=None)],
    }


def first_seen(values):
    out = []
    for v in values:
        if not any((v == o) or (pd.isna(v) and pd.isna(o)) for o in out):
            out.append(v)
    return out


def finite(s):
    return s.replace([np.inf, -np.inf], np.nan)


# Each step: (model syntax, pandas function).
def compute(name, expr, f):
    return ({"compute": {"name": name, "expr": expr}}, lambda d: d.assign(**{name: finite(f(d).astype(float))}))


def recode_map(column, mapping, default=None, name=None):
    step = {"column": column, "map": mapping}
    if default is not None:
        step["default"] = default
    if name is not None:
        step["name"] = name

    def f(d):
        s = d[column]
        keys = s.map(lambda v: None if pd.isna(v) else (str(int(v)) if isinstance(v, float) and v.is_integer() else str(v)))
        out = [np.nan if pd.isna(v) else mapping.get(k, default if default is not None else v)
               for v, k in zip(s, keys)]
        return d.assign(**{name or column: pd.Series(out, index=d.index, dtype=object)})

    return ({"recode": step}, f)


def recode_bins(column, edges, labels, default=None):
    step = {"column": column, "bins": edges, "labels": labels}
    if default is not None:
        step["default"] = default

    def f(d):
        cut = pd.cut(d[column], bins=edges, labels=labels, right=True).astype(object)
        out = [np.nan if pd.isna(v) else (c if not pd.isna(c) else (default if default is not None else np.nan))
               for v, c in zip(d[column], cut)]
        return d.assign(**{column: pd.Series(out, index=d.index, dtype=object)})

    return ({"recode": step}, f)


def filter_expr(expr, f):
    return ({"filter": {"expr": expr}}, lambda d: d[f(d).fillna(False).astype(bool)])


def filter_column(column, test, values):
    def f(d):
        s = d[column]
        if test == "equals":
            keep = s == values
        elif test == "in":
            keep = s.isin(values)
        else:
            keep = s.notna() & ~s.isin(values)
        return d[keep]

    return ({"filter": {"column": column, test: values}}, f)


def sort(by, descending=False):
    step = {"by": by}
    if descending:
        step["descending"] = True
    return ({"sort": step}, lambda d: d.sort_values(by, ascending=not descending, kind="stable", na_position="last"))


def aggregate(by, columns):
    def f(d):
        g = d.groupby(by, sort=False, dropna=False)
        out = {}
        for name, (col, how) in columns.items():
            if how == "sum":
                out[name] = g[col].sum(min_count=1)
            else:
                out[name] = getattr(g[col], how)()
        return pd.DataFrame(out).reset_index()

    return ({"aggregate": {"by": by, "columns": {k: {"column": c, "how": h} for k, (c, h) in columns.items()}}}, f)


def pivot_wider(id, names_from, values_from):
    ids = id if isinstance(id, list) else [id]

    def f(d):
        p = d.pivot(index=ids, columns=names_from, values=values_from)
        rows = first_seen(list(d[ids].itertuples(index=False, name=None)))
        names = first_seen(list(d[names_from]))
        p = p.reindex(index=pd.MultiIndex.from_tuples(rows, names=ids) if len(ids) > 1 else [r[0] for r in rows],
                      columns=names)
        p.columns = [str(c) for c in p.columns]
        out = p.reset_index()
        if len(ids) == 1:
            out = out.rename(columns={"index": ids[0]})
        return out

    return ({"pivot_wider": {"id": id, "names_from": names_from, "values_from": values_from}}, f)


def pivot_longer(id, names_to, values_to, columns=None):
    ids = id if isinstance(id, list) else [id]
    step = {"id": id, "names_to": names_to, "values_to": values_to}
    if columns is not None:
        step["columns"] = columns
    return ({"pivot_longer": step},
            lambda d: d.melt(id_vars=ids, value_vars=columns, var_name=names_to, value_name=values_to))


def rename(m):
    return ({"rename": m}, lambda d: d.rename(columns=m))


def select(cols):
    return ({"select": cols}, lambda d: d[cols])


def drop_missing(columns=None):
    return ({"drop_missing": {} if columns is None else {"columns": columns}}, lambda d: d.dropna(subset=columns))


def fill(column, value=None, method=None):
    step = {"column": column}
    if value is not None:
        step["value"] = value
    else:
        step["method"] = method

    def f(d):
        s = d[column]
        if value is not None:
            s = s.astype(object).where(s.notna(), value)
        elif method == "previous":
            s = s.ffill()
        elif method == "next":
            s = s.bfill()
        else:
            s = s.fillna(s.mean())
        return d.assign(**{column: s})

    return ({"fill_missing": step}, f)


CASES = {
    "compute_margin": ("sales", [compute("margin", "(price - cost) / price", lambda d: d.eval("(price - cost) / price"))]),
    "compute_revenue_replaces": ("sales", [compute("units", "units * price", lambda d: d.eval("units * price"))]),
    "compute_if": ("sales", [compute("big", "IF(units > 8, 1, 0)", lambda d: pd.Series(np.where(d.units > 8, 1.0, 0.0), index=d.index))]),
    "compute_divide_by_zero": ("sales", [compute("ratio", "units / (price - 2.5)", lambda d: d.eval("units / (price - 2.5)"))]),
    "recode_map_default": ("sales", [recode_map("region", {"West": "W", "East": "E"}, default="other")]),
    "recode_map_keep_name": ("sales", [recode_map("region", {"West": 1, "East": 2}, name="region_code")]),
    "recode_map_numbers": ("sales", [recode_map("units", {"10": "ten", "0": "zero"})]),
    "recode_bins_default": ("sales", [recode_bins("units", [0, 5, 10, 20], ["low", "mid", "high"], default="out")]),
    "recode_bins_missing": ("sales", [recode_bins("price", [1, 2.5, 4], [1, 2])]),
    "filter_gt": ("sales", [filter_expr("units > 7", lambda d: d.units > 7)]),
    "filter_ne_keeps_missing": ("sales", [filter_expr("units <> 10", lambda d: d.units != 10)]),
    "filter_and": ("sales", [filter_expr("AND(units >= 5, price < 3)", lambda d: (d.units >= 5) & (d.price < 3))]),
    "filter_equals": ("sales", [filter_column("region", "equals", "West")]),
    "filter_in": ("sales", [filter_column("region", "in", ["West", "North"])]),
    "filter_not_in": ("sales", [filter_column("region", "not_in", ["West"])]),
    "sort_text_ties": ("sales", [sort(["region"])]),
    "sort_text_descending": ("sales", [sort(["region"], descending=True)]),
    "sort_numbers_descending_ties": ("sales", [sort(["units"], descending=True)]),
    "sort_multi_key": ("sales", [sort(["region", "units"])]),
    "sort_multi_key_descending": ("sales", [sort(["month", "price"], descending=True)]),
    "aggregate_one_key": ("sales", [aggregate(["region"], {
        "total": ("units", "sum"), "avg_price": ("price", "mean"), "n": ("units", "count"),
        "first_store": ("store", "first"), "last_channel": ("channel", "last"), "med": ("units", "median"),
        "lo": ("price", "min"), "hi": ("cost", "max")})]),
    "aggregate_multi_key": ("sales", [aggregate(["region", "channel"], {
        "units": ("units", "sum"), "rows": ("store", "count"), "cost": ("cost", "median")})]),
    "pivot_wider_one_id": ("sales", [pivot_wider("store", "month", "units")]),
    "pivot_wider_two_ids": ("sales", [pivot_wider(["region", "store"], "month", "price")]),
    "pivot_longer_columns": ("wide", [pivot_longer(["store"], "year", "value", columns=["2023", "2024", "2025"])]),
    "pivot_longer_all_except": ("wide", [pivot_longer("store", "field", "value")]),
    "pivot_round_trip": ("wide", [pivot_longer(["store", "note"], "year", "value"), pivot_wider("store", "year", "value")]),
    "rename": ("sales", [rename({"units": "qty", "price": "unit_price"})]),
    "select": ("sales", [select(["month", "store", "units"])]),
    "drop_missing_any": ("sales", [drop_missing()]),
    "drop_missing_columns": ("sales", [drop_missing(["units", "price"])]),
    "fill_value": ("sales", [fill("units", value=0), fill("channel", value="unknown")]),
    "fill_previous_next_mean": ("sales", [fill("price", method="previous"), fill("cost", method="next"), fill("units", method="mean")]),
    "pipeline": ("sales", [
        compute("revenue", "units * price", lambda d: d.eval("units * price")),
        filter_expr("revenue > 20", lambda d: d.revenue > 20),
        aggregate(["region"], {"revenue": ("revenue", "sum"), "stores": ("store", "count")}),
        sort(["revenue"], descending=True),
    ]),
}

cases = []
for name, (input_name, steps) in CASES.items():
    d = read(input_name)
    counts = []
    for _, f in steps:
        before = len(d)
        d = f(d)
        counts.append([before, len(d)])
    cases.append({"name": name, "input": input_name, "steps": [s for s, _ in steps], "counts": counts, **table(d)})

kinds = {next(iter(s)) for c in cases for s in c["steps"]}
assert kinds == {"compute", "recode", "filter", "sort", "aggregate", "pivot_wider", "pivot_longer",
                 "rename", "select", "drop_missing", "fill_missing"}, kinds
out = {"pandas": pd.__version__, "inputs": INPUTS, "cases": cases}
path = Path(__file__).parent / "fixtures" / "prepare.json"
path.write_text(json.dumps(out, indent=1) + "\n")
print(f"wrote {path} ({len(cases)} cases)")
