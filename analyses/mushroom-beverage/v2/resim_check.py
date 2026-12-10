"""Self-check: re-implement plan.8ball.yaml month by month in plain Python and compare against the CLI's
trials.csv (assumption draws + outputs). Exercises FIFO COGS, 10k runs, cash at production and DTC cohorts.
Usage: 8ball run plan.8ball.yaml --seed 1 --decision dtc_acquisition_per_month=5000 \
         --decision dtc_price_per_can=3.5 --out /tmp/v2out
       python3 resim_check.py /tmp/v2out/trials.csv 5000 3.5 4.5"""
import csv, math, sys

path, spend, dtc_p, amz_p = sys.argv[1], float(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4])
RUN, C1, C2, SRP = 10000, 1.30, 0.90, 3.49
whole = SRP * 0.65
sd_net = whole * 0.83 - 0.10
dist_net = whole * 0.75 * 0.83 - 0.10
dtc_net = dtc_p * 0.971 - 4.30 / 12
amz_net = amz_p * 0.67 - 9.30 / 12


def sim(t):
    e, v = t["elasticity"], t["base_velocity"]
    exp_share = 0 if v < 1.5 else min(1, v / 3.0)
    new = spend / (t["cac"] * (dtc_p / 3.0) ** (-e))
    amz = 12 * t["amazon_base_packs"] * (amz_p / 2.25) ** e
    rep = prev_new = prev_doors = inv = cum = cum_prod = 0.0
    profit = cash = min_cash = 0.0
    sellout = 0
    shortfall_units = [0.0, 0.0, 0.0, 0.0]
    for m in range(1, 19):
        ramp = 0 if m < 7 else (1 if m >= 12 else (m - 6) / 6)
        doors = t["self_dist_doors"] + (t["target_doors"] - t["self_dist_doors"]) * exp_share * ramp
        retail = doors * v * 4.33
        rep = rep * t["repeat_retention"] + prev_new * t["repeat_share"]
        prev_new = new
        dtc = 12 * (new + rep)
        sold = retail + dtc + amz
        first = min(cum + sold, RUN) - min(cum, RUN)
        cum += sold
        if cum < RUN:
            sellout = m
        cogs = C1 * first + C2 * (sold - first)
        for i, u in enumerate([retail if m < 7 else 0, retail if m >= 7 else 0, dtc, amz]):
            shortfall_units[i] += first * u / sold
        need = sold * 2
        runs = 0 if inv >= need else math.ceil((need - inv) / RUN)
        produced = runs * RUN
        inv = inv + produced - sold
        first_prod = min(cum_prod + produced, RUN) - min(cum_prod, RUN)
        cum_prod += produced
        prod_cost = C1 * first_prod + C2 * (produced - first_prod)
        retail_net = retail * (sd_net - t["self_dist_cost"]) if m < 7 else retail * dist_net
        mp = (retail_net + dtc * (dtc_net - t["dtc_ship_per_pack"] / 12) + amz * amz_net - cogs - 0.01 * inv
              - spend - (doors - prev_doors) * 28.5 - 1500)
        prev_doors = doors
        profit += mp
        cash += mp + cogs - prod_cost
        min_cash = min(min_cash, cash)
    planned = [sd_net - 0.30 - C1, dist_net - C1, dtc_net - 14 / 12 - C1, amz_net - C1]
    shortfall = sum(u * max(0, 0.25 - c) for u, c in zip(shortfall_units, planned))
    return dict(cumulative_profit_m18=profit, peak_cash_need=max(0, -min_cash), first_run_sellout_month=sellout + 1,
                first_run_floor_shortfall=shortfall, dtc_first_run_cans=shortfall_units[2], total_units=cum)


worst = {}
n = 0
for row in csv.DictReader(open(path)):
    t = {k: float(x) for k, x in row.items()}
    for k, val in sim(t).items():
        worst[k] = max(worst.get(k, 0), abs(val - t[k]))
    n += 1
print(f"{n} trials; max abs diff per output:", {k: round(x, 6) for k, x in worst.items()})
assert all(x < 1e-6 * 1e3 for x in worst.values()), "mismatch"
print("OK")
