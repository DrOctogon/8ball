"""Stress cases: pin one or more assumptions at a stress value in a copy of each model, run 8ball
(seed 1, 5,000 trials) and tabulate P(profit at m18 > 0), P(velocity >= 1.5) and peak cash need."""
import json, re, subprocess, sys

B = "/Users/tylerkrebs/workspace/8ball/target/release/8ball"
CASES = {
    "base": {},
    "velocity_1.0": {"base_velocity": 1.0},
    "cac_80": {"cac": 80},
    "cogs_x1.2": {"cogs_multiplier": 1.2},
    "all_three": {"base_velocity": 1.0, "cac": 80, "cogs_multiplier": 1.2},
}
# Extra runs: CAC $80 matters only with paid DTC, so also run it at $2,000/month ads.
EXTRA_DECISIONS = {"cac_80": ["dtc_acquisition_per_month=2000"], "base": ["dtc_acquisition_per_month=2000"]}


def pin(text, pins):
    for name, value in pins.items():
        text, n = re.subn(rf"\n  {name}:\n    label: [^\n]*\n    dist: [^\n]*", "", text)
        assert n == 1, name
        text = text.replace("inputs:\n", f"inputs:\n  {name}: {value} # stress case: pinned\n", 1)
    return text


def run(path, decisions=()):
    cmd = [B, "run", "--json", "--seed", "1", path] + [a for d in decisions for a in ("--decision", d)]
    out = json.loads(subprocess.run(cmd, check=True, capture_output=True, text=True).stdout)
    o = {x["name"]: x for x in out["outputs"]}
    pct = lambda name, p: dict(o[name]["percentiles"])[p]
    return {
        "p_profit": o["cumulative_profit_m18"]["certainty"],
        "p_velocity": o["retail_velocity"]["certainty"],
        "profit_mean": o["cumulative_profit_m18"]["summary"]["mean"],
        "profit_p10": pct("cumulative_profit_m18", 0.1),
        "profit_p50": pct("cumulative_profit_m18", 0.5),
        "profit_p90": pct("cumulative_profit_m18", 0.9),
        "units_mean": o["total_units"]["summary"]["mean"],
        "cash_p50": pct("peak_cash_need", 0.5),
        "cash_p90": pct("peak_cash_need", 0.9),
        "breakeven_p50": pct("breakeven_month", 0.5),
        "writeoff_mean": o["inventory_writeoff"]["summary"]["mean"],
        "dtc_cans_m": o["dtc_units_total"]["summary"]["mean"] / 18,
        "amazon_cans_m": o["amazon_units_total"]["summary"]["mean"] / 18,
    }


def main():
    rows = []
    for model in ("plan", "breakpoint"):
        src = open(f"{model}.8ball.yaml").read()
        for case, pins in CASES.items():
            path = f"case_{model}_{case}.8ball.yaml" if pins else f"{model}.8ball.yaml"
            if pins:
                open(path, "w").write(pin(src, pins))
            rows.append((model, case, "", run(path)))
            if case in EXTRA_DECISIONS:
                rows.append((model, case, "ads $2k/mo", run(path, EXTRA_DECISIONS[case])))

    json.dump(rows, open("stress_cases.json", "w"), indent=1)
    print("model | case | decision | P(profit>0) | P(vel>=1.5) | profit mean | P10/P50/P90 | cans mean | peak cash P50/P90 | break-even P50 | write-off mean")
    for m, c, d, r in rows:
        cert = lambda x: "n/a" if x is None else f"{x['certainty']:.1%}"
        print(f"{m} | {c} | {d} | {cert(r['p_profit'])} | {cert(r['p_velocity'])} | {r['profit_mean']:,.0f} | "
              f"{r['profit_p10']:,.0f}/{r['profit_p50']:,.0f}/{r['profit_p90']:,.0f} | {r['units_mean']:,.0f} | "
              f"{r['cash_p50']:,.0f}/{r['cash_p90']:,.0f} | {r['breakeven_p50']:.0f} | {r['writeoff_mean']:,.0f}")


if __name__ == "__main__":
    main()
