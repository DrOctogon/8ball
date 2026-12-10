#!/usr/bin/env python3
"""Two-product model: the audited v2 plan plus a coffee mushroom elixir launched in month 7.
Builds two-sku.8ball.yaml from ../plan-closest.8ball.yaml by exact-string edits (so the audited
single-product logic is reused unchanged), runs the scenarios, and checks every trial against an
independent month-by-month re-implementation in plain Python.
Run: python3 build.py   (writes two-sku.8ball.yaml, results.json; variants and trials land in work/)"""
import csv, json, math, pathlib, subprocess

HERE = pathlib.Path(__file__).parent
CLI = str(HERE / "../../../../target/release/8ball")
BASE = (HERE / "../plan-closest.8ball.yaml").read_text()
WORK = HERE / "work"
WORK.mkdir(exist_ok=True)

EDITS = [
    # --- inputs (owner facts: same can, same COGS tiers and 10k MOQ, $3.49 shelf, launch 6 months in) ---
    ("  monthly_overhead: 1500 # insurance, software, admin; founder unpaid (inference)\n",
     "  monthly_overhead: 1500 # insurance, software, admin; founder unpaid (inference)\n"
     "  # --- Coffee mushroom elixir: second SKU (owner: same can, COGS tiers and MOQ; $3.49 shelf) ---\n"
     "  coffee_launch_month: 7 # six months after the first drink (owner)\n"
     "  coffee_amazon_share: 1.0 # coffee's Amazon demand vs its retail-ratio demand; 0 = stores only (assumption, no data)\n"),
    # --- assumptions (both unsourced: no data on a second SKU; see the sensitivity grid) ---
    ("    dist: { type: triangular, min: 50, mode: 150, max: 500 }\n",
     "    dist: { type: triangular, min: 50, mode: 150, max: 500 }\n"
     "  coffee_velocity_ratio:\n"
     "    label: Coffee demand as a multiple of the first drink's (retail and Amazon; assumption, no data)\n"
     "    dist: { type: triangular, min: 0.5, mode: 1.0, max: 1.5 }\n"
     "  cannibalization:\n"
     "    label: Share of coffee cans that replace a can of the first drink (assumption, no data)\n"
     "    dist: { type: triangular, min: 0.10, mode: 0.25, max: 0.50 }\n"),
    ("  amazon_price_per_can: { type: continuous, min: 2.50, max: 5.00, step: 0.10, initial: 5.00 }\n",
     "  amazon_price_per_can: { type: continuous, min: 2.50, max: 5.00, step: 0.10, initial: 3.50 }\n"
     "  coffee_amazon_price_per_can: { type: continuous, min: 2.50, max: 5.00, step: 0.10, initial: 3.50 }\n"),
    # --- demand: coffee sells in the same doors; part of its sales come out of the first drink ---
    ("  retail_units: doors * retail_velocity * weeks_per_month\n",
     "  coffee_live: IF(PERIOD() >= coffee_launch_month, 1, 0)\n"
     "  coffee_velocity: retail_velocity * coffee_velocity_ratio\n"
     "  original_velocity_after: retail_velocity - cannibalization * coffee_velocity # first drink once coffee is on shelf\n"
     "  retail_units: doors * weeks_per_month * (retail_velocity - coffee_live * cannibalization * coffee_velocity)\n"
     "  coffee_retail_units: doors * weeks_per_month * coffee_velocity * coffee_live\n"
     "  coffee_self_dist_units: IF(PERIOD() < distributor_start_month, coffee_retail_units, 0)\n"
     "  coffee_distributor_units: coffee_retail_units - coffee_self_dist_units\n"),
    ("  amazon_units: pack_size * amazon_base_packs * (amazon_price_per_can / amazon_reference_price) ^ elasticity\n",
     "  amazon_units_alone: pack_size * amazon_base_packs * (amazon_price_per_can / amazon_reference_price) ^ elasticity\n"
     "  coffee_amazon_alone: pack_size * amazon_base_packs * coffee_velocity_ratio * coffee_amazon_share * (coffee_amazon_price_per_can / amazon_reference_price) ^ elasticity\n"
     "  amazon_units: amazon_units_alone - coffee_live * cannibalization * coffee_amazon_alone\n"
     "  coffee_amazon_units: coffee_live * coffee_amazon_alone\n"
     "  coffee_sold: coffee_retail_units + coffee_amazon_units # no paid DTC for coffee (it loses money, as for the first drink)\n"),
    # --- coffee has its own first 10k cans at $1.30, its own runs and its own free case per door ---
    ("  # --- Profit and cash ---\n",
     "  # --- Coffee SKU: own FIFO first run, own 10k runs, own door costs ---\n"
     "  coffee_cum_sold: PREV(coffee_cum_sold, 0) + coffee_sold\n"
     "  coffee_first_run_units_sold: IF(coffee_cum_sold < run_size, coffee_cum_sold, run_size) - IF(PREV(coffee_cum_sold, 0) < run_size, PREV(coffee_cum_sold, 0), run_size)\n"
     "  coffee_cogs_expense: first_run_cogs * coffee_first_run_units_sold + later_run_cogs * (coffee_sold - coffee_first_run_units_sold)\n"
     "  # Denominator is 1 before launch (numerator is 0 then), so there is no 0/0.\n"
     "  coffee_self_dist_first_run_units: coffee_first_run_units_sold * coffee_self_dist_units / (coffee_sold + 1 - coffee_live)\n"
     "  coffee_distributor_first_run_units: coffee_first_run_units_sold * coffee_distributor_units / (coffee_sold + 1 - coffee_live)\n"
     "  coffee_amazon_first_run_units: coffee_first_run_units_sold * coffee_amazon_units / (coffee_sold + 1 - coffee_live)\n"
     "  coffee_first_run_open_month: IF(coffee_cum_sold < run_size, PERIOD(), 0)\n"
     "  coffee_available: PREV(coffee_inventory_end, 0)\n"
     "  coffee_runs: IF(coffee_available >= coffee_sold * (1 + cover_months), 0, ROUNDUP((coffee_sold * (1 + cover_months) - coffee_available) / run_size, 0))\n"
     "  coffee_produced: coffee_runs * run_size\n"
     "  coffee_inventory_end: coffee_available + coffee_produced - coffee_sold\n"
     "  coffee_cum_produced: PREV(coffee_cum_produced, 0) + coffee_produced\n"
     "  coffee_first_run_produced: IF(coffee_cum_produced < run_size, coffee_cum_produced, run_size) - IF(PREV(coffee_cum_produced, 0) < run_size, PREV(coffee_cum_produced, 0), run_size)\n"
     "  coffee_production_cost: first_run_cogs * coffee_first_run_produced + later_run_cogs * (coffee_produced - coffee_first_run_produced)\n"
     "  coffee_doors: doors * coffee_live\n"
     "  coffee_new_doors: coffee_doors - PREV(coffee_doors, 0) # every current door at launch, then each new door\n"
     "  coffee_amazon_net: coffee_amazon_price_per_can * (1 - amazon_referral_rate - amazon_tacos) - fba_fee_per_pack / pack_size\n"
     "  coffee_below_line: storage_per_can_month * coffee_inventory_end + coffee_new_doors * door_launch_cost\n"
     "  coffee_profit: coffee_self_dist_units * (self_dist_net - self_dist_cost) + coffee_distributor_units * distributor_net + coffee_amazon_units * coffee_amazon_net - coffee_cogs_expense - coffee_below_line\n"
     "\n"
     "  # --- Profit and cash ---\n"),
    (" - new_doors * door_launch_cost - fixed_costs\n",
     " - new_doors * door_launch_cost - fixed_costs + coffee_profit\n"),
    ("  monthly_cash: monthly_profit + cogs_expense - production_cost\n",
     "  monthly_cash: monthly_profit + cogs_expense - production_cost + coffee_cogs_expense - coffee_production_cost\n"),
    ("  fixed_and_launch_costs: fixed_costs + new_doors * door_launch_cost + storage_cost + dtc_acquisition_per_month\n",
     "  fixed_and_launch_costs: fixed_costs + new_doors * door_launch_cost + storage_cost + dtc_acquisition_per_month + coffee_below_line\n"),
    ("  total_units: SUM(sold)\n",
     "  total_units: SUM(sold) + SUM(coffee_sold)\n"
     "  original_units_total: SUM(sold)\n"
     "  coffee_units_total: SUM(coffee_sold)\n"
     "  coffee_first_run_sellout_month: MAX(coffee_first_run_open_month) + 1\n"
     "  coffee_production_runs: SUM(coffee_runs)\n"
     "  coffee_first_run_floor_shortfall: SUM(coffee_self_dist_first_run_units) * MAX(0, contribution_floor - self_dist_contribution_first_run) + SUM(coffee_distributor_first_run_units) * MAX(0, contribution_floor - distributor_contribution_first_run) + SUM(coffee_amazon_first_run_units) * MAX(0, contribution_floor - (coffee_amazon_net - first_run_cogs))\n"
     "  coffee_distributor_first_run_cans: SUM(coffee_distributor_first_run_units)\n"),
    ("  total_units: { label: Cans sold over 18 months }\n",
     "  total_units: { label: Cans sold over the horizon (both products) }\n"
     "  original_units_total: { label: First drink cans }\n"
     "  coffee_units_total: { label: Coffee cans }\n"
     "  coffee_velocity:\n"
     "    label: Coffee retail velocity (units/store/week)\n"
     "    certainty: { min: 1.5 }\n"
     "  original_velocity_after:\n"
     "    label: First drink retail velocity once coffee is on shelf (units/store/week)\n"
     "    certainty: { min: 1.5 }\n"
     "  coffee_first_run_sellout_month: { label: Month the first 10000 coffee cans are sold (horizon + 1 = not sold out) }\n"
     "  coffee_production_runs: { label: Coffee 10k-can runs }\n"
     "  coffee_first_run_floor_shortfall: { label: Coffee first-run floor shortfall, format: currency }\n"
     "  coffee_distributor_first_run_cans: { label: Coffee cans sold through the distributor at $1.30 }\n"),
]


HEADER = """# TWO-PRODUCT MODEL (generated by build.py from ../plan-closest.8ball.yaml; do not edit by hand).
# First drink plus a coffee mushroom elixir launched in month 7. Owner facts for both drinks: same can,
# $1.30/can for each drink's first 10,000 cans then $0.90 (FIFO on cans sold, cash paid when a 10k run is made),
# shelf price $3.49, 3-year shelf life, staged retail (self-distributed months 1-6, distributor from month 7),
# no unpaid DTC. Online price $3.50/can for both drinks (decision defaults). No plan meets the 70% bar.
# Assumptions with no data: coffee_velocity_ratio, cannibalization, coffee_amazon_share. See RESULTS.md.
# There is no optimize block: results come from fixed-decision `8ball run`. Keep the two Amazon prices equal
# (first-drink Amazon units could go negative if coffee were priced far below it).
"""


def model(edits=(), pins=None):
    s = BASE
    s = HEADER + s[s.index("schema: 8ball/v0"):]
    s = s[:s.index("optimize:\n")] + s[s.index("meta:\n"):]  # the single-product optimize block is not valid here
    for line, new in (("name: ", "name: Mushroom beverage two-product plan (first drink + coffee elixir)"),
                      ("description: ", "description: First drink plus a coffee elixir launched in month 7, at fixed prices; chance of profit, cans and cash.")):
        start = s.index("\n" + line) + 1
        s = s[:start] + new + s[s.index("\n", start):]
    for old, new in list(EDITS) + list(edits):
        assert s.count(old) == 1, (old, s.count(old))
        s = s.replace(old, new)
    for name, val in (pins or {}).items():  # replace an uncertain assumption with a fixed input
        start = s.index(f"  {name}:\n    label:")
        end = s.index("\n", s.index("dist:", start)) + 1
        s = s[:start] + s[end:]
        anchor = "  coffee_launch_month:"
        assert s.count(anchor) == 1
        s = s.replace(anchor, f"  {name}: {val} # pinned\n{anchor}")
    return s


def run(text, name, price=3.5, out=False):
    p = WORK / f"{name}.8ball.yaml"
    p.write_text(text)
    cmd = [CLI, "run", str(p), "--seed", "1", "--json", "--decision", f"amazon_price_per_can={price}",
           "--decision", f"coffee_amazon_price_per_can={price}", "--decision", "dtc_price_per_can=4.9",
           "--decision", "dtc_acquisition_per_month=0"]
    if out:
        cmd += ["--out", str(WORK / f"{name}-out")]
    d = json.loads(subprocess.run(cmd, check=True, capture_output=True, text=True).stdout)
    assert not any(o["invalid_trials"] for o in d["outputs"]), "invalid trials"
    o = {x["name"]: x for x in d["outputs"]}
    pc = lambda n, q: dict((round(a, 2), b) for a, b in o[n]["percentiles"])[q]
    mean = lambda n: o[n]["summary"]["mean"]
    return {
        "p_profit": o["cumulative_profit_m18"]["certainty"]["certainty"],
        "profit_mean": mean("cumulative_profit_m18"), "profit_p10": pc("cumulative_profit_m18", 0.1),
        "profit_p50": pc("cumulative_profit_m18", 0.5), "profit_p90": pc("cumulative_profit_m18", 0.9),
        "cans_mean": mean("total_units"), "original_cans": mean("original_units_total"), "coffee_cans": mean("coffee_units_total"),
        "peak_cash_p50": pc("peak_cash_need", 0.5), "peak_cash_p90": pc("peak_cash_need", 0.9),
        "p_velocity_original_alone": o["retail_velocity"]["certainty"]["certainty"],
        "p_velocity_original_after": o["original_velocity_after"]["certainty"]["certainty"],
        "p_velocity_coffee": o["coffee_velocity"]["certainty"]["certainty"],
        "coffee_sellout_p50": pc("coffee_first_run_sellout_month", 0.5),
        "coffee_shortfall_mean": mean("coffee_first_run_floor_shortfall"),
        "coffee_dist_first_run_cans": mean("coffee_distributor_first_run_cans"),
        "first_shortfall_mean": mean("first_run_floor_shortfall"),
        "contribution": mean("contribution_m18"), "costs": mean("costs_m18"),
        "amazon_contribution_first_run": 3.5 * 0.67 - 9.30 / 12 - 1.30 if price == 3.5 else None,
    }


def resim(t, months, price, launch, amz_share=1.0):
    """Independent re-implementation of the two-product model for one trial (no DTC ads)."""
    RUN, C1, C2 = 10000, 1.30, 0.90
    whole = 3.49 * 0.65
    sd_net, dist_net = whole * 0.83 - 0.10, whole * 0.75 * 0.83 - 0.10
    amz_net = price * 0.67 - 9.30 / 12
    e, v, k, c = t["elasticity"], t["base_velocity"], t["coffee_velocity_ratio"], t["cannibalization"]
    share = 0 if v < 1.5 else min(1, v / 3.0)
    amz_alone = 12 * t["amazon_base_packs"] * (price / 2.25) ** e
    k_amz = k * amz_share
    st = {s: dict(inv=0.0, cum=0.0, cum_prod=0.0, prev_doors=0.0, units=0.0) for s in "oc"}
    profit = cash = min_cash = 0.0
    for m in range(1, months + 1):
        live = m >= launch
        ramp = 0 if m < 7 else (1 if m >= 12 else (m - 6) / 6)
        doors = t["self_dist_doors"] + (t["target_doors"] - t["self_dist_doors"]) * share * ramp
        per_door = {"o": v - (c * k * v if live else 0), "c": k * v if live else 0}
        amz = {"o": amz_alone - (c * k_amz * amz_alone if live else 0), "c": k_amz * amz_alone if live else 0}
        mp = -1500.0
        for s in "oc":
            a = st[s]
            retail = doors * 4.33 * per_door[s]
            sold = retail + amz[s]
            first = min(a["cum"] + sold, RUN) - min(a["cum"], RUN)
            a["cum"] += sold
            a["units"] += sold
            cogs = C1 * first + C2 * (sold - first)
            need = sold * 2
            produced = 0 if a["inv"] >= need else math.ceil((need - a["inv"]) / RUN) * RUN
            a["inv"] += produced - sold
            first_prod = min(a["cum_prod"] + produced, RUN) - min(a["cum_prod"], RUN)
            a["cum_prod"] += produced
            sku_doors = doors if (s == "o" or live) else 0
            new_doors = sku_doors - a["prev_doors"]
            a["prev_doors"] = sku_doors
            retail_net = retail * (sd_net - t["self_dist_cost"]) if m < 7 else retail * dist_net
            sp = retail_net + amz[s] * amz_net - cogs - 0.01 * a["inv"] - new_doors * 28.5
            mp += sp
            cash += cogs - (C1 * first_prod + C2 * (produced - first_prod))
        profit += mp
        cash += mp
        min_cash = min(min_cash, cash)
    return dict(cumulative_profit_m18=profit, peak_cash_need=max(0, -min_cash), total_units=st["o"]["units"] + st["c"]["units"],
                coffee_units_total=st["c"]["units"], original_units_total=st["o"]["units"])


def check_trials(name, months, price, launch, amz_share=1.0):
    worst = 0.0
    with open(WORK / f"{name}-out" / "trials.csv") as f:
        rows = list(csv.DictReader(f))
    assert len(rows) == 5000, len(rows)
    for r in rows:
        t = {k: float(x) for k, x in r.items() if x not in ("", None)}
        for key, val in resim(t, months, price, launch, amz_share).items():
            worst = max(worst, abs(val - t[key]) / max(1.0, abs(t[key])))
    assert worst < 1e-9, (name, worst)
    return worst


H = lambda n: [("timeline: { periods: 18, start: 1 }", f"timeline: {{ periods: {n}, start: 1 }}")]
OFF = [("  coffee_launch_month: 7 #", "  coffee_launch_month: 99 #")]
OH = lambda o: [("  monthly_overhead: 1500 #", f"  monthly_overhead: {o} #")]

(HERE / "two-sku.8ball.yaml").write_text(model())
res = {}

# 1. With coffee switched off the model must reproduce the audited single-product plan exactly.
one5 = run(model(OFF), "one-sku", price=5.0)
assert abs(one5["p_profit"] - 0.3662) < 1e-9 and abs(one5["profit_mean"] - (-2625.0)) < 1.0, one5
assert one5["coffee_cans"] == 0
res["checks"] = {"single_product_reproduced": True}

# 2. Every trial matches the independent re-implementation (two horizons, two prices, coffee on and off).
worst = 0.0
for name, text, months, price, launch in [
    ("chk-two-18", model(), 18, 3.5, 7), ("chk-two-24", model(H(24)), 24, 3.5, 7),
    ("chk-two-18-p5", model(), 18, 5.0, 7), ("chk-one-18", model(OFF), 18, 3.5, 99)]:
    run(text, name, price=price, out=True)
    worst = max(worst, check_trials(name, months, price, launch))
SHARE = lambda x: [("  coffee_amazon_share: 1.0 #", f"  coffee_amazon_share: {x} #")]
run(model(SHARE(0.5)), "chk-two-18-share05", out=True)
worst = max(worst, check_trials("chk-two-18-share05", 18, 3.5, 7, 0.5))
res["checks"]["resim_max_relative_difference"] = worst

# Coffee's Amazon demand is an assumption: none (stores only), half, or equal to its retail ratio.
for share in (0, 0.5):
    for months in (18, 24, 30, 36):
        res[f"two_p3.5_m{months}_amzshare{share}"] = run(model(H(months) + SHARE(share)), f"two-m{months}-share{share}")

# 3. Scenarios.
for price in (3.5, 5.0):
    for months in (18, 24, 30, 36):
        res[f"one_p{price}_m{months}"] = run(model(OFF + H(months)), f"one-m{months}", price=price)
        res[f"two_p{price}_m{months}"] = run(model(H(months)), f"two-m{months}", price=price)
for o in (875, 1000, 1250, 2000):
    for months in (18, 24):
        res[f"two_p3.5_m{months}_oh{o}"] = run(model(H(months) + OH(o)), f"two-m{months}-oh{o}")
        res[f"one_p3.5_m{months}_oh{o}"] = run(model(OFF + H(months) + OH(o)), f"one-m{months}-oh{o}")
# Payment terms: retail invoices paid 60 days late and two months of stock held (cash only; profit unchanged at equal stock).
CASH = "  monthly_cash: monthly_profit + cogs_expense - production_cost + coffee_cogs_expense - coffee_production_cost\n"
RECV = ("  retail_receivable: (self_dist_units + coffee_self_dist_units) * (self_dist_net + freight_per_can) + (distributor_units + coffee_distributor_units) * (distributor_net + freight_per_can)\n"
        "  receivable_lag1: PREV(retail_receivable, 0)\n  receivable_lag2: PREV(receivable_lag1, 0)\n")
NET60 = [(CASH, RECV + CASH.rstrip("\n") + " - retail_receivable + receivable_lag2\n")]
STOCK2 = [("  cover_months: 1\n", "  cover_months: 2\n")]
res["two_p3.5_m18_net60"] = run(model(NET60), "two-net60")
assert abs(res["two_p3.5_m18_net60"]["profit_mean"] - res["two_p3.5_m18"]["profit_mean"]) < 1e-6  # timing moves cash, not profit
res["two_p3.5_m18_net60_stock2"] = run(model(NET60 + STOCK2), "two-net60-stock2")
res["grid"] = {}
for months in (18, 24):
    for k in (0.5, 0.75, 1.0, 1.25, 1.5):
        for c in (0.10, 0.25, 0.50):
            res["grid"][f"m{months}_ratio{k}_cannib{c}"] = run(
                model(H(months), pins={"coffee_velocity_ratio": k, "cannibalization": c}), f"grid-m{months}-{k}-{c}")

(HERE / "results.json").write_text(json.dumps(res, indent=1))
f = lambda r: (f"P={r['p_profit']*100:5.1f}%  profit mean {r['profit_mean']:>9,.0f} (p10 {r['profit_p10']:>9,.0f} p50 {r['profit_p50']:>9,.0f} p90 {r['profit_p90']:>9,.0f})"
               f"  cans {r['cans_mean']:>8,.0f} (orig {r['original_cans']:>7,.0f} coffee {r['coffee_cans']:>7,.0f})  peak cash p50 {r['peak_cash_p50']:>7,.0f} p90 {r['peak_cash_p90']:>7,.0f}")
print("checks", res["checks"])
for key, r in res.items():
    if key not in ("checks", "grid"):
        print(f"{key:24}", f(r))
t = res["two_p3.5_m18"]
print("two m18: P(vel orig alone) %.4f  P(orig after coffee) %.4f  P(coffee vel) %.4f  coffee sell-out p50 %s  coffee shortfall $%.0f (dist first-run cans %.0f)  first drink shortfall $%.0f  contribution %.0f costs %.0f"
      % (t["p_velocity_original_alone"], t["p_velocity_original_after"], t["p_velocity_coffee"], t["coffee_sellout_p50"],
         t["coffee_shortfall_mean"], t["coffee_dist_first_run_cans"], t["first_shortfall_mean"], t["contribution"], t["costs"]))
for key, r in res["grid"].items():
    print(f"{key:28} P={r['p_profit']*100:5.1f}%  profit mean {r['profit_mean']:>9,.0f}  cans {r['cans_mean']:>8,.0f}")
