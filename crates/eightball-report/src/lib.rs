//! # eightball-report
//!
//! Renders a simulation result as one self-contained HTML file (inline CSS and SVG, no
//! scripts, no external requests; safe to email or archive alongside the model and receipt),
//! as a PDF ([`render_pdf`]) with the same content and vector charts, or as an Excel workbook
//! ([`render_xlsx`]) of the inputs, assumptions, statistics, percentiles, sensitivity and charts.
//! Scenario comparisons render as a PDF ([`render_scenarios_pdf`]) or workbook
//! ([`render_scenarios_xlsx`]) from the same parts.

use std::fmt::Write as _;

mod font;
mod pdf;
mod xlsx;
pub use pdf::{render_pdf, render_scenarios_pdf};
pub use xlsx::{render_scenarios_xlsx, render_xlsx};

use eightball_model::{Model, OutputFormat, Tail};
use eightball_sim::{OutputResult, SimResult, histogram};

/// Display name of a compared statistic (`eightball_store::compare`).
pub fn stat_label(stat: &str) -> &str {
    match stat {
        "mean" => "Mean",
        "median" => "Median",
        "std" => "Std. deviation",
        "p5" => "P5",
        "p95" => "P95",
        "certainty" => "Certainty",
        other => other,
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Format a number for display, honoring the output's format.
pub fn num(v: f64, format: Option<OutputFormat>) -> String {
    if !v.is_finite() {
        return if v.is_nan() {
            "—".into()
        } else if v > 0.0 {
            "∞".into()
        } else {
            "−∞".into()
        };
    }
    if format == Some(OutputFormat::Percent) {
        return format!("{:.1}%", v * 100.0);
    }
    let a = v.abs();
    let body = if a != 0.0 && !(1e-3..1e9).contains(&a) {
        format!("{a:.3e}")
    } else {
        let digits = if a >= 1000.0 {
            0
        } else if a >= 100.0 {
            1
        } else if a >= 1.0 {
            2
        } else {
            4
        };
        let s = format!("{a:.digits$}");
        let (int, frac) = s
            .split_once('.')
            .map_or((s.as_str(), None), |(i, f)| (i, Some(f)));
        let mut g = String::new();
        for (i, ch) in int.chars().enumerate() {
            if i > 0 && (int.len() - i) % 3 == 0 {
                g.push(',');
            }
            g.push(ch);
        }
        frac.map_or(g.clone(), |f| format!("{g}.{f}"))
    };
    let sign = if v < 0.0 { "−" } else { "" };
    if format == Some(OutputFormat::Currency) {
        format!("{sign}${body}")
    } else {
        format!("{sign}{body}")
    }
}

fn histogram_svg(
    o: &OutputResult,
    lo: Option<f64>,
    hi: Option<f64>,
    format: Option<OutputFormat>,
) -> String {
    let h = histogram(&o.values, 50, None);
    if h.counts.is_empty() {
        return String::new();
    }
    let (w, ht, pad) = (640.0, 200.0, 24.0);
    let max = *h.counts.iter().max().unwrap_or(&1) as f64;
    let (x0, x1) = (h.edges[0], h.edges[h.edges.len() - 1]);
    let sx = |x: f64| pad + (x - x0) / (x1 - x0) * (w - 2.0 * pad);
    let mut s = format!(
        r#"<svg viewBox="0 0 {w} {}" role="img" aria-label="Forecast distribution of {}">"#,
        ht + 24.0,
        esc(&o.name)
    );
    for (i, &c) in h.counts.iter().enumerate() {
        let (a, b) = (h.edges[i], h.edges[i + 1]);
        let mid = (a + b) / 2.0;
        let inside = lo.is_none_or(|l| mid >= l) && hi.is_none_or(|u| mid <= u);
        let bh = c as f64 / max * (ht - 10.0);
        let _ = write!(
            s,
            r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" class="{}"/>"#,
            sx(a) + 0.5,
            ht - bh,
            (sx(b) - sx(a) - 1.0).max(0.5),
            bh,
            if inside { "in" } else { "out" }
        );
    }
    let _ = write!(
        s,
        r#"<line x1="{pad}" x2="{}" y1="{ht}" y2="{ht}" class="axis"/>"#,
        w - pad
    );
    for k in 0..=4 {
        let x = x0 + (x1 - x0) * f64::from(k) / 4.0;
        let anchor = match k {
            0 => "start",
            4 => "end",
            _ => "middle",
        };
        let _ = write!(
            s,
            r#"<text x="{:.1}" y="{}" text-anchor="{anchor}">{}</text>"#,
            sx(x),
            ht + 16.0,
            esc(&num(x, format))
        );
    }
    s.push_str("</svg>");
    s
}

fn certainty_sentence(
    o: &OutputResult,
    label: &str,
    format: Option<OutputFormat>,
) -> Option<String> {
    let c = o.certainty.as_ref()?;
    let range = match (c.min, c.max) {
        (Some(a), Some(b)) => format!("between {} and {}", num(a, format), num(b, format)),
        (Some(a), None) => format!("at least {}", num(a, format)),
        (None, Some(b)) => format!("at most {}", num(b, format)),
        (None, None) => return None,
    };
    Some(format!(
        "There is a <strong>{:.1}%</strong> chance that {} is {}.",
        c.certainty * 100.0,
        esc(label),
        range
    ))
}

/// 0.95 → "95", 0.975 → "97.5".
fn pct_label(p: f64) -> String {
    format!("{}", (p * 1e4).round() / 100.0)
}

fn risk_sentence(o: &OutputResult, label: &str, format: Option<OutputFormat>) -> Option<String> {
    let r = o.risk.as_ref()?;
    let bound = match r.tail {
        Tail::Lower => "at least",
        Tail::Upper => "at most",
    };
    Some(format!(
        "In {}% of cases {} is {bound} <strong>{}</strong>. In the worst {}% of cases it averages <strong>{}</strong>.",
        pct_label(r.confidence),
        esc(label),
        num(r.var, format),
        pct_label(1.0 - r.confidence),
        num(r.cvar, format)
    ))
}

fn drawdown_sentence(o: &OutputResult, format: Option<OutputFormat>) -> Option<String> {
    let d = o.risk.as_ref()?.max_drawdown.as_ref()?;
    Some(format!(
        "Its largest fall from a peak averages <strong>{}</strong>; 1 trial in 20 falls by <strong>{}</strong> or more.",
        num(d.mean, format),
        num(d.p95, format)
    ))
}

/// An output's percentile at `p` (NaN when not computed).
fn percentile_of(o: &OutputResult, p: f64) -> f64 {
    o.percentiles
        .iter()
        .find(|(q, _)| (q - p).abs() < 1e-9)
        .map_or(f64::NAN, |x| x.1)
}

/// The report's statistics table of an output, formatted: `(label, value)`.
fn statistic_rows(o: &OutputResult, format: Option<OutputFormat>) -> Vec<(String, String)> {
    let Some(s) = &o.summary else {
        return Vec::new();
    };
    let mut rows: Vec<(String, String)> = [
        ("Mean", s.mean),
        ("Median", s.median),
        ("Standard deviation", s.std),
        ("5th percentile", percentile_of(o, 0.05)),
        ("95th percentile", percentile_of(o, 0.95)),
        ("Minimum", s.min),
        ("Maximum", s.max),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), num(v, format)))
    .collect();
    rows.push(("Skewness".into(), format!("{:.3}", s.skewness)));
    if let Some(c) = &o.certainty {
        rows.push(("Certainty".into(), format!("{:.1}%", c.certainty * 100.0)));
    }
    if let Some(r) = &o.risk {
        let c = pct_label(r.confidence);
        rows.push((format!("Value at Risk ({c}%)"), num(r.var, format)));
        rows.push((format!("Conditional VaR ({c}%)"), num(r.cvar, format)));
        if let Some(d) = &r.max_drawdown {
            for (k, v) in [
                ("mean", d.mean),
                ("P50", d.p50),
                ("P95", d.p95),
                ("P99", d.p99),
            ] {
                rows.push((format!("Max drawdown ({k})"), num(v, format)));
            }
        }
    }
    rows
}

/// A text output's category frequencies, most frequent first: `(value, "count (share%)")`,
/// unescaped. Empty for a numeric output.
fn category_rows(o: &OutputResult) -> Vec<(String, String)> {
    o.text.as_ref().map_or_else(Vec::new, |t| {
        t.categories
            .iter()
            .map(|c| {
                (
                    c.value.clone(),
                    format!("{} ({:.1}%)", c.count, c.share * 100.0),
                )
            })
            .collect()
    })
}

/// Assumption rows: name, description, distribution.
fn assumption_rows(model: &Model) -> Vec<[String; 3]> {
    model
        .assumptions
        .iter()
        .map(|(name, a)| {
            let dist = match (&a.dist, &a.process, &a.from_estimate) {
                (Some(d), _, _) => d.describe(),
                (None, Some(p), _) => p.describe(),
                (None, None, Some(fe)) => {
                    format!("from estimate {} ({})", fe.estimate, fe.parameter)
                }
                _ => "from forecast".into(),
            };
            let trunc = a.truncate.as_ref().map(|t| {
                format!(
                    ", truncated to [{}, {}]",
                    t.min.map_or("−∞".into(), |v| num(v, None)),
                    t.max.map_or("∞".into(), |v| num(v, None))
                )
            });
            [
                name.clone(),
                a.label.clone().unwrap_or_default(),
                format!(
                    "{dist}{}{}",
                    trunc.unwrap_or_default(),
                    if a.per_period { " (each period)" } else { "" }
                ),
            ]
        })
        .collect()
}

/// One line on how to reproduce the run (plain text).
fn reproducibility_text(result: &SimResult) -> String {
    let rc = &result.receipt;
    format!(
        "Run {} · model {} · seed {} · {} trials · {} sampling · 8ball {} on {} · {} ms.",
        rc.run_id,
        &rc.model_sha256[..12.min(rc.model_sha256.len())],
        rc.seed,
        rc.trials_run,
        sampling_label(rc.sampling),
        rc.engine_version,
        rc.platform,
        rc.duration_ms
    )
}

/// HTML fragment as plain text: tags dropped, entities decoded.
fn plain(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

const CSS: &str = r#"
:root { --text:#1b2130; --muted:#667085; --line:#e2e5ea; --forecast:#2f6fe4; --assumption:#12a86b; --bad:#d92d50; }
body { font: 14px/1.5 Inter, system-ui, -apple-system, "Segoe UI", sans-serif; color: var(--text); max-width: 860px; margin: 40px auto; padding: 0 24px; font-feature-settings: "tnum" 1; }
h1 { font-size: 26px; margin: 0 0 4px; letter-spacing: -0.02em; }
h2 { font-size: 18px; margin: 36px 0 8px; border-top: 1px solid var(--line); padding-top: 20px; }
h3 { font-size: 13px; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); margin: 18px 0 6px; }
.muted { color: var(--muted); }
.lead { font-size: 16px; }
table { border-collapse: collapse; width: 100%; margin: 6px 0; }
th, td { text-align: left; padding: 5px 8px; border-bottom: 1px solid var(--line); }
td.n, th.n { text-align: right; font-variant-numeric: tabular-nums; }
code { font: 12px ui-monospace, Menlo, monospace; }
svg { width: 100%; height: auto; }
svg rect.in { fill: var(--forecast); } svg rect.out { fill: #d5d9e0; }
svg .axis { stroke: #c8cdd5; } svg text { font: 11px system-ui, sans-serif; fill: var(--muted); }
.bar { display: inline-block; height: 8px; border-radius: 4px; vertical-align: middle; }
.pos { background: var(--assumption); } .neg { background: var(--bad); }
.receipt { font-size: 12px; color: var(--muted); }
.warn { color: #a15c00; }
/* Print / "Save as PDF": A4 or Letter, keep charts and tables whole, show link targets. */
@page { margin: 16mm 14mm; }
@media print {
  body { max-width: none; margin: 0; padding: 0; font-size: 11pt; }
  h2 { break-after: avoid; page-break-after: avoid; }
  h2:not(:first-of-type) { break-before: auto; }
  table, svg, figure, .receipt { break-inside: avoid; page-break-inside: avoid; }
  tr { break-inside: avoid; }
  thead { display: table-header-group; }
  * { -webkit-print-color-adjust: exact; print-color-adjust: exact; }
}
"#;

fn sampling_label(s: eightball_model::Sampling) -> &'static str {
    match s {
        eightball_model::Sampling::MonteCarlo => "Monte Carlo",
        eightball_model::Sampling::LatinHypercube => "Latin hypercube",
        eightball_model::Sampling::Sobol => "Sobol",
    }
}

/// Render a full report.
pub fn render(model: &Model, result: &SimResult, generated_at: &str) -> String {
    let mut h = String::new();
    let _ = write!(
        h,
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{} — 8ball report</title><style>{CSS}</style></head><body>"#,
        esc(&model.name)
    );
    let _ = write!(h, "<h1>{}</h1>", esc(&model.name));
    if let Some(d) = &model.description {
        let _ = write!(h, r#"<p class="lead">{}</p>"#, esc(d));
    }
    let rc = &result.receipt;
    let _ = write!(
        h,
        r#"<p class="muted">{} trials · {} sampling · generated {}</p>"#,
        rc.trials_run,
        sampling_label(rc.sampling),
        esc(generated_at)
    );

    for o in &result.outputs {
        let spec = model.outputs.get(&o.name);
        let format = spec.and_then(|s| s.format);
        let label = o.label.clone().unwrap_or_else(|| o.name.clone());
        let _ = write!(h, "<h2>{}</h2>", esc(&label));
        if let Some(p) = &o.periods {
            let _ = write!(
                h,
                r#"<p class="muted">Statistics describe the final period ({}).</p>"#,
                esc(&p.last().map(|x| x.label.clone()).unwrap_or_default())
            );
        }
        if let Some(sent) = certainty_sentence(o, &label, format) {
            let _ = write!(h, r#"<p class="lead">{sent}</p>"#);
        }
        if let Some(sent) = risk_sentence(o, &label, format) {
            let _ = write!(h, r#"<p class="lead">{sent}</p>"#);
        }
        if let Some(sent) = drawdown_sentence(o, format) {
            let _ = write!(h, r#"<p class="lead">{sent}</p>"#);
        }
        let (lo, hi) = o
            .certainty
            .as_ref()
            .map_or((None, None), |c| (c.min, c.max));
        h.push_str(&histogram_svg(o, lo, hi, format));
        let rows = statistic_rows(o, format);
        if !rows.is_empty() {
            h.push_str("<h3>Statistics</h3><table><tbody>");
            for (k, v) in rows {
                let _ = write!(h, r#"<tr><td>{k}</td><td class="n">{v}</td></tr>"#);
            }
            h.push_str("</tbody></table>");
        }
        let categories = category_rows(o);
        if !categories.is_empty() {
            h.push_str(r#"<h3>Categories</h3><table><thead><tr><th>Value</th><th class="n">Trials (share)</th></tr></thead><tbody>"#);
            for (k, v) in categories {
                let _ = write!(h, r#"<tr><td>{}</td><td class="n">{v}</td></tr>"#, esc(&k));
            }
            h.push_str("</tbody></table>");
        }
        if let Some(c) = &o.capability {
            let f = |v: Option<f64>| v.map_or("—".into(), |x| format!("{x:.3}"));
            let _ = write!(
                h,
                r#"<h3>Process capability</h3><table><tbody><tr><td>Cp</td><td class="n">{}</td></tr><tr><td>Cpk</td><td class="n">{}</td></tr><tr><td>Defects per million</td><td class="n">{:.0}</td></tr></tbody></table>"#,
                f(c.cp),
                f(c.cpk),
                c.ppm_total
            );
        }
        if let Some(periods) = &o.periods {
            h.push_str(r#"<h3>By period</h3><table><thead><tr><th>Period</th><th class="n">P5</th><th class="n">Mean</th><th class="n">P95</th></tr></thead><tbody>"#);
            for p in periods {
                let _ = write!(
                    h,
                    r#"<tr><td>{}</td><td class="n">{}</td><td class="n">{}</td><td class="n">{}</td></tr>"#,
                    esc(&p.label),
                    num(p.p5, format),
                    num(p.mean, format),
                    num(p.p95, format)
                );
            }
            h.push_str("</tbody></table>");
        }
        if !o.sensitivity.is_empty() {
            h.push_str(r#"<h3>What drives it</h3><table><thead><tr><th>Assumption</th><th class="n">Contribution to variance</th><th></th></tr></thead><tbody>"#);
            for s in o.sensitivity.iter().take(8) {
                let w = (s.contribution_to_variance.abs() * 200.0).round();
                let cls = if s.contribution_to_variance >= 0.0 {
                    "pos"
                } else {
                    "neg"
                };
                let _ = write!(
                    h,
                    r#"<tr><td><code>{}</code></td><td class="n">{:.1}%</td><td><span class="bar {cls}" style="width:{w}px"></span></td></tr>"#,
                    esc(&s.assumption),
                    s.contribution_to_variance * 100.0
                );
            }
            h.push_str("</tbody></table>");
        }
    }

    h.push_str(r#"<h2>Assumptions</h2><table><thead><tr><th>Name</th><th>Description</th><th>Distribution</th></tr></thead><tbody>"#);
    for [name, label, dist] in assumption_rows(model) {
        let _ = write!(
            h,
            "<tr><td><code>{}</code></td><td>{}</td><td>{}</td></tr>",
            esc(&name),
            esc(&label),
            esc(&dist)
        );
    }
    h.push_str("</tbody></table>");
    forecasts_section(&mut h, result);

    if !result.warnings.is_empty() {
        h.push_str("<h2>Warnings</h2><ul>");
        for w in &result.warnings {
            let _ = write!(h, r#"<li class="warn">{}</li>"#, esc(w));
        }
        h.push_str("</ul>");
    }
    if !result.attribution.is_empty() {
        h.push_str("<h2>Data sources</h2><ul>");
        for a in &result.attribution {
            let _ = write!(h, "<li>{}</li>", esc(a));
        }
        h.push_str("</ul>");
    }
    let _ = write!(
        h,
        r#"<h2>Reproducibility</h2><p class="receipt">{}<br>Replay with <code>8ball replay receipt.json --model &lt;model file&gt;</code>.</p></body></html>"#,
        esc(&reproducibility_text(result))
    );
    h
}

/// Columns of the forecasts table.
const FORECAST_COLUMNS: [&str; 9] = [
    "Forecast",
    "Method",
    "History",
    "Interval",
    "80% coverage",
    "95% coverage",
    "Sum coverage",
    "Mean coverage",
    "Backtest data",
];

/// Time-series forecasts behind `from_forecast` assumptions, with backtest interval coverage
/// when the forecast was validated on rolling windows: rows (plain text), per-forecast notes and
/// an explanatory footnote (HTML).
struct ForecastTable {
    rows: Vec<[String; 9]>,
    notes: Vec<(String, String)>,
    footnote: String,
}

fn forecast_table(result: &SimResult) -> Option<ForecastTable> {
    if result.forecasts.is_empty() {
        return None;
    }
    let pct = |v: Option<f64>| v.map_or("—".to_string(), |v| format!("{:.1}%", 100.0 * v));
    let mut unmeasured = false;
    let mut revised = false;
    let mut rows = Vec::new();
    for f in &result.forecasts {
        let history = f.observations.map_or("—".into(), |n| n.to_string());
        let (source, c80, c95) = match &f.calibration {
            Some(c) => {
                // The reported coverage is that of the interval actually used.
                let conformal = c.interval_method == "conformal";
                let at = |level: f64| {
                    c.coverage
                        .iter()
                        .find(|v| (v.level - level).abs() < 1e-9)
                        .map_or("—".to_string(), |v| {
                            pct(if conformal { v.conformal } else { v.model })
                        })
                };
                (
                    if conformal { "conformal" } else { "model" },
                    at(0.8),
                    at(0.95),
                )
            }
            // Hierarchy nodes: intervals come from reconciled joint paths, not a backtest.
            None if f.observations.is_none() => ("reconciled", "—".into(), "—".into()),
            None => {
                unmeasured = true;
                ("model", "not measured".into(), "not measured".into())
            }
        };
        let data = match f.backtest_vintages {
            Some(true) => "as published (vintages)",
            Some(false) => {
                revised = true;
                "revised"
            }
            None => "—",
        };
        let (sum, mean) = match &f.aggregate_coverage {
            Some(a) => (pct(a.sum), pct(a.mean)),
            None => ("—".into(), "—".into()),
        };
        rows.push([
            f.name.clone(),
            f.method.clone(),
            history,
            format!("{:.0}% {source}", 100.0 * f.interval),
            c80,
            c95,
            sum,
            mean,
            data.to_string(),
        ]);
    }
    let notes = result
        .forecasts
        .iter()
        .filter_map(|f| Some((f.name.clone(), f.calibration.as_ref()?.note.clone()?)))
        .collect();
    let mut footnote = String::from(
        "Coverage is the share of backtest values, period by period, that fell inside the interval; a calibrated 80% interval covers about 80%. Sum and mean coverage check the forecast's interval for the total and the average over each backtest window (what <code>aggregate: sum</code> and <code>mean</code> assumptions sample); holdout validation measures only these.",
    );
    if unmeasured {
        footnote.push_str(" To measure it, validate the forecast with <code>validation: { kind: rolling_windows, size: N }</code>.");
    }
    if revised {
        footnote.push_str(" Backtests on <em>revised</em> data were fitted on today's values, which later revisions may have improved; for FRED series, <code>vintages: true</code> fits each window on the values published at the time.");
    }
    Some(ForecastTable {
        rows,
        notes,
        footnote,
    })
}

fn forecasts_section(h: &mut String, result: &SimResult) {
    let Some(t) = forecast_table(result) else {
        return;
    };
    h.push_str("<h2>Forecasts</h2><table><thead><tr>");
    for (i, c) in FORECAST_COLUMNS.iter().enumerate() {
        let class = if matches!(i, 2 | 4..=7) {
            r#" class="n""#
        } else {
            ""
        };
        let _ = write!(h, "<th{class}>{c}</th>");
    }
    h.push_str("</tr></thead><tbody>");
    for row in &t.rows {
        h.push_str("<tr>");
        for (i, cell) in row.iter().enumerate() {
            let _ = match i {
                0 => write!(h, "<td><code>{}</code></td>", esc(cell)),
                2 | 4..=7 => write!(h, r#"<td class="n">{}</td>"#, esc(cell)),
                _ => write!(h, "<td>{}</td>", esc(cell)),
            };
        }
        h.push_str("</tr>");
    }
    h.push_str("</tbody></table>");
    if !t.notes.is_empty() {
        let notes: Vec<String> = t
            .notes
            .iter()
            .map(|(n, note)| format!("<code>{}</code>: {}", esc(n), esc(note)))
            .collect();
        let _ = write!(h, r#"<p class="muted">{}</p>"#, notes.join("<br>"));
    }
    let _ = write!(h, r#"<p class="muted">{}</p>"#, t.footnote);
}

/// An efficient frontier as one self-contained HTML page: an inline-SVG chart (second statistic
/// across, first up) and a table. `points` are `(decisions, [first, second])`, in sweep order.
pub fn frontier_html(title: &str, axes: [&str; 2], points: &[(String, [f64; 2])]) -> String {
    let (w, ht, pad) = (640.0, 320.0, 48.0);
    let range = |k: usize| {
        let (lo, hi) = points
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
                (a.min(p.1[k]), b.max(p.1[k]))
            });
        let span = if hi > lo { hi - lo } else { 1.0 };
        (lo - span * 0.05, hi + span * 0.05)
    };
    let ((x0, x1), (y0, y1)) = (range(1), range(0));
    let sx = |x: f64| pad + (x - x0) / (x1 - x0) * (w - 2.0 * pad);
    let sy = |y: f64| ht - pad - (y - y0) / (y1 - y0) * (ht - 2.0 * pad);
    let mut h = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{t} — 8ball frontier</title><style>{CSS} svg .frontier {{ fill: none; stroke: var(--forecast); stroke-width: 2; }} svg circle {{ fill: var(--forecast); }}</style></head><body><h1>{t}</h1><p class="muted">Efficient frontier: {n} feasible, non-dominated points.</p>"#,
        t = esc(title),
        n = points.len()
    );
    let _ = write!(
        h,
        r#"<svg viewBox="0 0 {w} {ht}" role="img" aria-label="Efficient frontier: {} against {}"><line x1="{pad}" x2="{}" y1="{}" y2="{}" class="axis"/><line x1="{pad}" x2="{pad}" y1="{pad}" y2="{}" class="axis"/>"#,
        esc(axes[0]),
        esc(axes[1]),
        w - pad,
        ht - pad,
        ht - pad,
        ht - pad
    );
    let path: Vec<String> = points
        .iter()
        .map(|p| format!("{:.1},{:.1}", sx(p.1[1]), sy(p.1[0])))
        .collect();
    let _ = write!(
        h,
        r#"<polyline points="{}" class="frontier"/>"#,
        path.join(" ")
    );
    for p in points {
        let _ = write!(
            h,
            r#"<circle cx="{:.1}" cy="{:.1}" r="4"><title>{}</title></circle>"#,
            sx(p.1[1]),
            sy(p.1[0]),
            esc(&p.0)
        );
    }
    for (k, anchor) in [(0, "start"), (2, "middle"), (4, "end")] {
        let x = x0 + (x1 - x0) * f64::from(k) / 4.0;
        let y = y0 + (y1 - y0) * f64::from(k) / 4.0;
        let _ = write!(
            h,
            r#"<text x="{:.1}" y="{}" text-anchor="{anchor}">{}</text><text x="{}" y="{:.1}" text-anchor="end">{}</text>"#,
            sx(x),
            ht - pad + 16.0,
            esc(&num(x, None)),
            pad - 4.0,
            sy(y) + 4.0,
            esc(&num(y, None))
        );
    }
    let _ = write!(
        h,
        r#"<text x="{}" y="{}" text-anchor="middle">{}</text><text x="{pad}" y="{}" text-anchor="start">{}</text></svg>"#,
        w / 2.0,
        ht - 8.0,
        esc(axes[1]),
        pad - 16.0,
        esc(axes[0])
    );
    let _ = write!(
        h,
        r#"<table><thead><tr><th class="n">{}</th><th class="n">{}</th><th>Decisions</th></tr></thead><tbody>"#,
        esc(axes[0]),
        esc(axes[1])
    );
    for p in points {
        let _ = write!(
            h,
            r#"<tr><td class="n">{}</td><td class="n">{}</td><td><code>{}</code></td></tr>"#,
            esc(&num(p.1[0], None)),
            esc(&num(p.1[1], None)),
            esc(&p.0)
        );
    }
    h.push_str("</tbody></table></body></html>");
    h
}

/// Today's UTC date as YYYY-MM-DD (civil-from-days; no time-zone database needed).
pub fn today_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_escaping() {
        assert_eq!(num(1234567.0, Some(OutputFormat::Currency)), "$1,234,567");
        assert_eq!(num(-2.5, None), "−2.50");
        assert_eq!(num(0.123, Some(OutputFormat::Percent)), "12.3%");
        assert_eq!(esc("<a & \"b\">"), "&lt;a &amp; &quot;b&quot;&gt;");
    }

    #[test]
    fn frontier_html_is_self_contained() {
        let h = frontier_html(
            "Mix <1>",
            ["max mean(ret)", "max cvar(ret)"],
            &[("w=1".into(), [10.0, -10.6]), ("w=0.5".into(), [7.5, -2.0])],
        );
        assert!(h.contains("<svg") && h.contains("<polyline") && h.contains("Mix &lt;1&gt;"));
        assert_eq!(h.matches("<circle").count(), 2);
        assert!(!h.contains("<script") && !h.contains("http"));
    }
}
