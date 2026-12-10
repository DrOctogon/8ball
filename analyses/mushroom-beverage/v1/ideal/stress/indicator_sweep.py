"""Kill-criteria sweep: what P(profit at m18 > 0) and peak cash look like once one leading indicator
is known (pinned) in the break-point plan, plus the plan pinned at the top of the velocity range."""
from stress_cases import pin, run

SWEEPS = [
    ("breakpoint", "base_velocity", [1.0, 1.5, 2.0, 2.5, 3.0]),
    ("breakpoint", "elasticity", [-2.2, -1.9, -1.7, -1.5, -1.1]),
    ("breakpoint", "amazon_base_packs", [50, 100, 150, 300]),
    ("breakpoint", "unpaid_dtc_orders", [200, 300, 400, 477, 550]),
    ("plan", "base_velocity", [4.0]),
]

print("model | pinned | value | P(profit>0) | P(vel>=1.5) | profit P50 | DTC cans/month (mean) | Amazon cans/month (mean) | peak cash P50/P90")
for model, name, values in SWEEPS:
    src = open(f"{model}.8ball.yaml").read()
    for v in values:
        if name == "unpaid_dtc_orders":  # an input, not an assumption
            text = src.replace("  unpaid_dtc_orders: 477\n", f"  unpaid_dtc_orders: {v}\n", 1)
            assert text != src or v == 477
        else:
            text = pin(src, {name: v})
        path = f"sweep_{model}_{name}_{v}.8ball.yaml"
        open(path, "w").write(text)
        r = run(path)
        print(f"{model} | {name} | {v} | {r['p_profit']['certainty']:.1%} | {r['p_velocity']['certainty']:.1%} | "
              f"{r['profit_p50']:,.0f} | {r['dtc_cans_m']:,.0f} | {r['amazon_cans_m']:,.0f} | {r['cash_p50']:,.0f}/{r['cash_p90']:,.0f}")
