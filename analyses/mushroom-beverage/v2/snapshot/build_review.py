#!/usr/bin/env python3
"""Build review.html: one self-contained page summarizing the v2 mushroom-beverage pricing analysis.
Numbers are hard-coded from the audited v2 runs (8ball CLI, seed 1, 5,000 trials); the CLI is not called.
Only verified numbers appear on the page; scenario files and audits are linked, not rendered.
The v1 page and script are kept in v1/.
Run: python3 build_review.py"""
import html, pathlib

HERE = pathlib.Path(__file__).parent
V2 = HERE / "v2"

# ---------------------------------------------------------------------------
# VERIFIED SWEEP DATA (v2; 8ball CLI, seed 1, 5,000 trials; audited twice).
# Each pair is (swept value, P(cumulative profit at month 18 >= 0)) for the best plan
# (plan-closest: shelf $3.49, Amazon $5.00/can, no DTC ads, $0 launch budget).
# Copied from v2/SUMMARY.md and the audits; do not recompute here.
# ---------------------------------------------------------------------------
OVERHEAD_SWEEP = [(500, .893), (750, .769), (875, .701), (1000, .631), (1250, .492),
                  (1500, .366), (2000, .188), (2500, .082), (3000, .033)]   # $/month
AMAZON_SWEEP = [(50, .001), (100, .020), (150, .088), (200, .236), (250, .441),
                (300, .634), (321, .703), (400, .859), (500, .957)]         # base 12-packs/month at $2.25 reference
VELOCITY_SWEEP = [(1.0, .224), (1.5, .222), (1.75, .254), (2.0, .292), (2.5, .415),
                  (3.0, .609), (3.26, .703), (3.5, .779), (4.0, .914)]      # units/store/week at $3.49


def svg_line(pts, *, title, xlabel, xfmt, xticks, mark=None, mark_label="", color="#2f6f4f"):
    """Minimal inline SVG line chart of P(break-even) (0-100%) with the 70% bar and an optional vertical marker."""
    W, H, L, R, T, B = 520, 260, 64, 28, 34, 40
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    sx = lambda x: L + (x - xs[0]) / (xs[-1] - xs[0]) * (W - L - R)
    sy = lambda y: T + (1 - y) * (H - T - B)
    pct = lambda v: f"{v*100:.1f}%"
    out = [f'<svg viewBox="0 0 {W} {H}" role="img" aria-label="{html.escape(title)}">',
           f'<text x="{L}" y="20" class="ct">{html.escape(title)}</text>']
    for i in range(5):  # y gridlines 0-100%
        v = i / 4
        out.append(f'<line x1="{L}" x2="{W-R}" y1="{sy(v):.1f}" y2="{sy(v):.1f}" class="grid"/>'
                   f'<text x="{L-6}" y="{sy(v)+4:.1f}" class="ax" text-anchor="end">{v*100:.0f}%</text>')
    for x in xticks:
        out.append(f'<text x="{sx(x):.1f}" y="{H-B+18}" class="ax" text-anchor="middle">{xfmt(x)}</text>')
    out.append(f'<text x="{(L+W-R)/2}" y="{H-6}" class="ax" text-anchor="middle">{html.escape(xlabel)}</text>')
    if mark is not None:
        out.append(f'<line x1="{sx(mark):.1f}" x2="{sx(mark):.1f}" y1="{T}" y2="{H-B}" class="mark"/>'
                   f'<text x="{sx(mark)+4:.1f}" y="{T+12}" class="markl">{html.escape(mark_label)}</text>')
    out.append(f'<line x1="{L}" x2="{W-R}" y1="{sy(.7):.1f}" y2="{sy(.7):.1f}" class="ref"/>'
               f'<text x="{W-R}" y="{sy(.7)-6:.1f}" class="refl" text-anchor="end">70% bar</text>')
    out.append(f'<polyline points="{" ".join(f"{sx(x):.1f},{sy(y):.1f}" for x, y in pts)}" '
               f'fill="none" stroke="{color}" stroke-width="2.5"/>')
    out += [f'<circle cx="{sx(x):.1f}" cy="{sy(y):.1f}" r="3.5" fill="{color}"><title>{xfmt(x)}: {pct(y)}</title></circle>'
            for x, y in pts]
    return "".join(out) + "</svg>"


charts = [
    svg_line(OVERHEAD_SWEEP, title="Chance of break-even by month 18 vs monthly overhead",
             xlabel="Monthly overhead ($/month, assumed $1,500)", xfmt=lambda x: f"${x:,.0f}",
             xticks=[500, 1000, 1500, 2000, 2500, 3000], mark=1500, mark_label="assumed $1,500"),
    svg_line(AMAZON_SWEEP, title="Chance of break-even vs Amazon demand",
             xlabel="Base Amazon 12-packs/month at $2.25 reference (assumed 150)", xfmt=lambda x: f"{x:,.0f}",
             xticks=[50, 150, 250, 321, 400, 500], mark=150, mark_label="assumed 150", color="#3b5b8c"),
    svg_line(VELOCITY_SWEEP, title="Chance of break-even vs retail velocity",
             xlabel="Retail velocity at $3.49 (units/store/week)", xfmt=lambda x: f"{x:g}",
             xticks=[1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0], mark=1.75, mark_label="benchmark ~1.75 (BevNET)",
             color="#7a4f8c"),
]

# Scenario detail: scenario.json rows + write-ups, rendered as-is. Their numbers were re-run line by line in
# v2/AUDIT.md and v2/scenarios/AUDIT-supplement.md (audit fixes applied), so they are shown, not just linked.
import json, subprocess
KEYS = ["scenario", "cogs", "budget", "retail_floor", "prices", "cans", "p_velocity", "p_breakeven"]
HEAD = "".join(f"<th>{h}</th>" for h in ["Scenario", "COGS", "Budget", "Retail floor", "Prices (retail / DTC / Amazon)",
                                            "Cans, 18 mo", "P(velocity ≥ 1.5)", "P(break-even)"])


def md(path):
    return subprocess.run(["pandoc", "-f", "gfm", "-t", "html", str(path)], check=True, capture_output=True, text=True).stdout


def scenario_block(d):
    try:
        data = json.loads((d / "scenario.json").read_text())
        rows = "".join(f'<tr class="{html.escape(r.get("status", ""))}">' +
                       "".join(f"<td>{html.escape(str(r.get(k, '—')))}</td>" for k in KEYS) + "</tr>" for r in data["rows"])
    except (ValueError, KeyError, OSError) as e:  # a malformed file should not kill the page
        return f'<p class="note">Skipped {html.escape(d.name)}: bad scenario.json ({html.escape(str(e))})</p>'
    out = (f'<h3>{html.escape(data["title"])}</h3><p>{html.escape(data["headline"])}</p>'
           f'<div class="tw"><table><thead><tr>{HEAD}</tr></thead><tbody>{rows}</tbody></table></div>')
    for name in ("SUMMARY.md", "STRESS.md"):
        if (d / name).exists():
            out += f'<details><summary>{html.escape(d.name)}/{name}</summary>{md(d / name)}</details>'
    return out


detail = "".join(scenario_block(d) for d in [V2] + sorted((V2 / "scenarios").glob("*/")) if (d / "scenario.json").exists())
for f, label in [(V2 / "AUDIT.md", "Audit: core and DTC (v2/AUDIT.md)"),
                 (V2 / "scenarios" / "AUDIT-supplement.md", "Audit: terms, budget, stress (AUDIT-supplement.md)")]:
    if f.exists():
        detail += f'<details><summary>{label}</summary>{md(f)}</details>'

SOURCES = [V2 / "SUMMARY.md", V2 / "scenario.json", V2 / "AUDIT.md", V2 / "scenarios" / "AUDIT-supplement.md"] + [
    f for d in sorted((V2 / "scenarios").glob("*/")) for f in (d / "SUMMARY.md", d / "STRESS.md", d / "scenario.json")]
sources = "".join(f'<li><a href="{html.escape(str(f.relative_to(HERE)))}">{html.escape(str(f.relative_to(HERE)))}</a></li>'
                  for f in SOURCES if f.exists())

page = f"""<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Mushroom beverage pricing — review (v2)</title>
<style>
:root{{--ink:#1d2421;--mute:#5d6a64;--line:#dfe5e1;--bg:#f7f8f6;--good:#2f6f4f;--bad:#a5462f;--warn:#a0761d}}
*{{box-sizing:border-box}}body{{margin:0;font:16px/1.55 system-ui,-apple-system,Segoe UI,sans-serif;color:var(--ink);background:var(--bg)}}
main{{max-width:1080px;margin:0 auto;padding:40px 24px 80px}}
h1{{font-size:2rem;margin:0 0 4px}}h2{{margin:48px 0 12px;font-size:1.35rem}}.sub{{color:var(--mute);margin:0 0 28px}}
.verdict{{background:#fff;border-left:6px solid var(--bad);padding:18px 22px;border-radius:6px;box-shadow:0 1px 2px #0001}}
.verdict b{{color:var(--bad)}}
.kpis{{display:grid;grid-template-columns:repeat(auto-fit,minmax(180px,1fr));gap:12px;margin-top:18px}}
.kpi{{background:#fff;border:1px solid var(--line);border-radius:8px;padding:14px 16px}}
.kpi .v{{font-size:1.6rem;font-weight:700}}.kpi .l{{color:var(--mute);font-size:.85rem}}
.charts{{display:grid;grid-template-columns:repeat(auto-fit,minmax(440px,1fr));gap:14px}}
.charts svg{{background:#fff;border:1px solid var(--line);border-radius:8px;width:100%;height:auto}}
.ct{{font-weight:600;font-size:13px;fill:var(--ink)}}.ax{{font-size:11px;fill:var(--mute)}}
.grid{{stroke:var(--line)}}.ref{{stroke:var(--bad);stroke-dasharray:5 4}}.refl{{font-size:11px;fill:var(--bad)}}
.mark{{stroke:var(--mute);stroke-dasharray:2 3}}.markl{{font-size:10px;fill:var(--mute)}}
table{{width:100%;border-collapse:collapse;background:#fff;font-size:.92rem}}
th,td{{padding:8px 10px;border-bottom:1px solid var(--line);text-align:left;vertical-align:top}}
th{{background:#eef2ef}}
td.fact{{color:var(--good);font-weight:600}}td.assume{{color:var(--warn);font-weight:600}}
.note{{color:var(--mute);font-size:.88rem}}
.tw{{overflow-x:auto}}tr.good td:last-child{{color:var(--good);font-weight:600}}tr.bad td:last-child{{color:var(--bad);font-weight:600}}tr.warn td:last-child{{color:var(--warn);font-weight:600}}
details{{background:#fff;border:1px solid var(--line);border-radius:8px;padding:6px 18px;margin-top:12px}}summary{{cursor:pointer;font-weight:600;padding:8px 0}}details table{{font-size:.85rem}}
code{{background:#eef2ef;padding:1px 4px;border-radius:3px}}
a{{color:#2f5f8c}}
</style></head><body><main>
<h1>Mushroom beverage pricing — review (v2)</h1>
<p class="sub">Best plan: <a href="v2/plan-closest.8ball.yaml"><code>v2/plan-closest.8ball.yaml</code></a> · shelf $3.49 · COGS $1.30 first 10k run, $0.90 after ·
staged retail (self-distributed months 1–6, distributor months 7–18), Amazon, paid-only DTC · 18-month Monte Carlo (8ball, seed 1, 5,000 trials; audited twice).
Goal: $0.25/can floor in every channel, ≥ 70% chance of break-even by month 18, ≥ 70% chance retail velocity ≥ 1.5 u/s/w.
Previous version: <a href="v1/review.html">v1/review.html</a>.</p>

<div class="verdict"><b>Verdict: no plan meets the brief.</b>
The best plan has a <b>36.6% chance of break-even by month 18</b> against a 70% bar.
The gap is small: 18-month contribution is $35.4k against $38.0k of costs ($27.0k overhead, ~$9.6k new-door costs, ~$1.4k storage).
<b>Recommendation: launch only as a gated pilot.</b> The plan passes if <b>one</b> of these turns out true:
<ul>
<li>monthly overhead ≤ $875 (70.1%);</li>
<li>Amazon demand ≥ ~321 packs/month at the $2.25 reference (70.3%);</li>
<li>retail velocity ≥ ~3.26 units/store/week (70.3%).</li>
</ul>
<b>Change from v1:</b> v1's staged plan reached 86% only by assuming ~300 unpaid DTC orders/month.
With DTC ~0 without marketing that path is gone, even though COGS fell to $0.90 and expiry write-offs vanished.</div>

<div class="kpis">
<div class="kpi"><div class="v">36.6%</div><div class="l">chance of break-even by month 18, best plan (bar 70%)</div></div>
<div class="kpi"><div class="v">−$2.6k</div><div class="l">mean profit at month 18 (P50 −$4.7k; P10 −$18.3k, P90 +$15.8k)</div></div>
<div class="kpi"><div class="v">51.2k</div><div class="l">mean cans in 18 months: retail 37.1k, Amazon 14.2k, DTC 0 (P10 15.9k, P90 88.8k)</div></div>
<div class="kpi"><div class="v">$22.2k</div><div class="l">peak cash need, P50 (P10 $12.1k, P90 $30.8k)</div></div>
<div class="kpi"><div class="v">77.6%</div><div class="l">chance retail velocity ≥ 1.5 u/s/w (bar 70%: met)</div></div>
</div>

<h2>Best plan</h2>
<ul>
<li>Shelf $3.49, Amazon $5.00/can, no DTC ads (so DTC sells nothing), $0 launch budget.</li>
<li>First 10k run sells out in month 6 / 8 / 12 (P10 / P50 / P90).</li>
<li>Biggest risk: Amazon demand at $5.00 (2.2× the reference) and price sensitivity. Total Sobol index on profit: Amazon packs 0.57, elasticity 0.30.</li>
</ul>

<h2>What moves the answer</h2>
<p class="note">Each point is a 5,000-trial run of the best plan with one input changed; the y-axis is the chance of break-even by month 18. Hard-coded from the audited v2 sweeps.
Every $1,500/month of overhead costs $27k over 18 months.</p>
<div class="charts">{''.join(charts)}</div>

<h2>Owner facts vs assumptions</h2>
<table><thead><tr><th>Input</th><th>Value used</th><th>Status</th></tr></thead><tbody>
<tr><td>COGS</td><td>$1.30/can for the first 10,000 cans (first run, MOQ 10k); $0.90/can for every later run</td><td class="fact">Owner fact</td></tr>
<tr><td>Retail shelf price</td><td>$3.49, fixed</td><td class="fact">Owner fact</td></tr>
<tr><td>Shelf life</td><td>3 years (no expiry within 18 months)</td><td class="fact">Owner fact</td></tr>
<tr><td>DTC demand</td><td>~0 without paid marketing</td><td class="fact">Owner fact</td></tr>
<tr><td>Retail route</td><td>Months 1–6 self-distributed to ~30–60 independents; months 7–18 via distributor. Retailer 35%, distributor 25%, trade 15%, deductions 2%, freight $0.10</td><td class="fact">Owner fact</td></tr>
<tr><td>Constraints</td><td>$0.25/can floor in every channel; ≥ 70% chance of break-even by month 18; ≥ 70% chance retail velocity ≥ 1.5 u/s/w</td><td class="fact">Owner brief</td></tr>
<tr><td>Monthly overhead</td><td>$1,500</td><td class="assume">Assumption, not confirmed</td></tr>
<tr><td>Amazon demand</td><td>50 / 150 / 500 12-packs/month at $2.25 reference (no benchmark)</td><td class="assume">Assumption, not confirmed</td></tr>
<tr><td>Co-packer setup</td><td>$1.30 read as all-in, including setup</td><td class="assume">Assumption, not confirmed</td></tr>
</tbody></table>

<h2>Per-can contribution at $3.49</h2>
<table><thead><tr><th>Channel</th><th>First run ($1.30)</th><th>Later runs ($0.90)</th></tr></thead><tbody>
<tr><td>Self-distributed retail</td><td>$0.18 (misses floor by $0.07)</td><td>$0.58</td></tr>
<tr><td>Distributor retail</td><td>$0.01</td><td>$0.41</td></tr>
<tr><td>DTC price needed for the $0.25 floor</td><td>$3.17</td><td>$2.76</td></tr>
<tr><td>Amazon price needed for the $0.25 floor</td><td>$3.47</td><td>$2.87</td></tr>
</tbody></table>
<p class="note">Total first-run floor shortfall ~$594 (P10 $161, P90 $1,148). Fixes for the first run: route cost ≤ $0.23/can, or trade ≤ 12%, or retailer margin ≤ 32.7%.</p>

<h2>What does not fix it</h2>
<ul>
<li><b>Launch budget</b> is pure cost: $25k → 4.2%, $50k → 0.1%. The plan affords $0; it is ~$11.2k short at $1,500 overhead and ~$38.2k short at $3,000.</li>
<li><b>Trade terms alone</b>: worst 15.0%, owner terms 36.6%, best 63.4% (retailer 30% / trade 10% / route $0.15 / distributor 20%). Distributor margin is the lever: ~9 points per 5 points of margin.</li>
<li><b>More doors</b>: 64% even at 5,000 doors.</li>
<li><b>Paid DTC</b>: LTV/CAC 0.23–0.52 across $3–$5. Ads add profit only if CAC ≤ $22.3; they meet 70% only at CAC ≤ $18.0 with $5k/month at $5.00. Research CAC is $25–80.</li>
<li><b>Distributor from day one</b> at 40/25/20 fails the floor even at $0.90 ($0.225/can) and reaches only 23% with the floor waived.</li>
</ul>
<p><b>Combinations</b> (audit spot checks on temporary copies; optimistic where a value is pinned):
overhead $1,000 alone 63.1%; overhead $1,000 + Amazon 250 packs 80.1%; overhead $1,200 + retailer 30% / trade 10% / distributor 20% 75.6%.</p>

<h2>Stress tests</h2>
<table><thead><tr><th>Case</th><th>P(break-even)</th></tr></thead><tbody>
<tr><td>Plan as is</td><td>36.6%</td></tr>
<tr><td>Velocity 1.0 all months</td><td>22.4%</td></tr>
<tr><td>Velocity 1.0 in months 1–6 only</td><td>34.5%</td></tr>
<tr><td>Elasticity −2.2</td><td>8.7%</td></tr>
<tr><td>Self-distribution cost $0.50/can</td><td>35.3%</td></tr>
<tr><td>$5k/month DTC ads at CAC $80</td><td>0.0%</td></tr>
</tbody></table>

<h2>Kill criteria</h2>
<table><thead><tr><th>Metric</th><th>Kill at month 3</th><th>Kill at month 6</th><th>Go line (P(break-even) if met)</th></tr></thead><tbody>
<tr><td>Total cans sold</td><td>&lt; 2,500 (months 1–3)</td><td>&lt; 6,000 (months 1–6)</td><td>≥ 3,400 by month 3 / ≥ 6,800 by month 6 (73%)</td></tr>
<tr><td>Amazon packs/month at $5.00</td><td>&lt; 40</td><td>&lt; 50</td><td>≥ 62 (71%)</td></tr>
<tr><td>Retail velocity (u/s/w)</td><td>&lt; 1.5</td><td>&lt; 1.5 before signing the distributor</td><td>≥ 3.0 (71%)</td></tr>
<tr><td>Overhead run-rate</td><td colspan="2">&gt; $1,500/month</td><td>≤ $875/month</td></tr>
<tr><td>Cumulative cash</td><td>—</td><td>worse than −$15.2k</td><td>—</td></tr>
</tbody></table>
<p class="note">Rule: any kill line → do not order the second 10k run or sign the distributor expansion. Go = at least one go line and no kill line.</p>

<h2>Next 3 experiments</h2>
<ol>
<li><b>Quote real overhead and confirm $1.30 is all-in</b> (cost $0, ~1 week). A separate $5k setup fee drops the plan to 26%.</li>
<li><b>Amazon listing at $5.00</b> with first-run cans, 4–8 weeks, TACoS 18%: go ≥ 62 packs/month, kill &lt; 40.</li>
<li><b>Weekly scan data from 10–15 self-distributed doors</b> in months 1–2: kill &lt; 1.5, go ≥ 3.0 u/s/w. This decides whether to sign the distributor in month 7.</li>
</ol>

<h2>Owner decisions</h2>
<ul>
<li>Confirm monthly overhead (target ≤ $875).</li>
<li>Confirm $1.30 includes co-packer setup.</li>
<li>Accept the ~$594 first-run floor shortfall, or negotiate route cost / trade.</li>
<li>Decide whether Amazon at $5.00/can ($60 per 12-pack vs competitors at $1.89–2.50) fits the brand.</li>
</ul>

<h2>Scenario detail (audited)</h2>
<p class="note">Every row was re-run by an independent auditor (seed 1). "$4.90 (no ads)" is the DTC price the optimizer holds while spending $0 on acquisition, so DTC sells nothing.</p>
{detail}

<h2>Sources</h2>
<p class="note">Scenario runs and audits behind the numbers above. P(break-even) close to 70% is sensitive to simulation noise.</p>
<ul>{sources}</ul>

<p class="note">Best plan: <a href="v2/plan-closest.8ball.yaml">v2/plan-closest.8ball.yaml</a> · Slide deck: <a href="pricing-deck.html">pricing-deck.html</a> ·
Previous version: <a href="v1/review.html">v1/review.html</a> · Rebuild this page: <code>python3 build_review.py</code></p>
</main></body></html>"""

(HERE / "review.html").write_text(page)
print("wrote", HERE / "review.html")
