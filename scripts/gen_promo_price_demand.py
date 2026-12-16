"""Synthetic monthly unit sales of a consumer product driven by its shelf price (e44s04, promo-price-demand).

Writes, deterministically (Python's `random.Random(SEED)`; standard library only),
templates/data/promo-price-demand.csv — `month,price,units` for 72 months from 2019-01-01.
SYNTHETIC: not real sales. Model:
    price_t = LIST[year] · (1 − DISCOUNT_t)      LIST = 20.00, 20.50, 21.00, 21.50, 22.00, 22.50 for 2019–2024;
                                                 DISCOUNT_t = 10%, 15% or 20% (drawn) in June and November, else 0
    units_t = 5200 − 180·(price_t − 20) + u_t    u_t = 0.75·u_{t−1} + N(0, 120²), u_0 ~ N(0, 120² / (1 − 0.75²))
so the true price effect is −180 units per dollar and the leftover demand (competitor activity,
weather, distribution changes) is persistent, an AR(1) with φ = 0.75. Rounded to whole units.

Run:  python3 scripts/gen_promo_price_demand.py
"""
import datetime as dt
import math
import random
from pathlib import Path

SEED = 4404
OUT = Path(__file__).resolve().parent.parent / "templates" / "data" / "promo-price-demand.csv"
MONTHS = 72
LIST = [20.0 + 0.5 * k for k in range(6)]
PHI, SIGMA, SLOPE, BASE = 0.75, 120.0, -180.0, 5200.0

rng = random.Random(SEED)
u = rng.gauss(0, SIGMA / math.sqrt(1 - PHI**2))
rows = ["month,price,units"]
for t in range(MONTHS):
    month = dt.date(2019 + t // 12, t % 12 + 1, 1)
    discount = rng.choice([0.10, 0.15, 0.20]) if month.month in (6, 11) else 0.0
    price = round(LIST[t // 12] * (1 - discount), 2)
    u = PHI * u + rng.gauss(0, SIGMA)
    rows.append(f"{month.isoformat()},{price:.2f},{round(BASE + SLOPE * (price - 20) + u)}")
OUT.write_text("\n".join(rows) + "\n")
