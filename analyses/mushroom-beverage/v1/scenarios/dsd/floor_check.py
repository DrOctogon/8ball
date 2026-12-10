# Minimum shelf price (SRP) that meets the $0.25 retail floor, direct to store, for several term
# variants. The algebraic minimum is confirmed by CLI runs: the contribution at SRP* is >= 0.25 and
# at SRP* - $0.01 it is < 0.25. Each run also reports P(velocity >= 1.5) at that SRP.
import json, math, re, subprocess, tempfile
B = "/Users/tylerkrebs/workspace/8ball/target/release/8ball"
DSD = open("dsd.8ball.yaml").read()
DIST = open("base.8ball.yaml").read()  # distributor route, for comparison

def sub(text, key, val):
    out, n = re.subn(rf"^(  {key}: )[0-9.]+", rf"\g<1>{val}", text, count=1, flags=re.M)
    assert n == 1, key
    return out

def run(model, overrides, srp):
    m = model
    for k, v in overrides:
        m = sub(m, k, v)
    # Pin the SRP decision: widen its bounds so the initial value is always in range.
    m, n = re.subn(r"retail_srp: \{[^}]*\}", f"retail_srp: {{ type: continuous, min: 2.00, max: 7.00, initial: {srp} }}", m)
    assert n == 1
    with tempfile.NamedTemporaryFile("w", suffix=".8ball.yaml", delete=False) as f:
        f.write(m)
    out = {o["name"]: o for o in json.loads(subprocess.run([B, "run", f.name, "--seed", "1", "--json"], capture_output=True, text=True, check=True).stdout)["outputs"]}
    return out["retail_contribution"]["summary"]["mean"], (out["retail_velocity"]["certainty"] or {}).get("certainty")  # base.8ball.yaml has no velocity certainty

print("cogs broker dist retailer_margin | SRP* contrib(SRP*) contrib(SRP*-0.01) P(vel>=1.5 at SRP*)")
for cogs in (1.50, 1.20):
    for broker, dist, rm in [(0, 0.35, 0.40), (0.05, 0.35, 0.40), (0.10, 0.35, 0.40),
                             (0, 0.20, 0.40), (0, 0.50, 0.40), (0, 0.20, 0.35)]:
        srp = math.ceil(100 * (0.25 + cogs + 0.10 + dist) / ((1 - rm) * (1 - 0.20 - 0.02 - broker)) - 1e-9) / 100
        o = [("cogs", cogs), ("broker_fee", broker), ("self_dist_cost_planned", dist), ("retailer_margin", rm)]
        c_at, p = run(DSD, o, srp)
        c_below, _ = run(DSD, o, round(srp - 0.01, 2))
        assert c_at >= 0.25 > c_below, (cogs, broker, dist, rm, c_at, c_below)
        print(f"{cogs:.2f} {broker:.2f} {dist:.2f} {rm:.2f} | ${srp:.2f} {c_at:.4f} {c_below:.4f} {p:.1%}")

print("distributor route (retailer 40%, distributor 25%):")
for cogs in (1.50, 1.20):
    srp = math.ceil(100 * (0.25 + cogs + 0.10) / (0.60 * 0.75 * 0.78) - 1e-9) / 100
    c_at, p = run(DIST, [("cogs", cogs)], srp)
    c_below, _ = run(DIST, [("cogs", cogs)], round(srp - 0.01, 2))
    assert c_at >= 0.25 > c_below
    print(f"{cogs:.2f} | ${srp:.2f} {c_at:.4f} {c_below:.4f} {p if p is None else f'{p:.1%}'}")
