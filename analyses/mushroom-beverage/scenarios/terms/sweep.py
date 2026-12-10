#!/usr/bin/env python3
"""Trade-term negotiation sweep on the distributor route.

For every combo of distributor margin x retailer margin x trade spend x freight, at COGS $1.50
and $1.20, and launch budgets $100k / $250k:
  * closed-form minimum SRP for the $0.25 retail floor
        srp_min = (floor + cogs + freight) / ((1 - rm) * (1 - dm) * (1 - trade - deductions))
  * a variant of base.8ball.yaml (only those inputs changed) is validated and optimized with seed 1.
Writes grid/*.8ball.yaml, grid/*.opt.json and sweep.csv. Nothing else in the model changes.
"""
import csv, itertools, json, math, re, subprocess, pathlib

B = "/Users/tylerkrebs/workspace/8ball/target/release/8ball"
HERE = pathlib.Path(__file__).parent
BASE = (HERE / "base.8ball.yaml").read_text()
GRID = HERE / "grid"
GRID.mkdir(exist_ok=True)
FLOOR, DEDUCTIONS = 0.25, 0.02  # base model values (contribution floor, deductions_rate)


def set_input(text, name, value):
    # replace "  name: <value>" keeping any trailing comment; fail loudly if the input is missing
    new, n = re.subn(rf"^(  {name}: )[0-9.]+", rf"\g<1>{value}", text, flags=re.M)
    assert n == 1, name
    return new


def srp_min(cogs, dm, rm, ts, fr):
    return (FLOOR + cogs + fr) / ((1 - rm) * (1 - dm) * (1 - ts - DEDUCTIONS))


def grid_ceil(x):  # the decision grid is 2.99 + 0.10k
    return round(2.99 + 0.10 * max(0, math.ceil(round((x - 2.99) / 0.10, 9))), 2)


# self-check: base terms reproduce RESULTS.md ($5.27 floor SRP)
assert abs(srp_min(1.50, 0.25, 0.40, 0.20, 0.10) - 5.27) < 0.005

rows = []
for cogs, budget, dm, rm, ts, fr in itertools.product(
        (1.50, 1.20), (100000, 250000), (.15, .20, .25, .30), (.30, .35, .40), (.10, .15, .20), (.05, .10)):
    tag = f"c{cogs:.2f}_b{budget}_dm{dm:.2f}_rm{rm:.2f}_ts{ts:.2f}_fr{fr:.2f}"
    text = BASE
    for k, v in (("cogs", cogs), ("launch_marketing_budget", budget), ("distributor_margin", dm),
                 ("retailer_margin", rm), ("trade_spend", ts), ("freight_per_can", fr)):
        text = set_input(text, k, v)
    path = GRID / f"{tag}.8ball.yaml"
    path.write_text(text)
    subprocess.run([B, "validate", str(path)], check=True, capture_output=True)
    # exit 1 = "no feasible solution" (still valid JSON); anything else is a real error
    r = subprocess.run([B, "optimize", str(path), "--seed", "1", "--json"], capture_output=True, text=True)
    assert r.returncode in (0, 1) and r.stdout, (tag, r.stderr)
    out = r.stdout
    (GRID / f"{tag}.opt.json").write_text(out)
    d = json.loads(out)
    # "best" is a 0-based index into candidates (absent when nothing is feasible)
    best = d["candidates"][d["best"]] if "best" in d else None
    assert best is None or best["feasible"], tag
    s = srp_min(cogs, dm, rm, ts, fr)
    rows.append(dict(cogs=cogs, budget=budget, dm=dm, rm=rm, ts=ts, fr=fr,
                     srp_min=round(s, 3), srp_grid=grid_ceil(s) if s <= 4.99 else "",
                     feasible=best is not None,
                     retail=best and best["decisions"]["retail_srp"],
                     dtc=best and best["decisions"]["dtc_price_per_can"],
                     amazon=best and best["decisions"]["amazon_price_per_can"],
                     cans=best and best["objectives"][0],
                     p_breakeven=best and best["requirements"][0],
                     p_velocity=best and best["requirements"][1]))

with open(HERE / "sweep.csv", "w", newline="") as f:
    w = csv.DictWriter(f, fieldnames=rows[0].keys())
    w.writeheader()
    w.writerows(rows)
print(sum(r["feasible"] for r in rows), "feasible of", len(rows))
