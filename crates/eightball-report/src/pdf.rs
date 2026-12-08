//! The report as a PDF: A4 pages laid out top to bottom, text in an embedded, subset Liberation
//! Sans with a ToUnicode map so the text can be searched and extracted, and charts drawn as
//! vector paths.

use std::collections::BTreeMap;

use eightball_model::{Model, OutputFormat};
use eightball_sim::{OutputResult, SimResult, histogram};
use pdf_writer::types::{CidFontType, FontFlags, SystemInfo, UnicodeCmap};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str, TextStr};

use crate::font::{Font, LIBERATION_SANS};
use eightball_store::ScenarioComparison;

use crate::{
    FORECAST_COLUMNS, assumption_rows, category_rows, certainty_sentence, drawdown_sentence,
    forecast_table, num, plain, reproducibility_text, risk_sentence, sampling_label, stat_label,
    statistic_rows,
};

/// Subset tag + PostScript name (the tag marks the embedded font as a subset).
const FONT_NAME: &[u8] = b"EIGHTB+LiberationSans";
const PAGE_W: f32 = 595.0;
const PAGE_H: f32 = 842.0;
const MARGIN: f32 = 50.0;
const WIDTH: f32 = PAGE_W - 2.0 * MARGIN;
/// Lowest baseline for body content; the footer sits below it.
const BOTTOM: f32 = MARGIN + 10.0;
const BODY: f32 = 10.0;

type Rgb = [f32; 3];

const fn rgb(hex: u32) -> Rgb {
    [
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
    ]
}

const TEXT: Rgb = rgb(0x1b2130);
const MUTED: Rgb = rgb(0x667085);
const LINE: Rgb = rgb(0xe2e5ea);
const AXIS: Rgb = rgb(0xc8cdd5);
const FORECAST: Rgb = rgb(0x2f6fe4);
const OUTSIDE: Rgb = rgb(0xd5d9e0);
const POSITIVE: Rgb = rgb(0x12a86b);
const NEGATIVE: Rgb = rgb(0xd92d50);
const WARN: Rgb = rgb(0xa15c00);

enum Op {
    Text {
        x: f32,
        y: f32,
        size: f32,
        color: Rgb,
        text: String,
    },
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Rgb,
    },
    Line {
        from: (f32, f32),
        to: (f32, f32),
        color: Rgb,
    },
}

/// Pages of drawing operations; `y` is the top of the free space on the last page.
struct Layout {
    font: Font,
    pages: Vec<Vec<Op>>,
    y: f32,
}

impl Layout {
    fn new() -> Self {
        Layout {
            font: Font::liberation_sans(),
            pages: vec![Vec::new()],
            y: PAGE_H - MARGIN,
        }
    }

    /// Glyph of a character; characters the font lacks show as `?`.
    fn glyph(&self, c: char) -> u16 {
        self.font
            .glyph(c)
            .or_else(|| self.font.glyph('?'))
            .unwrap_or(0)
    }

    /// Advance of a glyph per point of font size.
    fn advance(&self, g: u16) -> f32 {
        f32::from(self.font.advance(g)) / f32::from(self.font.units_per_em)
    }

    fn width(&self, s: &str, size: f32) -> f32 {
        s.chars().map(|c| self.advance(self.glyph(c))).sum::<f32>() * size
    }

    /// Greedy word wrap to `width` points (a word longer than a line gets a line of its own).
    fn wrap(&self, s: &str, size: f32, width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        for word in s.split(' ') {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && self.width(&candidate, size) > width {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = candidate;
            }
        }
        lines.push(line);
        lines
    }

    fn push(&mut self, op: Op) {
        self.pages.last_mut().expect("a page").push(op);
    }

    /// Start a new page unless `h` points still fit on this one.
    fn need(&mut self, h: f32) {
        if self.y - h < BOTTOM {
            self.pages.push(Vec::new());
            self.y = PAGE_H - MARGIN;
        }
    }

    fn text(&mut self, x: f32, y: f32, size: f32, color: Rgb, text: impl Into<String>) {
        self.push(Op::Text {
            x,
            y,
            size,
            color,
            text: text.into(),
        });
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgb) {
        self.push(Op::Rect { x, y, w, h, color });
    }

    fn line(&mut self, from: (f32, f32), to: (f32, f32), color: Rgb) {
        self.push(Op::Line { from, to, color });
    }

    fn paragraph(&mut self, s: &str, size: f32, color: Rgb) {
        let lh = size * 1.4;
        for line in self.wrap(s, size, WIDTH) {
            self.need(lh);
            let y = self.y - size;
            self.text(MARGIN, y, size, color, line);
            self.y -= lh;
        }
        self.y -= size * 0.5;
    }

    fn title(&mut self, s: &str) {
        for line in self.wrap(s, 20.0, WIDTH) {
            self.need(26.0);
            let y = self.y - 20.0;
            self.text(MARGIN, y, 20.0, TEXT, line);
            self.y -= 26.0;
        }
        self.y -= 4.0;
    }

    /// Section heading with a rule above it, kept with the start of its content.
    fn heading(&mut self, s: &str) {
        self.need(90.0);
        self.y -= 14.0;
        self.line((MARGIN, self.y), (MARGIN + WIDTH, self.y), LINE);
        self.y -= 8.0;
        for line in self.wrap(s, 14.0, WIDTH) {
            let y = self.y - 14.0;
            self.text(MARGIN, y, 14.0, TEXT, line);
            self.y -= 19.0;
        }
        self.y -= 3.0;
    }

    fn subheading(&mut self, s: &str) {
        self.need(50.0);
        self.y -= 6.0;
        let y = self.y - 8.0;
        self.text(MARGIN, y, 8.0, MUTED, s.to_uppercase());
        self.y -= 14.0;
    }

    /// A table: column widths in points, numeric columns right-aligned; cells wrap and the
    /// header repeats on every page the table spans.
    fn table(
        &mut self,
        header: Option<&[&str]>,
        rows: &[Vec<String>],
        widths: &[f32],
        numeric: &[bool],
        size: f32,
    ) {
        let lh = size * 1.3;
        let pad = 3.0;
        let draw_row = |l: &mut Self, cells: &[String], color: Rgb| {
            let wrapped: Vec<Vec<String>> = cells
                .iter()
                .zip(widths)
                .map(|(c, w)| l.wrap(c, size, w - 2.0 * pad))
                .collect();
            let n = wrapped.iter().map(Vec::len).max().unwrap_or(1) as f32;
            let h = n * lh + 2.0 * pad;
            let new_page = l.y - h < BOTTOM;
            l.need(h);
            let mut x = MARGIN;
            for (i, lines) in wrapped.iter().enumerate() {
                for (k, line) in lines.iter().enumerate() {
                    let tx = if numeric[i] {
                        x + widths[i] - pad - l.width(line, size)
                    } else {
                        x + pad
                    };
                    let ty = l.y - pad - size - k as f32 * lh;
                    l.text(tx, ty, size, color, line.clone());
                }
                x += widths[i];
            }
            l.y -= h;
            let total: f32 = widths.iter().sum();
            l.line((MARGIN, l.y), (MARGIN + total, l.y), LINE);
            new_page
        };
        let header: Option<Vec<String>> = header.map(|h| h.iter().map(|s| s.to_string()).collect());
        if let Some(h) = &header {
            draw_row(self, h, MUTED);
        }
        for r in rows {
            if draw_row(self, r, TEXT)
                && let Some(h) = &header
            {
                // The row went to a new page: repeat the header above it.
                self.pages.last_mut().expect("a page").clear();
                self.y = PAGE_H - MARGIN;
                draw_row(self, h, MUTED);
                draw_row(self, r, TEXT);
            }
        }
        self.y -= 6.0;
    }

    fn histogram(&mut self, o: &OutputResult, format: Option<OutputFormat>) {
        let h = histogram(&o.values, 50, None);
        if h.counts.is_empty() {
            return;
        }
        let (lo, hi) = o
            .certainty
            .as_ref()
            .map_or((None, None), |c| (c.min, c.max));
        let height = 120.0;
        self.need(height + 24.0);
        let base = self.y - height;
        let max = *h.counts.iter().max().unwrap_or(&1) as f32;
        let (x0, x1) = (h.edges[0], h.edges[h.edges.len() - 1]);
        let sx = |x: f64| MARGIN + ((x - x0) / (x1 - x0)) as f32 * WIDTH;
        for (i, &c) in h.counts.iter().enumerate() {
            let (a, b) = (h.edges[i], h.edges[i + 1]);
            let mid = (a + b) / 2.0;
            let inside = lo.is_none_or(|l| mid >= l) && hi.is_none_or(|u| mid <= u);
            let bh = c as f32 / max * (height - 6.0);
            if bh > 0.0 {
                let w = (sx(b) - sx(a) - 1.0).max(0.5);
                self.rect(
                    sx(a) + 0.5,
                    base,
                    w,
                    bh,
                    if inside { FORECAST } else { OUTSIDE },
                );
            }
        }
        self.line((MARGIN, base), (MARGIN + WIDTH, base), AXIS);
        for k in 0..=4 {
            let x = x0 + (x1 - x0) * f64::from(k) / 4.0;
            let label = num(x, format);
            let w = self.width(&label, 8.0);
            let tx = match k {
                0 => sx(x),
                4 => sx(x) - w,
                _ => sx(x) - w / 2.0,
            };
            self.text(tx, base - 11.0, 8.0, MUTED, label);
        }
        self.y = base - 22.0;
    }

    /// Tornado of contribution to variance: bars left (negative) or right (positive) of zero.
    fn tornado(&mut self, o: &OutputResult) {
        let rows: Vec<_> = o.sensitivity.iter().take(8).collect();
        if rows.is_empty() {
            return;
        }
        self.subheading("What drives it (contribution to variance)");
        let (label_w, value_w) = (170.0, 50.0);
        let half = (WIDTH - label_w - value_w) / 2.0;
        let zero = MARGIN + label_w + half;
        let row_h = 15.0;
        self.need(row_h * rows.len() as f32 + 6.0);
        let top = self.y;
        for s in &rows {
            let c = s.contribution_to_variance as f32;
            let y = self.y - row_h;
            let name = self.fit(&s.assumption, 9.0, label_w - 6.0);
            self.text(MARGIN, y + 4.0, 9.0, TEXT, name);
            let w = c.abs() * half;
            let (x, color) = if c >= 0.0 {
                (zero, POSITIVE)
            } else {
                (zero - w, NEGATIVE)
            };
            self.rect(x, y + 3.0, w.max(0.5), 9.0, color);
            let value = format!("{:.1}%", c * 100.0);
            let vw = self.width(&value, 9.0);
            self.text(MARGIN + WIDTH - vw, y + 4.0, 9.0, TEXT, value);
            self.y = y;
        }
        self.line((zero, top), (zero, self.y), AXIS);
        self.y -= 8.0;
    }

    /// `s`, shortened with an ellipsis to fit `width`.
    fn fit(&self, s: &str, size: f32, width: f32) -> String {
        if self.width(s, size) <= width {
            return s.to_string();
        }
        let mut t: String = s.to_string();
        while !t.is_empty() && self.width(&format!("{t}…"), size) > width {
            t.pop();
        }
        format!("{t}…")
    }
}

fn output_section(l: &mut Layout, model: &Model, o: &OutputResult) {
    let format = model.outputs.get(&o.name).and_then(|s| s.format);
    let label = o.label.clone().unwrap_or_else(|| o.name.clone());
    // Keep the heading with its sentences and chart.
    l.need(230.0);
    l.heading(&label);
    if let Some(p) = &o.periods {
        l.paragraph(
            &format!(
                "Statistics describe the final period ({}).",
                p.last().map(|x| x.label.clone()).unwrap_or_default()
            ),
            9.0,
            MUTED,
        );
    }
    for sentence in [
        certainty_sentence(o, &label, format),
        risk_sentence(o, &label, format),
        drawdown_sentence(o, format),
    ]
    .into_iter()
    .flatten()
    {
        l.paragraph(&plain(&sentence), 11.0, TEXT);
    }
    l.histogram(o, format);
    let stats: Vec<Vec<String>> = statistic_rows(o, format)
        .into_iter()
        .map(|(k, v)| vec![k, v])
        .collect();
    if !stats.is_empty() {
        l.subheading("Statistics");
        l.table(None, &stats, &[170.0, 110.0], &[false, true], BODY);
    }
    let categories: Vec<Vec<String>> = category_rows(o)
        .into_iter()
        .map(|(k, v)| vec![k, v])
        .collect();
    if !categories.is_empty() {
        l.subheading("Categories");
        l.table(None, &categories, &[170.0, 110.0], &[false, true], BODY);
    }
    if let Some(c) = &o.capability {
        let f = |v: Option<f64>| v.map_or("—".into(), |x| format!("{x:.3}"));
        l.subheading("Process capability");
        let rows = vec![
            vec!["Cp".into(), f(c.cp)],
            vec!["Cpk".into(), f(c.cpk)],
            vec!["Defects per million".into(), format!("{:.0}", c.ppm_total)],
        ];
        l.table(None, &rows, &[170.0, 110.0], &[false, true], BODY);
    }
    if let Some(periods) = &o.periods {
        l.subheading("By period");
        let rows: Vec<Vec<String>> = periods
            .iter()
            .map(|p| {
                vec![
                    p.label.clone(),
                    num(p.p5, format),
                    num(p.mean, format),
                    num(p.p95, format),
                ]
            })
            .collect();
        l.table(
            Some(&["Period", "P5", "Mean", "P95"]),
            &rows,
            &[150.0, 110.0, 110.0, 110.0],
            &[false, true, true, true],
            9.0,
        );
    }
    l.tornado(o);
}

/// Render the report (the same content as [`crate::render`]) as a PDF document.
pub fn render_pdf(model: &Model, result: &SimResult, generated_at: &str) -> Vec<u8> {
    let mut l = Layout::new();
    l.title(&model.name);
    if let Some(d) = &model.description {
        l.paragraph(d, 12.0, TEXT);
    }
    let rc = &result.receipt;
    l.paragraph(
        &format!(
            "{} trials · {} sampling · generated {}",
            rc.trials_run,
            sampling_label(rc.sampling),
            generated_at
        ),
        9.0,
        MUTED,
    );
    for o in &result.outputs {
        output_section(&mut l, model, o);
    }

    l.heading("Assumptions");
    let rows: Vec<Vec<String>> = assumption_rows(model)
        .into_iter()
        .map(|r| r.to_vec())
        .collect();
    l.table(
        Some(&["Name", "Description", "Distribution"]),
        &rows,
        &[120.0, 130.0, 245.0],
        &[false; 3],
        9.0,
    );
    if let Some(t) = forecast_table(result) {
        l.heading("Forecasts");
        let rows: Vec<Vec<String>> = t.rows.iter().map(|r| r.to_vec()).collect();
        l.table(
            Some(&FORECAST_COLUMNS),
            &rows,
            &[70.0, 70.0, 40.0, 60.0, 47.0, 47.0, 47.0, 47.0, 67.0],
            &[false, false, true, false, true, true, true, true, false],
            7.0,
        );
        for (name, note) in &t.notes {
            l.paragraph(&format!("{name}: {note}"), 8.0, MUTED);
        }
        l.paragraph(&plain(&t.footnote), 8.0, MUTED);
    }
    if !result.warnings.is_empty() {
        l.heading("Warnings");
        for w in &result.warnings {
            l.paragraph(&format!("• {w}"), 9.0, WARN);
        }
    }
    if !result.attribution.is_empty() {
        l.heading("Data sources");
        for a in &result.attribution {
            l.paragraph(&format!("• {a}"), 9.0, TEXT);
        }
    }
    l.heading("Reproducibility");
    l.paragraph(&reproducibility_text(result), 8.0, MUTED);
    l.paragraph(
        "Replay with 8ball replay receipt.json --model <model file>.",
        8.0,
        MUTED,
    );
    finish(l, &model.name)
}

/// Page footers (title, page numbers), then the PDF bytes.
fn finish(mut l: Layout, title: &str) -> Vec<u8> {
    let pages = l.pages.len();
    let short = l.fit(title, 8.0, WIDTH - 80.0);
    for i in 0..pages {
        let n = format!("Page {} of {pages}", i + 1);
        let w = l.width(&n, 8.0);
        l.pages[i].push(Op::Text {
            x: MARGIN,
            y: MARGIN - 20.0,
            size: 8.0,
            color: MUTED,
            text: short.clone(),
        });
        l.pages[i].push(Op::Text {
            x: MARGIN + WIDTH - w,
            y: MARGIN - 20.0,
            size: 8.0,
            color: MUTED,
            text: n,
        });
    }
    write(&l, title)
}

/// The scenario report: every run's overrides, the comparison with the base (differences beyond
/// Monte Carlo error marked `*`), then each run's output sections as in [`render_pdf`].
pub fn render_scenarios_pdf(sc: &ScenarioComparison, generated_at: &str) -> Vec<u8> {
    let base = &sc.scenarios[0].model;
    let title = format!("Scenarios: {}", base.name);
    let mut l = Layout::new();
    l.title(&title);
    if let Some(d) = &base.description {
        l.paragraph(d, 12.0, TEXT);
    }
    l.paragraph(
        &format!(
            "{} runs · {} trials each · {} sampling · seed {} shared by every run (common random numbers) · generated {}",
            sc.scenarios.len(),
            sc.trials,
            sampling_label(sc.sampling),
            sc.seed,
            generated_at
        ),
        9.0,
        MUTED,
    );
    l.heading("Scenarios");
    let rows: Vec<Vec<String>> = sc
        .scenarios
        .iter()
        .map(|r| {
            vec![
                r.name.clone(),
                r.description.clone().unwrap_or_default(),
                if r.overrides.is_empty() {
                    "—".into()
                } else {
                    r.overrides.join("; ")
                },
            ]
        })
        .collect();
    l.table(
        Some(&["Scenario", "Description", "Overrides"]),
        &rows,
        &[90.0, 150.0, 255.0],
        &[false; 3],
        8.0,
    );
    for o in &sc.comparison.outputs {
        let format = base.outputs.get(&o.output).and_then(|s| s.format);
        let label = base
            .outputs
            .get(&o.output)
            .and_then(|s| s.label.clone())
            .unwrap_or_else(|| o.output.clone());
        l.heading(&format!("{label}: comparison"));
        let stats: Vec<_> = o
            .stats
            .iter()
            .filter(|s| s.values.iter().any(Option::is_some))
            .collect();
        let rows: Vec<Vec<String>> = (0..sc.comparison.runs.len())
            .map(|i| {
                let mut row = vec![sc.comparison.runs[i].label.clone()];
                row.extend(stats.iter().map(|s| {
                    let f = if s.stat == "certainty" {
                        Some(OutputFormat::Percent)
                    } else {
                        format
                    };
                    match (s.values[i], s.deltas[i]) {
                        (None, _) => "—".into(),
                        (Some(v), None) => num(v, f),
                        (Some(v), Some(d)) => format!(
                            "{} ({}{}){}",
                            num(v, f),
                            if d > 0.0 { "+" } else { "" },
                            num(d, f),
                            if s.beyond_error[i] == Some(true) {
                                " *"
                            } else {
                                ""
                            }
                        ),
                    }
                }));
                row
            })
            .collect();
        let header: Vec<&str> = std::iter::once("Scenario")
            .chain(stats.iter().map(|s| stat_label(s.stat)))
            .collect();
        let w = 400.0 / stats.len().max(1) as f32;
        let widths: Vec<f32> = std::iter::once(95.0)
            .chain(stats.iter().map(|_| w))
            .collect();
        let numeric: Vec<bool> = std::iter::once(false)
            .chain(stats.iter().map(|_| true))
            .collect();
        l.table(Some(&header), &rows, &widths, &numeric, 8.0);
    }
    l.paragraph(
        &format!(
            "In brackets: the difference from the base. * beyond Monte Carlo error: more than {:.2} standard errors of the difference, treating the runs as independent samples; the runs share random numbers, so the test is conservative (a flagged difference is real). Median, P5 and P95 are not tested.",
            sc.comparison.z
        ),
        8.0,
        MUTED,
    );
    for r in &sc.scenarios {
        l.heading(&if r.name == eightball_model::scenario::BASE {
            "Base model".to_string()
        } else {
            format!("Scenario: {}", r.name)
        });
        for line in &r.overrides {
            l.paragraph(&format!("• {line}"), 9.0, TEXT);
        }
        for o in &r.result.outputs {
            output_section(&mut l, &r.model, o);
        }
        if !r.result.warnings.is_empty() {
            l.subheading("Warnings");
            for w in &r.result.warnings {
                l.paragraph(&format!("• {w}"), 9.0, WARN);
            }
        }
        l.paragraph(&reproducibility_text(&r.result), 8.0, MUTED);
    }
    finish(l, &title)
}

fn deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

fn write(l: &Layout, title: &str) -> Vec<u8> {
    let mut pdf = Pdf::new();
    let mut next = 0;
    let mut alloc = || {
        next += 1;
        Ref::new(next)
    };
    let (catalog, tree, info) = (alloc(), alloc(), alloc());
    let (type0, cid, descriptor, to_unicode, file) = (alloc(), alloc(), alloc(), alloc(), alloc());
    let font_name = Name(b"F1");
    let mut remap = subsetter::GlyphRemapper::new();
    let mut unicode: BTreeMap<u16, char> = BTreeMap::new();

    let mut page_ids = Vec::new();
    for ops in &l.pages {
        let (page_id, content_id) = (alloc(), alloc());
        page_ids.push(page_id);
        let mut c = Content::new();
        for op in ops {
            match op {
                Op::Text {
                    x,
                    y,
                    size,
                    color,
                    text,
                } => {
                    let mut codes = Vec::with_capacity(text.len() * 2);
                    for ch in text.chars() {
                        let g = remap.remap(l.glyph(ch));
                        unicode.entry(g).or_insert(ch);
                        codes.extend(g.to_be_bytes());
                    }
                    c.set_fill_rgb(color[0], color[1], color[2]);
                    c.begin_text();
                    c.set_font(font_name, *size);
                    c.next_line(*x, *y);
                    c.show(Str(&codes));
                    c.end_text();
                }
                Op::Rect { x, y, w, h, color } => {
                    c.set_fill_rgb(color[0], color[1], color[2]);
                    c.rect(*x, *y, *w, *h);
                    c.fill_nonzero();
                }
                Op::Line { from, to, color } => {
                    c.set_stroke_rgb(color[0], color[1], color[2]);
                    c.set_line_width(0.75);
                    c.move_to(from.0, from.1);
                    c.line_to(to.0, to.1);
                    c.stroke();
                }
            }
        }
        pdf.stream(content_id, &deflate(&c.finish()))
            .filter(Filter::FlateDecode);
        let mut page = pdf.page(page_id);
        page.media_box(Rect::new(0.0, 0.0, PAGE_W, PAGE_H));
        page.parent(tree);
        page.contents(content_id);
        page.resources().fonts().pair(font_name, type0);
        page.finish();
    }
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree)
        .kids(page_ids.iter().copied())
        .count(page_ids.len() as i32);
    pdf.document_info(info)
        .title(TextStr(title))
        .producer(TextStr("8ball"));

    let font = &l.font;
    let em = f32::from(font.units_per_em);
    let scale = |v: i16| f32::from(v) * 1000.0 / em;
    let system = SystemInfo {
        registry: Str(b"Adobe"),
        ordering: Str(b"Identity"),
        supplement: 0,
    };
    pdf.type0_font(type0)
        .base_font(Name(FONT_NAME))
        .encoding_predefined(Name(b"Identity-H"))
        .descendant_font(cid)
        .to_unicode(to_unicode);
    let widths: Vec<f32> = remap
        .remapped_gids()
        .map(|g| l.advance(g) * 1000.0)
        .collect();
    let mut cid_font = pdf.cid_font(cid);
    cid_font
        .subtype(CidFontType::Type2)
        .base_font(Name(FONT_NAME))
        .system_info(system)
        .font_descriptor(descriptor)
        .default_width(0.0)
        .cid_to_gid_map_predefined(Name(b"Identity"));
    cid_font.widths().consecutive(0, widths);
    cid_font.finish();
    let [x_min, y_min, x_max, y_max] = font.bbox;
    pdf.font_descriptor(descriptor)
        .name(Name(FONT_NAME))
        .flags(FontFlags::SYMBOLIC)
        .bbox(Rect::new(
            scale(x_min),
            scale(y_min),
            scale(x_max),
            scale(y_max),
        ))
        .italic_angle(0.0)
        .ascent(scale(font.ascender))
        .descent(scale(font.descender))
        .cap_height(scale(font.cap_height))
        .stem_v(80.0)
        .font_file2(file);
    let mut cmap = UnicodeCmap::new(Name(b"Custom"), system);
    for (g, ch) in &unicode {
        cmap.pair(*g, *ch);
    }
    pdf.stream(to_unicode, &deflate(&cmap.finish()))
        .filter(Filter::FlateDecode);
    let subset = subsetter::subset(LIBERATION_SANS, 0, &remap).expect("the bundled font subsets");
    pdf.stream(file, &deflate(&subset))
        .filter(Filter::FlateDecode)
        .pair(Name(b"Length1"), subset.len() as i32);
    pdf.finish()
}
