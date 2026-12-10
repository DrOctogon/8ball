#!/usr/bin/env python3
"""Build review.html: one self-contained page summarizing the v3 mushroom-beverage pricing analysis
(two drinks, $3.50 online). Numbers are hard-coded from the verified runs (8ball CLI, seed 1, 5,000 trials);
the CLI is not called. The v2 page and script are kept in v2/snapshot/, v1 in v1/.
Run: python3 build_review.py"""
import html, pathlib

HERE = pathlib.Path(__file__).parent
V2 = HERE / "v2"

# ---------------------------------------------------------------------------
# VERIFIED DATA (v3; 8ball CLI, seed 1, 5,000 trials). All values are chance of profit in percent.
# Copied from v2/coffee/RESULTS.md and v2/checks/CHECKS.md; do not recompute here.
# ---------------------------------------------------------------------------
# Check A: one drink, month 18, overhead $1,500. (Amazon $/can, chance of profit)
AMAZON_PRICE = [(2.50, 0.0), (2.90, 1.6), (3.00, 2.9), (3.50, 15.9), (4.00, 26.5), (4.50, 32.9), (5.00, 36.6)]
# (month judged, chance of profit), overhead $1,500
HORIZON_TWO = [(18, 30.3), (24, 56.7), (30, 69.4), (36, 75.9)]                           # two drinks, $3.50 online
HORIZON_ONE = [(18, 15.9), (24, 33.8), (30, 44.3), (36, 50.9)]                           # one drink, $3.50 online
HORIZON_ONE_500 = [(18, 36.6), (21, 46.5), (24, 53.9), (27, 58.5), (30, 62.1), (36, 66.6)]  # check B: one drink, $5.00
# $/month overhead: (two drinks m18, two drinks m24, one drink m18, one drink m24), $3.50 online
OVERHEAD = {875: (57.5, 81.1, 50.6, 70.2), 1000: (51.5, 76.6, 41.9, 62.5), 1250: (40.1, 66.8, 26.5, 46.9),
            1500: (30.3, 56.7, 15.9, 33.8), 2000: (15.0, 39.2, 3.3, 14.5)}
# coffee demand ratio: chance of profit at cannibalization (10%, 25%, 50%), two drinks, $3.50 online
COFFEE_M18 = {0.5: (14.1, 9.9, 5.0), 0.75: (27.1, 20.3, 9.9), 1.0: (41.0, 32.0, 16.8),
              1.25: (52.8, 43.0, 24.0), 1.5: (63.1, 52.8, 32.0)}
COFFEE_M24 = {0.5: (40.7, 35.3, 25.3), 0.75: (55.3, 48.2, 35.3), 1.0: (66.8, 59.4, 44.0),
              1.25: (75.5, 68.5, 52.2), 1.5: (81.4, 75.5, 59.4)}
# The same run appears in several tables; a typo in one copy fails here.
assert OVERHEAD[1500] == (HORIZON_TWO[0][1], HORIZON_TWO[1][1], HORIZON_ONE[0][1], HORIZON_ONE[1][1])
assert dict(AMAZON_PRICE)[3.50] == HORIZON_ONE[0][1] and dict(AMAZON_PRICE)[5.00] == HORIZON_ONE_500[0][1]


def svg_line(series, *, title, xlabel, xfmt, xticks, mark=None, mark_label=""):
    """Minimal inline SVG line chart of chance of profit (0-100%) with the 70% bar and an optional vertical marker.
    series is a list of (label, color, [(x, percent), ...]); labels are drawn as a legend when there is more than one."""
    W, H, L, R, T, B = 520, 260, 64, 28, 34, 40
    xs = [x for _, _, pts in series for x, _ in pts]
    lo, hi = min(xs), max(xs)
    sx = lambda x: L + (x - lo) / (hi - lo) * (W - L - R)
    sy = lambda y: T + (1 - y / 100) * (H - T - B)
    out = [f'<svg viewBox="0 0 {W} {H}" role="img" aria-label="{html.escape(title)}">',
           f'<text x="{L}" y="20" class="ct">{html.escape(title)}</text>']
    for v in (0, 25, 50, 75, 100):  # y gridlines
        out.append(f'<line x1="{L}" x2="{W-R}" y1="{sy(v):.1f}" y2="{sy(v):.1f}" class="grid"/>'
                   f'<text x="{L-6}" y="{sy(v)+4:.1f}" class="ax" text-anchor="end">{v}%</text>')
    for x in xticks:
        out.append(f'<text x="{sx(x):.1f}" y="{H-B+18}" class="ax" text-anchor="middle">{xfmt(x)}</text>')
    out.append(f'<text x="{(L+W-R)/2}" y="{H-6}" class="ax" text-anchor="middle">{html.escape(xlabel)}</text>')
    if mark is not None:
        out.append(f'<line x1="{sx(mark):.1f}" x2="{sx(mark):.1f}" y1="{T}" y2="{H-B}" class="mark"/>'
                   f'<text x="{sx(mark)+4:.1f}" y="{T+12}" class="markl">{html.escape(mark_label)}</text>')
    out.append(f'<line x1="{L}" x2="{W-R}" y1="{sy(70):.1f}" y2="{sy(70):.1f}" class="ref"/>'
               f'<text x="{L+6}" y="{sy(70)-6:.1f}" class="refl">70% bar</text>')
    for i, (label, color, pts) in enumerate(series):
        out.append(f'<polyline points="{" ".join(f"{sx(x):.1f},{sy(y):.1f}" for x, y in pts)}" '
                   f'fill="none" stroke="{color}" stroke-width="2.5"/>')
        out += [f'<circle cx="{sx(x):.1f}" cy="{sy(y):.1f}" r="3.5" fill="{color}">'
                f'<title>{html.escape(label)} {xfmt(x)}: {y:.1f}%</title></circle>' for x, y in pts]
        if len(series) > 1:  # legend, bottom right of the plot area
            ly = H - B - 10 - 15 * (len(series) - 1 - i)
            out.append(f'<line x1="{W-R-190}" x2="{W-R-172}" y1="{ly-4}" y2="{ly-4}" stroke="{color}" stroke-width="2.5"/>'
                       f'<text x="{W-R-166}" y="{ly}" class="ax">{html.escape(label)}</text>')
    return "".join(out) + "</svg>"


charts = [
    svg_line([("One drink", "#3b5b8c", AMAZON_PRICE)],
             title="Chance of profit by month 18 vs Amazon price (one drink)",
             xlabel="Amazon price per can (competitors sell at $1.89–2.50)", xfmt=lambda x: f"${x:.2f}",
             xticks=[2.5, 3.0, 3.5, 4.0, 4.5, 5.0], mark=3.5, mark_label="chosen $3.50"),
    svg_line([("Two drinks, $3.50 online", "#2f6f4f", HORIZON_TWO),
              ("One drink, $3.50 online", "#3b5b8c", HORIZON_ONE),
              ("One drink, $5.00 online", "#7a4f8c", HORIZON_ONE_500)],
             title="Chance of profit vs the month break-even is judged",
             xlabel="Break-even month (overhead $1,500)", xfmt=lambda x: f"{x:g}",
             xticks=[18, 21, 24, 27, 30, 36], mark=18, mark_label="brief: month 18"),
]


def pc(v):
    """Percent table cell; values at or above the 70% bar are highlighted."""
    return f'<td class="hit">{v:.1f}%</td>' if v >= 70 else f"<td>{v:.1f}%</td>"


overhead_rows = "".join(f"<tr><td>${o:,}{' (assumed)' if o == 1500 else ''}</td>{''.join(pc(v) for v in vals)}</tr>"
                        for o, vals in OVERHEAD.items())


def coffee_table(grid):
    rows = "".join(f"<tr><td>{r:g}×</td>{''.join(pc(v) for v in vals)}</tr>" for r, vals in grid.items())
    return ('<table><thead><tr><th>Coffee demand ÷ first drink\'s</th><th>Cannibalization 10%</th>'
            f'<th>25%</th><th>50%</th></tr></thead><tbody>{rows}</tbody></table>')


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
    out = (f'<h4>{html.escape(data["title"])}</h4><p>{html.escape(data["headline"])}</p>'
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

page = f"""<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Mushroom beverage pricing — review (v3)</title>
<style>
:root{{--ink:#1d2421;--mute:#5d6a64;--line:#dfe5e1;--bg:#f7f8f6;--good:#2f6f4f;--bad:#a5462f;--warn:#a0761d}}
*{{box-sizing:border-box}}body{{margin:0;font:16px/1.55 system-ui,-apple-system,Segoe UI,sans-serif;color:var(--ink);background:var(--bg)}}
main{{max-width:1080px;margin:0 auto;padding:40px 24px 80px}}
h1{{font-size:2rem;margin:0 0 4px}}h2{{margin:48px 0 12px;font-size:1.35rem}}h3{{margin:26px 0 8px;font-size:1.08rem}}.sub{{color:var(--mute);margin:0 0 28px}}
.verdict{{background:#fff;border-left:6px solid var(--bad);padding:18px 22px;border-radius:6px;box-shadow:0 1px 2px #0001}}
.verdict b{{color:var(--bad)}}
.kpis{{display:grid;grid-template-columns:repeat(auto-fit,minmax(280px,1fr));gap:12px;margin-top:18px}}
.kpi{{background:#fff;border:1px solid var(--line);border-radius:8px;padding:14px 16px}}
.kpi .v{{font-size:1.6rem;font-weight:700}}.kpi .l{{color:var(--mute);font-size:.85rem}}
.charts,.cols{{display:grid;grid-template-columns:repeat(auto-fit,minmax(440px,1fr));gap:14px}}
.charts svg{{background:#fff;border:1px solid var(--line);border-radius:8px;width:100%;height:auto}}
.ct{{font-weight:600;font-size:13px;fill:var(--ink)}}.ax{{font-size:11px;fill:var(--mute)}}
.grid{{stroke:var(--line)}}.ref{{stroke:var(--bad);stroke-dasharray:5 4}}.refl{{font-size:11px;fill:var(--bad)}}
.mark{{stroke:var(--mute);stroke-dasharray:2 3}}.markl{{font-size:10px;fill:var(--mute)}}
table{{width:100%;border-collapse:collapse;background:#fff;font-size:.92rem}}
th,td{{padding:8px 10px;border-bottom:1px solid var(--line);text-align:left;vertical-align:top}}
th{{background:#eef2ef}}
.cols table{{table-layout:fixed}}.cols h3{{margin-top:8px}}
td.hit{{background:#e3f1e8;color:var(--good);font-weight:700}}
td.fact{{color:var(--good);font-weight:600}}td.assume{{color:var(--warn);font-weight:600}}
.note{{color:var(--mute);font-size:.88rem}}
.tw{{overflow-x:auto}}tr.good td:last-child{{color:var(--good);font-weight:600}}tr.bad td:last-child{{color:var(--bad);font-weight:600}}tr.warn td:last-child{{color:var(--warn);font-weight:600}}
details{{background:#fff;border:1px solid var(--line);border-radius:8px;padding:6px 18px;margin-top:12px}}summary{{cursor:pointer;font-weight:600;padding:8px 0}}details table{{font-size:.85rem}}details h2{{margin-top:22px}}
code{{background:#eef2ef;padding:1px 4px;border-radius:3px}}
a{{color:#2f5f8c}}
</style></head><body><main>
<h1>Mushroom beverage pricing — review (v3)</h1>
<p class="sub">Two drinks: the first drink plus a coffee mushroom elixir launched in month 7 ·
model <a href="v2/coffee/two-sku.8ball.yaml"><code>v2/coffee/two-sku.8ball.yaml</code></a> · shelf $3.49 · online $3.50/can ·
COGS $1.30 for the first 10,000 cans of each drink, $0.90 after · staged retail (self-delivered months 1–6, distributor months 7–18), Amazon, no DTC ads ·
Monte Carlo (8ball, seed 1, 5,000 trials).
Goal: $0.25/can floor in every channel, ≥ 70% chance of break-even by month 18, ≥ 70% chance retail velocity ≥ 1.5 units/store/week.
Previous version: <a href="v2/snapshot/review.html">v2/snapshot/review.html</a>.</p>

<div class="verdict"><b>Verdict: no plan meets the brief.</b>
Best case with both drinks at $3.50 online: <b>30.3% chance of profit by month 18</b> against a 70% bar, and 56.7% by month 24.
Adding coffee roughly doubles the chance only if coffee also sells on Amazon as well as the first drink (an assumption with no data); with coffee in stores only the chance is 12.7% by month 18 and 37.4% by month 24, and with half that Amazon demand 20.5% and 46.9%. Either way the gap does not close.
The earlier "close" verdict (36.6%) held only with Amazon at $5.00/can.</div>

<div class="kpis">
<div class="kpi"><div class="v">30.3%</div><div class="l">chance of profit by month 18, two drinks (bar 70%)</div></div>
<div class="kpi"><div class="v">56.7%</div><div class="l">chance of profit by month 24, two drinks</div></div>
<div class="kpi"><div class="v">−$6.3k</div><div class="l">mean profit at month 18 (P50 −&#8288;$8.4k; P10 −&#8288;$23.5k, P90 +$13.6k)</div></div>
<div class="kpi"><div class="v">98k</div><div class="l">cans by month 18: 47k first drink, 51k coffee</div></div>
<div class="kpi"><div class="v">$64k / $95k</div><div class="l">working capital, P50 / P90 (stores pay in 60 days, two months of stock)</div></div>
<div class="kpi"><div class="v">46.1%</div><div class="l">chance the first drink keeps ≥ 1.5 units/store/week after coffee launches (bar 70%: missed; 77.6% before)</div></div>
</div>

<h2>One drink vs two</h2>
<table><thead><tr><th></th><th>One drink</th><th>Two drinks</th></tr></thead><tbody>
<tr><td>Chance of profit by month 18</td><td>15.9%</td><td><b>30.3%</b></td></tr>
<tr><td>Chance of profit by month 24</td><td>33.8%</td><td><b>56.7%</b></td></tr>
<tr><td>Chance of profit by month 30</td><td>44.3%</td><td>69.4%</td></tr>
<tr><td>Chance of profit by month 36</td><td>50.9%</td>{pc(75.9)}</tr>
<tr><td>Mean profit at month 18</td><td>−$10.0k</td><td>−$6.3k (P10 −$23.5k, P50 −$8.4k, P90 +$13.6k)</td></tr>
<tr><td>Mean profit at month 24</td><td>−$5.3k</td><td>+$8.1k</td></tr>
<tr><td>Cans by month 18</td><td>62k</td><td>98k (47k first drink, 51k coffee)</td></tr>
<tr><td>Peak cash, P50 / P90</td><td>$27k / $33k</td><td>$42k / $52k</td></tr>
</tbody></table>
<p class="note">Both columns: online $3.50, overhead $1,500/month, $0 launch budget, no DTC ads.
Two drinks at month 18: contribution $42.4k against $48.6k of costs.</p>

<h2>What moves the answer</h2>
<p><b>Online price: $3.50/can for both drinks.</b> It is the lowest 10-cent price that clears the $0.25 floor on first-run cans on Amazon (floor price $3.47),
and it is 40% above the top competitor price ($2.50). Amazon contribution per can at $3.50: $0.67 at $0.90 COGS, $0.27 at $1.30.<br>
At $5.00 online instead: two drinks 51.7% (month 18) and 73.7% (month 24); one drink 36.6% and 53.9%. Demand at $5.00 is the weakest number in the model.</p>
<div class="charts">{''.join(charts)}</div>
<p class="note">Each point is a 5,000-trial run. Left (check A): one drink, month 18, overhead $1,500; mean profit runs from −$26.6k at $2.50 to −$10.0k at $3.50 and −$2.6k at $5.00.
Right: one drink at $5.00 (check B) stays under 70% through month 36 (66.6%); it first reaches 70% at month 42.</p>

<h3>Monthly overhead × break-even month (chance of profit, online $3.50)</h3>
<table><thead><tr><th>Overhead per month</th><th>Two drinks, month 18</th><th>Two drinks, month 24</th><th>One drink, month 18</th><th>One drink, month 24</th></tr></thead>
<tbody>{overhead_rows}</tbody></table>
<p class="note">Green cells are at or above the 70% bar. Overhead of $1,500 is an assumption, not an owner figure.</p>

<h2>Coffee: sensitivity, costs and cash</h2>
<p>Chance of profit with two drinks at $3.50 online. <b>Both coffee inputs are assumptions with no data behind them</b>:
coffee demand as a multiple of the first drink's (drawn from 0.5 / 1.0 / 1.5), and the share of coffee cans that replace a first-drink can (10% / 25% / 50%).</p>
<div class="cols">
<div><h3>Month 18</h3>{coffee_table(COFFEE_M18)}</div>
<div><h3>Month 24</h3>{coffee_table(COFFEE_M24)}</div>
</div>
<p class="note">Green cells are at or above the 70% bar. Reference, one drink alone: 15.9% (month 18), 33.8% (month 24).
By month 18 coffee lowers the chance whenever it sells half as well as the first drink, and at 0.75× with 50% cannibalization. By month 24 it lowers it only at 0.5× with 50%.</p>

<h3>What coffee costs</h3>
<ul>
<li><b>First drink's velocity.</b> The chance the first drink stays at ≥ 1.5 units/store/week falls from 77.6% to <b>46.1%</b> once coffee is on the shelf, below the 70% bar.
Coffee itself clears 1.5 in 72.2% of trials.</li>
<li><b>First-run floor shortfall.</b> Coffee $1,152: about 4.8k coffee cans go through the distributor at $1.30 COGS, earning $0.01/can, $0.24 short each. First drink $286.</li>
<li>The first 10k coffee cans sell out around month 10 (median).</li>
</ul>
<table><thead><tr><th>Per-can contribution</th><th>First run ($1.30)</th><th>Later runs ($0.90)</th></tr></thead><tbody>
<tr><td>Self-delivered retail at $3.49 shelf</td><td>$0.18</td><td>$0.58</td></tr>
<tr><td>Distributor retail at $3.49 shelf</td><td>$0.01</td><td>$0.41</td></tr>
<tr><td>Amazon at $3.50</td><td>$0.27</td><td>$0.67</td></tr>
</tbody></table>
<p class="note">Floor is $0.25/can. First-run fixes for self-delivered retail: route cost ≤ $0.23/can, or trade ≤ 12%, or retailer margin ≤ 32.7%.</p>

<h3>Cash needed by month 18 (peak, P50 / P90)</h3>
<table><thead><tr><th>Payment case</th><th>Two drinks, $3.50 online</th><th>One drink, $5.00 online (check C)</th></tr></thead><tbody>
<tr><td>Paid at once</td><td>$42k / $52k</td><td>$22.2k / $30.8k</td></tr>
<tr><td>Stores pay in 30 days</td><td>—</td><td>$26.8k / $37.5k</td></tr>
<tr><td>Stores pay in 60 days</td><td>$57k / $81k</td><td>$30.8k / $45.1k</td></tr>
<tr><td>60 days plus two months of stock</td><td><b>$64k / $95k</b> (chance of profit 27.9%)</td><td>$34.5k / $51.7k</td></tr>
</tbody></table>
<p class="note">Payment timing changes cash, not profit. Holding two months of stock adds storage cost, which lowers the chance of profit from 30.3% to 27.9%.</p>

<h2>Owner facts vs assumptions</h2>
<table><thead><tr><th>Input</th><th>Value used</th><th>Status</th></tr></thead><tbody>
<tr><td>Can and COGS (both drinks)</td><td>Same 12 oz can; $1.30/can for the first 10,000 cans of each drink, $0.90 after; 10k-can minimum run per drink</td><td class="fact">Owner fact</td></tr>
<tr><td>Retail shelf price</td><td>$3.49, fixed</td><td class="fact">Owner fact</td></tr>
<tr><td>Shelf life</td><td>3 years</td><td class="fact">Owner fact</td></tr>
<tr><td>DTC demand</td><td>~0 without paid marketing</td><td class="fact">Owner fact</td></tr>
<tr><td>Retail route</td><td>Months 1–6 self-delivered to ~30–60 independent stores; months 7–18 via distributor. Retailer 35%, distributor 25%, trade 15%, deductions 2%, freight $0.10</td><td class="fact">Owner fact</td></tr>
<tr><td>Coffee launch</td><td>Coffee mushroom elixir launches in month 7 alongside the first drink</td><td class="fact">Owner fact</td></tr>
<tr><td>Constraints</td><td>$0.25/can floor in every channel; ≥ 70% chance of break-even by month 18; ≥ 70% chance retail velocity ≥ 1.5 units/store/week</td><td class="fact">Owner brief</td></tr>
<tr><td>Monthly overhead</td><td>$1,500</td><td class="assume">Assumption, not confirmed</td></tr>
<tr><td>Co-packer setup</td><td>$1.30 read as all-in, including setup</td><td class="assume">Assumption, not confirmed</td></tr>
<tr><td>Amazon demand</td><td>50 / 150 / 500 12-packs/month at a $2.25 reference</td><td class="assume">Assumption, not confirmed</td></tr>
<tr><td>Coffee demand</td><td>First drink's demand × a ratio drawn from 0.5 / 1.0 / 1.5</td><td class="assume">Assumption, no data</td></tr>
<tr><td>Coffee cannibalization</td><td>10% / 25% / 50% of coffee cans replace a first-drink can</td><td class="assume">Assumption, no data</td></tr>
<tr><td>Online price</td><td>$3.50/can for both drinks (competitors $1.89–2.50)</td><td class="assume">Analysis choice, for the owner to decide</td></tr>
</tbody></table>

<h2>What gets two drinks past 70%</h2>
<ul>
<li><b>Overhead ≤ $1,000 with a 24-month window</b>: 76.6% (81.1% at $875).</li>
<li><b>Coffee selling 1.25× the first drink with 10% cannibalization</b>: 75.5% at month 24.</li>
<li><b>$5.00 online</b>: 73.7% at month 24. This price is untested.</li>
</ul>
<p>At month 18 nothing tested reaches 70%. The best case is 63.1% (coffee ratio 1.5, cannibalization 10%).</p>

<h2>Decisions for the owner</h2>
<ol>
<li>Real monthly overhead (target ≤ $1,000).</li>
<li>Accept a 24-month break-even window, or not.</li>
<li>Launch coffee in month 7, or wait for the first drink's velocity read.</li>
<li>Working capital of $64k–95k.</li>
<li>Accept the first-run floor shortfalls ($1,152 coffee, $286 first drink), or negotiate terms.</li>
<li>Online price: $3.50, or a premium.</li>
</ol>

<h2>Next 90 days</h2>
<ol>
<li>Quote real overhead and confirm $1.30 is all-in.</li>
<li>Amazon listing test at $3.50 and at a higher price, to read the price response.</li>
<li>Weekly velocity from 10–15 self-delivered stores. Below 1.5 units/store/week the model adds no stores.</li>
<li>Before month 7, test coffee in the same stores to read its demand ratio and how much it takes from the first drink.</li>
</ol>

<h2>Checks and full results</h2>
<ul>
<li>With coffee off, the coffee model reproduces the audited one-drink plan exactly.</li>
<li>An independent Python re-implementation matches all 5,000 trials (largest relative difference 9e-12).</li>
<li>Payment timing changes cash, not profit.</li>
</ul>
<details><summary>Coffee results (v2/coffee/RESULTS.md)</summary>{md(V2 / "coffee" / "RESULTS.md")}</details>
<details><summary>Checks: break-even date, payment terms, Amazon price (v2/checks/CHECKS.md)</summary>{md(V2 / "checks" / "CHECKS.md")}</details>

<h2>Earlier single-drink analysis (Amazon at $5.00)</h2>
<p class="note">Kept from v2. Every percentage in this section is for one drink with the online price at $5.00/can, not $3.50.</p>
<h3>What does not fix it</h3>
<ul>
<li><b>Launch budget</b> is pure cost: $25k → 4.2%, $50k → 0.1%. The plan affords $0; it is ~$11.2k short at $1,500 overhead and ~$38.2k short at $3,000.</li>
<li><b>Trade terms alone</b>: worst 15.0%, owner terms 36.6%, best 63.4% (retailer 30% / trade 10% / route $0.15 / distributor 20%). Distributor margin is the lever: ~9 points per 5 points of margin.</li>
<li><b>More doors</b>: 64% even at 5,000 doors.</li>
<li><b>Paid DTC</b>: LTV/CAC 0.23–0.52 across $3–$5. Ads add profit only if CAC ≤ $22.3; they meet 70% only at CAC ≤ $18.0 with $5k/month at $5.00. Research CAC is $25–80.</li>
<li><b>Distributor from day one</b> at 40/25/20 fails the floor even at $0.90 ($0.225/can) and reaches only 23% with the floor waived.</li>
</ul>
<p><b>Combinations</b> (audit spot checks on temporary copies; optimistic where a value is pinned):
overhead $1,000 alone 63.1%; overhead $1,000 + Amazon 250 packs 80.1%; overhead $1,200 + retailer 30% / trade 10% / distributor 20% 75.6%.</p>

<h3>Stress tests</h3>
<table><thead><tr><th>Case</th><th>P(break-even)</th></tr></thead><tbody>
<tr><td>Plan as is</td><td>36.6%</td></tr>
<tr><td>Velocity 1.0 all months</td><td>22.4%</td></tr>
<tr><td>Velocity 1.0 in months 1–6 only</td><td>34.5%</td></tr>
<tr><td>Elasticity −2.2</td><td>8.7%</td></tr>
<tr><td>Self-distribution cost $0.50/can</td><td>35.3%</td></tr>
<tr><td>$5k/month DTC ads at CAC $80</td><td>0.0%</td></tr>
</tbody></table>

<h3>Kill criteria</h3>
<table><thead><tr><th>Metric</th><th>Kill at month 3</th><th>Kill at month 6</th><th>Go line (P(break-even) if met)</th></tr></thead><tbody>
<tr><td>Total cans sold</td><td>&lt; 2,500 (months 1–3)</td><td>&lt; 6,000 (months 1–6)</td><td>≥ 3,400 by month 3 / ≥ 6,800 by month 6 (73%)</td></tr>
<tr><td>Amazon packs/month at $5.00</td><td>&lt; 40</td><td>&lt; 50</td><td>≥ 62 (71%)</td></tr>
<tr><td>Retail velocity (u/s/w)</td><td>&lt; 1.5</td><td>&lt; 1.5 before signing the distributor</td><td>≥ 3.0 (71%)</td></tr>
<tr><td>Overhead run-rate</td><td colspan="2">&gt; $1,500/month</td><td>≤ $875/month</td></tr>
<tr><td>Cumulative cash</td><td>—</td><td>worse than −$15.2k</td><td>—</td></tr>
</tbody></table>
<p class="note">Rule: any kill line → do not order the second 10k run or sign the distributor expansion. Go = at least one go line and no kill line.</p>

<h3>Scenario detail (audited)</h3>
<p class="note">Every row was re-run by an independent auditor (seed 1). "$4.90 (no ads)" is the DTC price the optimizer holds while spending $0 on acquisition, so DTC sells nothing.</p>
{detail}


<h2>Links</h2>
<ul>
<li>Slide deck: <a href="pricing-deck.html">pricing-deck.html</a></li>
<li>Two-drink model: <a href="v2/coffee/two-sku.8ball.yaml">v2/coffee/two-sku.8ball.yaml</a></li>
<li>One-drink plan (Amazon $5.00): <a href="v2/plan-closest.8ball.yaml">v2/plan-closest.8ball.yaml</a></li>
<li>Previous version (v2): <a href="v2/snapshot/review.html">v2/snapshot/review.html</a></li>
<li>First version: <a href="v1/review.html">v1/review.html</a></li>
</ul>
<p class="note">Rebuild this page: <code>python3 build_review.py</code></p>
</main></body></html>"""

(HERE / "review.html").write_text(page)
print("wrote", HERE / "review.html")
