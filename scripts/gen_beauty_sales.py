"""Synthetic weekly beauty sales histories for the estimate-from-data templates (e24).

Writes, deterministically (Python's `random.Random(SEED)`; standard library only):

- templates/data/us-retail-holidays.csv — gifting dates that move beauty sales, 2024–2026:
  Valentine's Day (Feb 14), Mother's Day (2nd Sunday of May), Black Friday (day after the 4th
  Thursday of November), Christmas Eve (Dec 24).
- templates/data/beauty-mascara-weekly-sales.csv — `week,price,promotion,depth,units` for 156
  weeks from Monday 2024-01-01 (beauty-trade-promotion-roi-estimated). Constant-elasticity
  demand, exactly the model `8ball estimate elasticity` fits with month seasonality and the
  holidays:
      ln(units) = ln(6000) + ELASTICITY·ln(price / 13.99) + DISPLAY·promotion
                  + MONTH[month] + HOLIDAY·holiday + N(0, 0.08²)
  TRUE: ELASTICITY = −2.8, DISPLAY (log feature/display effect) = 0.25, HOLIDAY = 0.15.
  Shelf price 13.49 in 2024, 13.99 from March 2025, 14.49 from March 2026; promotions of 1–3
  weeks at 15/20/25/30% off at least 5 weeks apart.
- templates/data/beauty-serum-weekly-sales.csv — `week,price,promotion,units` for 156 weeks
  (beauty-product-launch-estimated, the analogue serum). Additive baseline
      2000 + 4·t + MONTH_ADD[month] + N(0, 60²)   (t = 1, 2, …)
  multiplied by (1 + LIFT) in promoted weeks and by (1 + DIP[h]) in the h-th week after a
  promotion (pantry loading). TRUE: LIFT = 0.45 (every promotion: two weeks at 20% off),
  DIP = [−0.15, −0.05] (about −10% over the two weeks after), 9–14 weeks between promotions.

`8ball estimate` recovers these within its 95% intervals; the crate test
`estimates_recover_the_synthetic_truth` (crates/eightball-sim/tests/estimates.rs) checks it.

Run:  python3 scripts/gen_beauty_sales.py
"""
import datetime as dt
import math
import random
from pathlib import Path

SEED = 2024
DATA = Path(__file__).resolve().parent.parent / "templates" / "data"
START = dt.date(2024, 1, 1)
WEEKS = 156

ELASTICITY, DISPLAY, HOLIDAY = -2.8, 0.25, 0.15
MONTH = [-0.05, 0.05, 0.0, 0.0, 0.08, -0.04, -0.06, -0.03, 0.02, 0.03, 0.15, 0.25]
LIFT, DIP = 0.45, [-0.15, -0.05]
MONTH_ADD = [-150, 50, 0, 20, 120, -40, -80, -60, 30, 60, 250, 400]


def nth_weekday(year, month, weekday, n):
    d = dt.date(year, month, 1)
    d += dt.timedelta(days=(weekday - d.weekday()) % 7)
    return d + dt.timedelta(weeks=n - 1)


def holidays():
    out = []
    for y in (2024, 2025, 2026):
        out += [
            (dt.date(y, 2, 14), "Valentine's Day"),
            (nth_weekday(y, 5, 6, 2), "Mother's Day"),
            (nth_weekday(y, 11, 3, 4) + dt.timedelta(days=1), "Black Friday"),
            (dt.date(y, 12, 24), "Christmas Eve"),
        ]
    return sorted(out)


def holiday_weeks(dates):
    weeks = set()
    for d, _ in dates:
        k = (d - START).days // 7
        if 0 <= k < WEEKS:
            weeks.add(k)
    return weeks


def mascara(rng, hol):
    rows, last_end, w = [], -10, 0
    promo = [0.0] * WEEKS
    while w < WEEKS:
        if w - last_end > 5 and rng.random() < 0.25:
            length, depth = rng.choice([1, 2, 2, 3]), rng.choice([0.15, 0.20, 0.25, 0.30])
            for k in range(w, min(w + length, WEEKS)):
                promo[k] = depth
            last_end = w + length - 1
            w += length
        else:
            w += 1
    for k in range(WEEKS):
        day = START + dt.timedelta(weeks=k)
        shelf = 13.49 if day < dt.date(2025, 3, 3) else 13.99 if day < dt.date(2026, 3, 2) else 14.49
        depth = promo[k]
        price = round(shelf * (1 - depth), 2)
        on = 1 if depth > 0 else 0
        h = 1 if k in hol else 0
        log_u = (math.log(6000) + ELASTICITY * math.log(price / 13.99) + DISPLAY * on
                 + MONTH[day.month - 1] + HOLIDAY * h + rng.gauss(0, 0.08))
        rows.append(f"{day.isoformat()},{price:.2f},{on},{depth:.2f},{round(math.exp(log_u))}")
    return "week,price,promotion,depth,units\n" + "\n".join(rows) + "\n"


def serum(rng):
    promo = [False] * WEEKS
    w = rng.randint(4, 8)
    while w + 1 < WEEKS:
        promo[w] = promo[w + 1] = True
        w += 2 + rng.randint(9, 14)
    rows = []
    for k in range(WEEKS):
        day = START + dt.timedelta(weeks=k)
        base = 2000 + 4 * (k + 1) + MONTH_ADD[day.month - 1] + rng.gauss(0, 60)
        factor = 1 + LIFT if promo[k] else 1.0
        for h, dip in enumerate(DIP, start=1):
            if not promo[k] and k - h >= 0 and promo[k - h] and not any(promo[k - h + 1:k]):
                factor = 1 + dip
        price = 27.20 if promo[k] else 34.00
        rows.append(f"{day.isoformat()},{price:.2f},{int(promo[k])},{round(base * factor)}")
    return "week,price,promotion,units\n" + "\n".join(rows) + "\n"


def main():
    rng = random.Random(SEED)
    hol = holidays()
    (DATA / "us-retail-holidays.csv").write_text(
        "date,holiday\n" + "".join(f"{d.isoformat()},{name}\n" for d, name in hol))
    (DATA / "beauty-mascara-weekly-sales.csv").write_text(mascara(rng, holiday_weeks(hol)))
    (DATA / "beauty-serum-weekly-sales.csv").write_text(serum(rng))
    print("wrote", DATA / "us-retail-holidays.csv", DATA / "beauty-mascara-weekly-sales.csv",
          DATA / "beauty-serum-weekly-sales.csv")


if __name__ == "__main__":
    main()
