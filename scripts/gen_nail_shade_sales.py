"""Synthetic weekly sales of a nail polish brand's core shade range (e39, nail-shade-seasonality-inventory).

Writes, deterministically (Python's `random.Random(SEED)`; standard library only),
templates/data/nail-core-shades-weekly-sales-synthetic.csv — `week,units`: 156 weeks from Monday
2023-03-06, units sold of the 40 core shades across the brand's retail doors. SYNTHETIC: not
real sales. Model:
    units = (2400 + 4·t) · (1 + 0.30·sin(2π·(t − 4) / 52) + 0.15·[week in Dec 1–24]) · (1 + N(0, 0.05²))
(t = 0, 1, …): a slow trend, a spring–summer peak (open-toe season), a pre-Christmas gifting
bump and noise.

Run:  python3 scripts/gen_nail_shade_sales.py
"""
import datetime as dt
import math
import random
from pathlib import Path

SEED = 3904
OUT = Path(__file__).resolve().parent.parent / "templates" / "data" / "nail-core-shades-weekly-sales-synthetic.csv"
START = dt.date(2023, 3, 6)
WEEKS = 156

rng = random.Random(SEED)
rows = ["week,units"]
for t in range(WEEKS):
    week = START + dt.timedelta(weeks=t)
    gifting = 0.15 if week.month == 12 and week.day <= 24 else 0.0
    season = 1 + 0.30 * math.sin(2 * math.pi * (t - 4) / 52) + gifting
    units = (2400 + 4 * t) * season * (1 + rng.gauss(0, 0.05))
    rows.append(f"{week.isoformat()},{round(units)}")
OUT.write_text("\n".join(rows) + "\n")
