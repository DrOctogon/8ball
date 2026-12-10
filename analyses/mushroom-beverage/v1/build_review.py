#!/usr/bin/env python3
"""Build review.html: one self-contained page summarizing the mushroom-beverage pricing analysis.
Chart data comes live from the 8ball CLI (seed 1); prose comes from RESULTS.md / research.md via pandoc.
Run: python3 build_review.py"""
import html, json, subprocess, pathlib

HERE = pathlib.Path(__file__).parent
CLI = str(HERE / "../../target/release/8ball")
MODEL = str(HERE / "mushroom-pricing.8ball.yaml")


def table(output, stat, threshold=None):
    cmd = [CLI, "decision-table", MODEL, "--vars", "retail_srp", "--output", output,
           "--stat", stat, "--points", "11", "--seed", "1", "--json"]
    if threshold is not None:
        cmd += ["--threshold", str(threshold)]
    d = json.loads(subprocess.run(cmd, check=True, capture_output=True, text=True).stdout)
    return [round(x, 2) for x in d["values"][0]], [c[0] for c in d["cells"]]


def md(path):
    return subprocess.run(["pandoc", "-f", "gfm", "-t", "html", str(path)],
                          check=True, capture_output=True, text=True).stdout


def svg_line(xs, ys, *, title, fmt, ref=None, ref_label="", color="#2f6f4f", lo=None, hi=None):
    """Minimal inline SVG line chart with an optional horizontal reference line."""
    W, H, L, R, T, B = 520, 260, 64, 16, 34, 40
    if lo is None or hi is None:  # auto range with padding; explicit bounds (e.g. 0-100%) stay exact
        lo = min(ys + ([ref] if ref is not None else []))
        hi = max(ys + ([ref] if ref is not None else []))
        pad = (hi - lo) * 0.08 or 1
        lo, hi = lo - pad, hi + pad
    sx = lambda x: L + (x - xs[0]) / (xs[-1] - xs[0]) * (W - L - R)
    sy = lambda y: T + (hi - y) / (hi - lo) * (H - T - B)
    pts = " ".join(f"{sx(x):.1f},{sy(y):.1f}" for x, y in zip(xs, ys))
    out = [f'<svg viewBox="0 0 {W} {H}" role="img" aria-label="{html.escape(title)}">',
           f'<text x="{L}" y="20" class="ct">{html.escape(title)}</text>']
    for i in range(5):  # y gridlines
        v = lo + (hi - lo) * i / 4
        out.append(f'<line x1="{L}" x2="{W-R}" y1="{sy(v):.1f}" y2="{sy(v):.1f}" class="grid"/>'
                   f'<text x="{L-6}" y="{sy(v)+4:.1f}" class="ax" text-anchor="end">{fmt(v)}</text>')
    for x in xs[::2]:
        out.append(f'<text x="{sx(x):.1f}" y="{H-B+18}" class="ax" text-anchor="middle">${x:.2f}</text>')
    out.append(f'<text x="{(L+W-R)/2}" y="{H-6}" class="ax" text-anchor="middle">Retail shelf price (SRP)</text>')
    if ref is not None:
        out.append(f'<line x1="{L}" x2="{W-R}" y1="{sy(ref):.1f}" y2="{sy(ref):.1f}" class="ref"/>'
                   f'<text x="{W-R}" y="{sy(ref)-6:.1f}" class="refl" text-anchor="end">{html.escape(ref_label)}</text>')
    out.append(f'<polyline points="{pts}" fill="none" stroke="{color}" stroke-width="2.5"/>')
    out += [f'<circle cx="{sx(x):.1f}" cy="{sy(y):.1f}" r="3.5" fill="{color}"><title>${x:.2f}: {fmt(y)}</title></circle>'
            for x, y in zip(xs, ys)]
    return "".join(out) + "</svg>"


xs, vel = table("retail_velocity", "prob_above", 1.5)
_, contrib = table("retail_contribution", "mean")
_, units = table("total_units", "mean")
_, profit = table("cumulative_profit_m18", "median")

pct = lambda v: f"{v*100:.0f}%"
usd = lambda v: f"{'−' if v < 0 else ''}${abs(v):,.2f}"
k = lambda v: f"{v/1000:,.0f}k"
kusd = lambda v: f"{'−' if v < 0 else ''}${abs(v)/1000:,.0f}k"

charts = [
    svg_line(xs, vel, title="Chance retail velocity stays ≥ 1.5 u/s/w", fmt=pct, ref=0.70,
             ref_label="70% bar", lo=0, hi=1),
    svg_line(xs, contrib, title="Retail contribution per can (via distributor)", fmt=usd, ref=0.25,
             ref_label="$0.25 floor", color="#a5462f"),
    svg_line(xs, units, title="Expected cans sold, 18 months", fmt=k, color="#3b5b8c"),
    svg_line(xs, profit, title="Median cumulative profit at month 18", fmt=kusd, ref=0,
             ref_label="break-even", color="#7a4f8c"),
]

# Scenario results from optimize --seed 1 runs (see RESULTS.md; re-run with the commands listed there).
scenarios = [
    ("Brief as given", "$1.50", "$250k", "Yes", "Infeasible", "—", "—", "0%", "bad"),
    ("Closest to brief", "$1.50", "$250k", "Yes (retail ignored)", "$3.59 / $2.80 / $3.80", "195k", "74%", "0%", "bad"),
    ("Lower COGS", "$0.90", "$100k", "Yes", "$3.59 / $3.20 / $3.60", "175k", "74%", "71%", "good"),
    ("Retail as loss-leader", "$1.50", "$0", "No", "$3.39 / $2.90 / $4.70", "188k", "80%", "71%", "warn"),
    ("Retail as loss-leader", "$1.50", "$50k", "No", "$3.59 / $4.40 / $4.90", "129k", "74%", "70%", "warn"),
    ("Retail as loss-leader", "$1.50", "≥ $100k", "No", "Infeasible", "—", "—", "&lt; 70%", "bad"),
    ("Lower COGS", "$1.00", "$100–250k", "Yes", "Infeasible", "—", "—", "&lt; 70%", "bad"),
]
rows = "".join(
    f'<tr class="{c}"><td>{a}</td><td>{b}</td><td>{bud}</td><td>{fl}</td><td>{p}</td>'
    f'<td>{u}</td><td>{v}</td><td><b>{be}</b></td></tr>'
    for a, b, bud, fl, p, u, v, be, c in scenarios)

THEAD = ('<thead><tr><th>Scenario</th><th>COGS</th><th>Launch budget</th><th>Retail $0.25 floor</th>'
         '<th>Best prices (retail / DTC / Amazon)</th><th>Cans, 18 mo</th><th>P(velocity ≥ 1.5)</th>'
         '<th>P(break-even)</th></tr></thead>')
KEYS = ["scenario", "cogs", "budget", "retail_floor", "prices", "cans", "p_velocity", "p_breakeven"]


def scenario_section(d):
    """One follow-up scenario written by a subagent: scenarios/<name>/scenario.json + SUMMARY.md."""
    data = json.loads((d / "scenario.json").read_text())
    body = "".join(
        f'<tr class="{html.escape(r.get("status", ""))}">'
        + "".join(f"<td>{html.escape(str(r.get(key, '—')))}</td>" for key in KEYS) + "</tr>"
        for r in data["rows"])
    summary = md(d / "SUMMARY.md") if (d / "SUMMARY.md").exists() else ""
    return (f'<h3>{html.escape(data["title"])}</h3><p>{html.escape(data["headline"])}</p>'
            f'<table>{THEAD}<tbody>{body}</tbody></table>'
            f'<details><summary>Details ({d.name}/SUMMARY.md)</summary>{summary}</details>')


followups = ""
for d in sorted((HERE / "scenarios").glob("*/")):
    if (d / "scenario.json").exists():
        try:
            followups += scenario_section(d)
        except (ValueError, KeyError) as e:  # a malformed subagent file should not kill the page
            followups += f'<p class="note">Skipped {d.name}: bad scenario.json ({html.escape(str(e))})</p>'
audit = HERE / "scenarios" / "AUDIT.md"
if audit.exists():
    followups += f'<details open><summary>Audit and synthesis (scenarios/AUDIT.md)</summary>{md(audit)}</details>'
if followups:
    followups = '<h2>Follow-up scenarios</h2>' + followups

# Ideal end-to-end plan (ideal/): shown first because it is the recommendation.
IDEAL = HERE / "ideal"
ideal = ""
if (IDEAL / "scenario.json").exists():
    try:
        ideal = scenario_section(IDEAL)
    except (ValueError, KeyError) as e:
        ideal = f'<p class="note">Skipped ideal: bad scenario.json ({html.escape(str(e))})</p>'
    for f, label in [(IDEAL / "stress" / "STRESS.md", "Stress test: what must be true, kill criteria, experiments"),
                     (IDEAL / "AUDIT.md", "Independent audit of the ideal model")]:
        if f.exists():
            ideal += f'<details><summary>{label}</summary>{md(f)}</details>'
    ideal = '<h2>Ideal plan (end-to-end model)</h2>' + ideal

page = f"""<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Mushroom beverage pricing — review</title>
<style>
:root{{--ink:#1d2421;--mute:#5d6a64;--line:#dfe5e1;--bg:#f7f8f6;--good:#2f6f4f;--bad:#a5462f;--warn:#a0761d}}
*{{box-sizing:border-box}}body{{margin:0;font:16px/1.55 system-ui,-apple-system,Segoe UI,sans-serif;color:var(--ink);background:var(--bg)}}
main{{max-width:1080px;margin:0 auto;padding:40px 24px 80px}}
h1{{font-size:2rem;margin:0 0 4px}}h2{{margin:48px 0 12px;font-size:1.35rem}}.sub{{color:var(--mute);margin:0 0 28px}}
.verdict{{background:#fff;border-left:6px solid var(--bad);padding:18px 22px;border-radius:6px;box-shadow:0 1px 2px #0001}}
.verdict b{{color:var(--bad)}}
.kpis{{display:grid;grid-template-columns:repeat(auto-fit,minmax(200px,1fr));gap:12px;margin-top:18px}}
.kpi{{background:#fff;border:1px solid var(--line);border-radius:8px;padding:14px 16px}}
.kpi .v{{font-size:1.6rem;font-weight:700}}.kpi .l{{color:var(--mute);font-size:.85rem}}
.charts{{display:grid;grid-template-columns:repeat(auto-fit,minmax(440px,1fr));gap:14px}}
.charts svg{{background:#fff;border:1px solid var(--line);border-radius:8px;width:100%;height:auto}}
.ct{{font-weight:600;font-size:13px;fill:var(--ink)}}.ax{{font-size:11px;fill:var(--mute)}}
.grid{{stroke:var(--line)}}.ref{{stroke:var(--bad);stroke-dasharray:5 4}}.refl{{font-size:11px;fill:var(--bad)}}
table{{width:100%;border-collapse:collapse;background:#fff;font-size:.92rem}}
th,td{{padding:8px 10px;border-bottom:1px solid var(--line);text-align:left;vertical-align:top}}
th{{background:#eef2ef}}tr.good td:last-child{{color:var(--good)}}tr.bad td:last-child{{color:var(--bad)}}tr.warn td:last-child{{color:var(--warn)}}
.note{{color:var(--mute);font-size:.88rem}}
details{{background:#fff;border:1px solid var(--line);border-radius:8px;padding:6px 18px;margin-top:12px}}
summary{{cursor:pointer;font-weight:600;padding:8px 0}}
details table{{font-size:.85rem}}code{{background:#eef2ef;padding:1px 4px;border-radius:3px}}
a{{color:#2f5f8c}}
</style></head><body><main>
<h1>Mushroom beverage pricing — review</h1>
<p class="sub">Ideal model: <code>ideal/ideal-plan.8ball.yaml</code> · 12 oz can · COGS $1.50 · retail via distributor, DTC, Amazon · 18-month Monte Carlo + optimization (8ball, seed 1).
Goal: maximize volume and retail sell-through, with a $0.25/can floor in every channel and ≥ 70% chance of break-even by month 18.</p>

<div class="verdict"><b>Verdict: the brief is achievable only as a lean, staged launch.</b>
The plan:
<ul>
<li>Make 7.2k-can pilot runs in months 1–6, delivering yourself to about 45 stores.</li>
<li>From month 7, make 50k-can runs (COGS about $1.05) and sell through a distributor.</li>
<li>Price at $3.49 retail, $5.00 DTC and $4.50 Amazon.</li>
<li>Spend <b>$0 on launch marketing and $0 on paid DTC</b>.</li>
</ul>
That gives an <b>86% chance of break-even by month 18</b> and 82k cans, with every floor met, <b>if about 250–300 DTC orders a month arrive without paid marketing</b>.
That organic demand is the one thing to prove before you commit. Paid DTC loses money (LTV/CAC about 0.35), and a $50k+ launch budget sinks every plan.
<b>The as-specified plan</b> ($1.50 COGS, $250k budget, distributor from day one) <b>has a 0% chance of break-even.</b></div>

<div class="kpis">
<div class="kpi"><div class="v">86%</div><div class="l">chance of break-even by month 18, ideal plan (74% at 250 unpaid orders/month)</div></div>
<div class="kpi"><div class="v">82k</div><div class="l">cans in 18 months, ideal plan (P5 40k, P95 132k)</div></div>
<div class="kpi"><div class="v">$51k</div><div class="l">peak cash need, median (P95 $70k): mostly inventory</div></div>
<div class="kpi"><div class="v">≥250/mo</div><div class="l">unpaid DTC orders needed at $0 budget; each +$25k of budget needs about +100</div></div>
</div>

{ideal}

<h2>The retail trade-off</h2>
<p class="note">Each point is a 5,000-trial simulation with the retail SRP fixed and DTC/Amazon at their initial prices. Live from <code>8ball decision-table</code>.
Velocity needs a low price; contribution needs a high one. The two curves never clear their bars at the same SRP.</p>
<div class="charts">{''.join(charts)}</div>

<h2>Scenarios</h2>
<table>{THEAD}<tbody>{rows}</tbody></table>
<p class="note">From <code>8ball optimize --seed 1</code> on the model and scratch variants. P(break-even) close to 70% is close to the threshold and sensitive to simulation noise.</p>

{followups}

<h2>Review checklist</h2>
<ul>
<li><b>DTC demand is a guess.</b> Orders/month (100–1,000) drives 66% of volume variance. Real test-order data would change the answer most.</li>
<li><b>Direct-to-store is not modeled.</b> The research recommends it until COGS drops, and it is the next model to build.</li>
<li><b>Terms are fixed at their likely values</b>: retailer 40%, distributor 25%, trade 20%. A 15% distributor margin moves the floor SRP from about $5.27 to about $4.65.</li>
<li><b>Not modeled:</b> DTC repeat/churn, delisting within the 18 months, cannibalization between channels.</li>
<li>The 70% velocity bar and the $0.25 floor are modeling choices. Change them in <code>mushroom-pricing.8ball.yaml</code> and rebuild.</li>
</ul>

<h2>Full write-up and sources</h2>
<details open><summary>Analysis results (RESULTS.md)</summary>{md(HERE / "RESULTS.md")}</details>
<details><summary>Research brief with sources (research.md)</summary>{md(HERE / "research.md")}</details>
<p class="note">Model: <code>mushroom-pricing.8ball.yaml</code> · Slide deck: <a href="pricing-deck.html">pricing-deck.html</a> · Full simulation report: <a href="model-report.html">model-report.html</a> ·
Rebuild this page: <code>python3 build_review.py</code></p>
</main></body></html>"""

(HERE / "review.html").write_text(page)
print("wrote", HERE / "review.html")
