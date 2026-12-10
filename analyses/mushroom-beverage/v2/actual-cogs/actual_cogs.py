#!/usr/bin/env python3
"""Actual past COGS (Google Drive "Manfacturing Batches", read 2026) -> v2 plan re-run.
Ledger: every figure below is copied from a document; per-can maths is derived here and asserted.
Sims: exact-string edits on ../plan-closest.8ball.yaml, `8ball run` only, seed 1, 5,000 trials.
Run: python3 actual_cogs.py   (writes results.json; variants land in work/)"""
import json, pathlib, subprocess

HERE = pathlib.Path(__file__).parent
CLI = str(HERE / "../../../../target/release/8ball")
BASE = (HERE / "../plan-closest.8ball.yaml").read_text()
WORK = HERE / "work"
WORK.mkdir(exist_ok=True)

# ---------------- Ledger (source documents) ----------------
B2 = {  # 2026 Q2 BATCH SOLISMSHBL002 - the only fully invoiced run
    "copack_services": 15489.07,  # Delta Bev final invoice 260707, Exhibit D (tolling $0.47 tier 2, batching, pasteurization, test)
    "copack_materials": 2392.01,  # same, Exhibit C (lids, trays, pallets)
    "deposit_paid": 16973.16,     # ILLA Canna AR16427, 06/05/26
    "balance_paid": 907.92,       # Blaze Life invoice 2271, 07/07/26
    "cans_bought": 37444, "can_price": 0.32,  # Canworks CW_INV15027, $11,982.08
    "cans_invoice": 11982.08,
    "dunnage_deposit": 420 + 192 + 240,  # pallets/top frames/tier sheets, refundable on return
    "juice": 7300.00,             # NW Naturals PO SOLIS060826: 2 x 50 gal x $73.00 (FOB WA, freight extra)
    "planned_cans": 32000, "gallons": 3000,
    "finished_cans": 28057,       # Delta Bev final invoice, Exhibit B "Final Count"
}
B3 = {  # 2026 Q3 BATCH ELIXIR003 - quoted / paid deposits, not yet final
    "copack_quote": 20203.55,     # Delta Bev SR261027-12 (32,000 cans planned)
    "deposit_paid": 15152.66,     # Blaze Life invoice 2291, 10/28/26
    "cans_invoice": 11010.56, "cans_bought": 34408,  # Canworks CW_INV17192 @ $0.32, paid 11/20/26
    "juice": 8030.00,             # PO 112026Elixir: 2 x 55 gal x $73.00
    "planned_cans": 32000,
}
B1 = {  # 2025 Q2 BATCH SOLISMSHBL001 - partial records only
    "cans_invoice": 8156.72, "cans_bought": 26312,  # Canworks CW_INV10216 @ $0.31
    "juice": 7370.00,             # NW Naturals SORD-25-00924: 100 gal x $73.70
    "copack_quote": 30426.92,     # Delta Bev 5/30/2025 quote, 32,000 cans incl. brite cans + sleeves (superseded by printed cans?)
    "ingredients_per_can_est": 0.74,  # Kalon Baird email 7/8/2025: "current COGS per can of ingredients approx $.74"
}

assert abs(B2["deposit_paid"] + B2["balance_paid"] - (B2["copack_services"] + B2["copack_materials"])) < 0.005
assert abs(B2["cans_bought"] * B2["can_price"] - B2["cans_invoice"]) < 0.005
assert abs(B3["cans_bought"] * 0.32 - B3["cans_invoice"]) < 0.005
assert abs(B1["cans_bought"] * 0.31 - B1["cans_invoice"]) < 0.005
assert abs(B3["deposit_paid"] - 0.75 * B3["copack_quote"]) < 0.01  # 75% deposit rule

fin = B2["finished_cans"]
copack = B2["copack_services"] + B2["copack_materials"]
documented = copack + B2["cans_invoice"] + B2["juice"]  # cash per batch with a document behind it
# Other ingredients (mushroom extracts, yerba mate, flavour, acid...) have no invoice in the folder.
# Read Kalon's $0.74 as ALL ingredients per planned can (incl. juice): non-juice = (0.74 - juice/planned) * planned.
juice_per_planned = B2["juice"] / B2["planned_cans"]
other_ingr_incl = (B1["ingredients_per_can_est"] - juice_per_planned) * B2["planned_cans"]
other_ingr_excl = B1["ingredients_per_can_est"] * B2["planned_cans"]  # if $0.74 excluded the juice
ledger = {
    "batch2_yield": fin / B2["planned_cans"],
    "copack_per_can": copack / fin,
    "cans_per_can": B2["cans_invoice"] / fin,
    "cans_per_can_used_only": B2["can_price"],
    "juice_per_can": B2["juice"] / fin,
    "documented_per_can": documented / fin,
    "other_ingr_per_can_central": other_ingr_incl / fin,
    "other_ingr_per_can_high": other_ingr_excl / fin,
    "cogs_central": (documented + other_ingr_incl) / fin,
    "cogs_high": (documented + other_ingr_excl) / fin,
    "batch_cash_documented": documented,
    "batch_cash_central": documented + other_ingr_incl,
    "batch3_documented_full_yield": (B3["copack_quote"] + B3["cans_invoice"] + B3["juice"]) / B3["planned_cans"],
    "batch3_central_full_yield": (B3["copack_quote"] + B3["cans_invoice"] + B3["juice"] + other_ingr_incl) / B3["planned_cans"],
}
# Hand checks (rounded to the cent)
assert round(ledger["documented_per_can"], 2) == 1.32, ledger
assert round(ledger["copack_per_can"], 3) == 0.637 and round(ledger["cans_per_can"], 3) == 0.427 and round(ledger["juice_per_can"], 3) == 0.260

# ---------------- Simulations ----------------
OLD = [("  run_size: 10000 # co-packer MOQ per run\n", None),
       ("  first_run_cogs: 1.30 # all-in, first 10,000 cans ever made\n", None),
       ("  later_run_cogs: 0.90 # all-in, every later run\n", None)]


def stock_edits(stock):
    """Cans on hand at month 1, already paid for: they carry COGS when sold (profit) but cost no cash."""
    return [("  cover_months: 1\n", f"  cover_months: 1\n  starting_stock: {stock} # cans on hand at month 1, already paid\n"),
            ("  available: PREV(inventory_end, 0)\n", "  available: PREV(inventory_end, starting_stock)\n"),
            ("  ending_inventory: SUM(produced) - SUM(sold)\n",
             "  ending_inventory: starting_stock + SUM(produced) - SUM(sold)\n  cash_m18: SUM(monthly_cash)\n"),
            ("  cumulative_profit_m18:\n    label",
             "  cash_m18:\n    label: Cumulative cash at horizon (stock on hand already paid)\n    format: currency\n    certainty: { min: 0 }\n  cumulative_profit_m18:\n    label")]


def variant(name, run_size=None, cogs=None, periods=18, stock=None):
    s = BASE
    edits = [] if stock is None else stock_edits(stock)
    if run_size is not None:
        edits.append((OLD[0][0], f"  run_size: {run_size} # actual: 3,000-gal batch at batch-2 yield\n"))
    if cogs is not None:
        edits += [(OLD[1][0], f"  first_run_cogs: {cogs:.4f} # actual landed COGS per finished can\n"),
                  (OLD[2][0], f"  later_run_cogs: {cogs:.4f} # same every run (no first-run premium in the invoices)\n")]
    if periods != 18:
        edits.append(("timeline: { periods: 18, start: 1 }", f"timeline: {{ periods: {periods}, start: 1 }}"))
    for old, new in edits:
        assert s.count(old) == 1, (name, old)
        s = s.replace(old, new)
    p = WORK / f"{name}.8ball.yaml"
    p.write_text(s)
    return p


def run(path, amazon=5.0):
    out = subprocess.run([CLI, "run", str(path), "--seed", "1", "--json",
                          "--decision", f"amazon_price_per_can={amazon}",
                          "--decision", "dtc_price_per_can=4.9", "--decision", "dtc_acquisition_per_month=0"],
                         check=True, capture_output=True, text=True).stdout
    o = {x["name"]: x for x in json.loads(out)["outputs"]}
    pct = lambda n, p: dict((round(a, 2), b) for a, b in o[n]["percentiles"])[p]
    m = lambda n: o[n]["summary"]["mean"]
    return {
        "p_profit": o["cumulative_profit_m18"]["certainty"]["certainty"],
        "profit_p10": pct("cumulative_profit_m18", 0.1), "profit_p50": o["cumulative_profit_m18"]["summary"]["median"],
        "profit_p90": pct("cumulative_profit_m18", 0.9), "profit_mean": m("cumulative_profit_m18"),
        "cans_mean": m("total_units"), "cans_p50": o["total_units"]["summary"]["median"],
        "peak_cash_p50": o["peak_cash_need"]["summary"]["median"], "peak_cash_p90": pct("peak_cash_need", 0.9),
        "contribution_mean": m("contribution_m18"),
        "p_velocity": o["retail_velocity"]["certainty"]["certainty"],
        "first_run_sellout_p50": o["first_run_sellout_month"]["summary"]["median"],
        "contrib_self_dist": m("self_dist_contribution_later"), "contrib_distributor": m("distributor_contribution_later"),
        "contrib_dtc": m("dtc_contribution_later"), "contrib_amazon": m("amazon_contribution_later"),
        **({"p_cash": o["cash_m18"]["certainty"]["certainty"], "cash_p50": o["cash_m18"]["summary"]["median"],
            "ending_inventory_p50": o["ending_inventory"]["summary"]["median"],
            "runs_p50": o["production_runs"]["summary"]["median"]} if "cash_m18" in o else {}),
    }


RUN = fin
CASES = {
    "owner_facts": (None, None),                                   # $1.30 first 10k / $0.90 after (audited v2)
    "documented_only": (RUN, ledger["documented_per_can"]),        # floor: extracts free (not realistic)
    "batch3_full_yield": (32000, ledger["batch3_central_full_yield"]),  # if batch 3 hits its 32,000-can plan
    "central": (RUN, ledger["cogs_central"]),
    "high": (RUN, ledger["cogs_high"]),
}
res = {"ledger": ledger, "cases": {}}
for name, (rs, c) in CASES.items():
    r = {}
    for per in (18, 24, 36):
        p = variant(f"{name}_m{per}", rs, c, per)
        r[f"m{per}_amazon5"] = run(p, 5.0)
        r[f"m{per}_amazon350"] = run(p, 3.5)
    res["cases"][name] = {"run_size": rs or 10000, "cogs": c, **r}
assert abs(res["cases"]["owner_facts"]["m18_amazon5"]["p_profit"] - 0.3662) < 1e-9  # reproduces the audited plan

# What landed COGS (28,057-can runs) would the plan need? Sweep at Amazon $5, month 18 and 24.
res["sweep"] = {}
for c in [0.90, 1.00, 1.10, 1.20, 1.30, 1.40, 1.60, 1.80, 2.00]:
    res["sweep"][c] = {f"m{per}": run(variant(f"sweep_{c:.2f}_m{per}", RUN, c, per))["p_profit"] for per in (18, 24, 36)}

# Owner, 2026: ~7,000 batch-2 cans unsold; unfilled batch-2 cans NOT usable (so $0.427/can for cans stands);
# extract and freight costs unknown. Batch 3 (Elixir) is paid/committed: ~28,057 more cans at batch-2 yield.
# Stock cans are sunk cash; profit still charges them at the case COGS (accounting view).
res["stock"] = {}
for cname in ("documented_only", "central"):
    rs, c = CASES[cname]
    for label, stock in (("none", 0), ("batch2_7k", 7000), ("batch2_7k_plus_batch3", 7000 + RUN)):
        res["stock"][f"{cname}/{label}"] = {f"m{per}": run(variant(f"stock_{cname}_{label}_m{per}", rs, c, per, stock))
                                            for per in (18, 24, 36)}
assert abs(res["stock"]["central/none"]["m18"]["profit_mean"] - res["cases"]["central"]["m18_amazon5"]["profit_mean"]) < 1e-6

# Reference model: central case, header corrected so no line still claims $1.30/$0.90.
ref = (WORK / "central_m18.8ball.yaml").read_text()
for old, new in [
    ("#   - COGS: 10,000-can MOQ runs. The first run ever costs $1.30/can all-in, every later run $0.90/can.\n"
     "#     Cans sold are costed FIFO (the first 10,000 cans sold carry $1.30). Cash leaves when a run is made.\n",
     f"#   - COGS (ACTUALS, see actual-cogs/RESULTS.md): one run = 3,000 gal = {RUN:,} finished cans at batch-2 yield,\n"
     f"#     ${ledger['cogs_central']:.2f}/can every run (batch-2 invoices ${ledger['documented_per_can']:.2f} + other ingredients est.\n"
     f"#     ${ledger['other_ingr_per_can_central']:.2f}). Cash leaves when a run is made (${ledger['batch_cash_central']:,.0f} per run).\n"),
    ("on the owner's 10k-MOQ COGS.", "on actual batch COGS."),
]:
    assert ref.count(old) == 1, old
    ref = ref.replace(old, new)
ref = "# ACTUAL-COGS VERSION of plan-closest (written by actual-cogs/actual_cogs.py). Decisions are still the old\n# closest point. No decision can meet the floors: decisions only set DTC/Amazon price and ad spend, and at\n# the fixed $3.49 shelf price the distributor channel earns $1.31/can net, below this COGS.\n" + ref
(HERE / "plan-actual.8ball.yaml").write_text(ref)
assert run(HERE / "plan-actual.8ball.yaml") == res["cases"]["central"]["m18_amazon5"]

(HERE / "results.json").write_text(json.dumps(res, indent=1))
print(json.dumps(ledger, indent=1))
for n, c in res["cases"].items():
    print(f"\n{n}: run {c['run_size']}, cogs {c['cogs']}")
    for k in ("m18_amazon5", "m24_amazon5", "m36_amazon5", "m18_amazon350", "m24_amazon350", "m36_amazon350"):
        r = c[k]
        print(f"  {k:14} P={r['p_profit']*100:5.1f}%  profit p10/50/90 {r['profit_p10']:>9,.0f} {r['profit_p50']:>9,.0f} {r['profit_p90']:>9,.0f}"
              f"  cans mean {r['cans_mean']:>7,.0f}  cash p50/p90 {r['peak_cash_p50']:>7,.0f} {r['peak_cash_p90']:>7,.0f}")
    r = c["m18_amazon5"]
    print(f"  contribution/can: self-dist {r['contrib_self_dist']:.3f} distributor {r['contrib_distributor']:.3f} dtc {r['contrib_dtc']:.3f} amazon@5 {r['contrib_amazon']:.3f}")
print("\nstarting stock (Amazon $5): P(profit) | P(cash >= 0) | profit p50 | cash p50 | peak cash p50/p90 | runs p50")
for k, v in res["stock"].items():
    for per, r in v.items():
        print(f"  {k:38} {per}: {r['p_profit']*100:5.1f}% | {r['p_cash']*100:5.1f}% | {r['profit_p50']:>9,.0f} | {r['cash_p50']:>9,.0f}"
              f" | {r['peak_cash_p50']:>7,.0f} {r['peak_cash_p90']:>7,.0f} | {r['runs_p50']:.0f}")
print("\nsweep (28,057-can runs, Amazon $5):")
for c, v in res["sweep"].items():
    print(f"  ${c:.2f}: m18 {v['m18']*100:5.1f}%  m24 {v['m24']*100:5.1f}%  m36 {v['m36']*100:5.1f}%")
