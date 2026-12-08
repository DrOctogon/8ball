use eightball_model::io;
use eightball_sim::{RunOptions, run};

#[test]
fn futura_report_is_self_contained_and_says_the_answer() {
    let m = io::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/futura-apartments.8ball.yaml"
    )))
    .unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(20_000),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let html = eightball_report::render(&m, &r, "2026-10-22");
    assert!(html.starts_with("<!doctype html>"));
    assert!(
        html.contains("chance that Profit or loss per month is at least $0"),
        "certainty sentence"
    );
    assert!(html.contains("<svg") && html.contains(r#"class="in""#));
    // Printable as a PDF from any browser without page-split charts or tables.
    assert!(html.contains("@media print") && html.contains("break-inside: avoid"));
    assert!(html.contains("units_rented") && html.contains("uniform discrete(min 30, max 40)"));
    // No scripts or external resources.
    for bad in ["<script", "http://", "https://", "src="] {
        assert!(!html.contains(bad), "report contains {bad}");
    }
}

#[test]
fn model_text_is_escaped() {
    let m = io::from_yaml_str("schema: 8ball/v0\nname: \"<script>alert(1)</script>\"\nassumptions:\n  a: { dist: { type: uniform, min: 0, max: 1 } }\noutputs: { a: { label: \"x<y\" } }\n").unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(100),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let html = eightball_report::render(&m, &r, "now");
    assert!(
        !html.contains("<script>") && html.contains("&lt;script&gt;") && html.contains("x&lt;y")
    );
}

#[test]
fn risk_is_explained_in_plain_words() {
    let m = io::from_yaml_str("schema: 8ball/v0\nname: r\nassumptions:\n  z: { dist: { type: normal, mean: 100, sd: 20 } }\nformulas: { cost: z, plain: z }\noutputs:\n  z: { label: Profit, risk: {} }\n  cost: { label: Cost, risk: { confidence: 0.99, tail: upper } }\n  plain: {}\n").unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(5_000),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let html = eightball_report::render(&m, &r, "2026-11-04");
    assert!(
        html.contains("In 95% of cases Profit is at least"),
        "{html}"
    );
    assert!(html.contains("In 99% of cases Cost is at most"));
    assert!(html.contains("worst 5% of cases") && html.contains("worst 1% of cases"));
    assert!(html.contains("Value at Risk (95%)") && html.contains("Conditional VaR (99%)"));
    assert_eq!(
        html.matches("Value at Risk").count(),
        2,
        "only outputs that declare risk"
    );
}

#[test]
fn max_drawdown_is_explained_for_per_period_outputs() {
    let m = io::from_yaml_str("schema: 8ball/v0\nname: r\ntimeline: { periods: 12 }\nassumptions:\n  flow: { dist: { type: normal, mean: 1, sd: 5 }, per_period: true }\nformulas:\n  cash: PREV(cash, 100) + flow\n  total: SUM(flow)\noutputs:\n  cash: { label: Cash balance, risk: {} }\n  total: { risk: {} }\n").unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(5_000),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let html = eightball_report::render(&m, &r, "2026-12-01");
    assert!(
        html.contains("largest fall from a peak") && html.contains("1 trial in 20"),
        "{html}"
    );
    assert_eq!(
        html.matches("Max drawdown (mean)").count(),
        1,
        "per-period outputs only"
    );
    assert!(html.contains("Max drawdown (P95)") && html.contains("Max drawdown (P99)"));
}

#[test]
fn process_assumptions_are_described() {
    let m = io::from_yaml_str("schema: 8ball/v0\nname: p\ntimeline: { periods: 3 }\nassumptions:\n  price: { process: { type: gbm, start: 100, drift: 0.01, volatility: 0.05 } }\n  rate: { process: { type: mean_reverting, start: 0.03, mean: 0.04, speed: 0.2, volatility: 0.002 } }\noutputs:\n  price: {}\n").unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(500),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let html = eightball_report::render(&m, &r, "2026-12-01");
    assert!(
        html.contains("GBM process, per period(start 100, drift 0.01, volatility 0.05)"),
        "{html}"
    );
    assert!(html.contains(
        "mean-reverting process, per period(start 0.03, mean 0.04, speed 0.2, volatility 0.002)"
    ));
    assert!(!html.contains("from forecast"));
}

#[test]
fn forecast_section_shows_method_and_backtest_coverage() {
    let dir = std::env::temp_dir().join(format!("8ball-report-fc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut csv = String::from("month,units\n");
    for t in 0..96 {
        let v = 200.0 + 2.0 * t as f64 + 30.0 * (t as f64 * std::f64::consts::PI / 6.0).sin();
        csv.push_str(&format!("{}-{:02}-01,{v:.1}\n", 2015 + t / 12, t % 12 + 1));
    }
    std::fs::write(dir.join("units.csv"), csv).unwrap();
    let m = io::from_yaml_str(
        "schema: 8ball/v0\nname: demand\ndata:\n  units: { source: units.csv, time: month, value: units }\nforecasts:\n  checked: { series: units, horizon: 6, interval: 0.8, validation: { kind: rolling_windows, size: 24 } }\n  plain: { series: units, horizon: 6 }\nassumptions:\n  a: { from_forecast: { forecast: checked, aggregate: sum } }\n  b: { from_forecast: { forecast: plain, aggregate: sum } }\nformulas:\n  total: a + b\noutputs:\n  total: {}\n",
    )
    .unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(2_000),
            seed: Some(1),
            base_dir: Some(dir.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    let html = eightball_report::render(&m, &r, "2026-12-02");
    std::fs::remove_dir_all(dir).ok();
    assert!(html.contains("<h2>Forecasts</h2>"));
    let checked = &r.forecasts.iter().find(|f| f.name == "checked").unwrap();
    let c = checked.calibration.as_ref().unwrap();
    // The row reports the coverage of the interval actually used, as a percentage.
    let first = &c.coverage[0];
    let used = if c.interval_method == "conformal" {
        first.conformal
    } else {
        first.model
    };
    if let Some(v) = used {
        assert!(
            html.contains(&format!("{:.1}%", 100.0 * v)),
            "80% coverage shown"
        );
    }
    // Sum and mean coverage sit next to the per-period coverage.
    let a = checked.aggregate_coverage.as_ref().unwrap();
    assert!(a.windows > 0 && html.contains("Sum coverage"));
    assert!(html.contains(&format!("{:.1}%", 100.0 * a.sum.unwrap())));
    assert!(html.contains(&format!("{:.1}%", 100.0 * a.mean.unwrap())));
    if let Some(note) = &c.note {
        assert!(html.contains(note.as_str()), "calibration note shown");
    }
    assert!(html.contains("80% ") && html.contains(&checked.method));
    // The unvalidated forecast says how to measure coverage.
    assert!(html.contains("not measured") && html.contains("kind: rolling_windows"));
    // A local file has no vintages to switch to, so it is not flagged as revised data.
    assert_eq!(checked.backtest_vintages, None);
    assert!(!html.contains("<td>revised</td>"));
}

#[test]
fn fetched_data_sources_are_attributed() {
    use eightball_model::snapshot::{SnapshotMeta, meta_path, sha256_hex};
    let dir = std::env::temp_dir().join(format!("8ball-report-attr-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let csv = b"date,cpi\n2024-01-01,1\n";
    std::fs::write(dir.join("cpi.csv"), csv).unwrap();
    let meta = SnapshotMeta {
        request: serde_json::json!({ "source": "fred", "series": "CPIAUCSL" }),
        url: "https://fred.stlouisfed.org/graph/fredgraph.csv?id=CPIAUCSL".into(),
        fetched_at: "2026-12-01T00:00:00Z".into(),
        sha256: sha256_hex(csv),
        units: None,
        adjustment: Default::default(),
        currency: None,
        frequency: None,
        attribution: "Source: FRED <test>".into(),
        licence: "public".into(),
        cadence_days: None,
        description: None,
        vintages_sha256: None,
    };
    std::fs::write(
        meta_path(&dir.join("cpi.csv")),
        serde_json::to_string(&meta).unwrap(),
    )
    .unwrap();
    let m = io::from_yaml_str("schema: 8ball/v0\nname: a\nassumptions:\n  a: { dist: { type: uniform, min: 0, max: 1 } }\noutputs: { a: {} }\ndata:\n  cpi: { source: cpi.csv, fetch: { source: fred, series: CPIAUCSL } }\n").unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(100),
            seed: Some(1),
            base_dir: Some(dir),
            ..Default::default()
        },
    )
    .unwrap();
    let html = eightball_report::render(&m, &r, "now");
    assert!(
        html.contains(
            "<h2>Data sources</h2><ul><li>cpi: Source: FRED &lt;test&gt; (public), fetched 2026-12-01T00:00:00Z</li>"
        ),
        "{html}"
    );
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Objects of a PDF in object-number order, located through the cross-reference table (each
/// offset must point at its object), as text with stream data cut off.
fn pdf_objects(pdf: &[u8]) -> Vec<String> {
    let tail = &pdf[pdf.len() - 64..];
    let at = find(tail, b"startxref").expect("startxref") + 9;
    let start: usize = String::from_utf8_lossy(&tail[at..])
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(
        pdf[start..].starts_with(b"xref"),
        "startxref points at the table"
    );
    let table = String::from_utf8_lossy(&pdf[start..]).into_owned();
    let mut lines = table.lines().skip(1);
    let count: usize = lines
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    lines
        .take(count)
        .enumerate()
        .filter(|(_, l)| l.trim_end().ends_with('n'))
        .map(|(i, l)| {
            let off: usize = l[..10].parse().unwrap();
            let obj = &pdf[off..];
            assert!(
                obj.starts_with(format!("{i} 0 obj").as_bytes()),
                "object {i} at offset {off}"
            );
            let end = find(obj, b"stream")
                .into_iter()
                .chain(find(obj, b"endobj"))
                .min()
                .unwrap();
            String::from_utf8_lossy(&obj[..end]).into_owned()
        })
        .collect()
}

#[test]
fn futura_pdf_is_well_formed_with_an_embedded_font_and_vector_charts() {
    let m = io::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/futura-apartments.8ball.yaml"
    )))
    .unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(5_000),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let pdf = eightball_report::render_pdf(&m, &r, "2026-12-05");
    assert!(pdf.starts_with(b"%PDF-1."));
    assert!(pdf.trim_ascii_end().ends_with(b"%%EOF"));
    let objects = pdf_objects(&pdf);
    let with = |key: &str| objects.iter().filter(|o| o.contains(key)).count();
    assert_eq!(with("/Type /Catalog"), 1);
    let pages = with("/Type /Page\n") + with("/Type /Page ") + with("/Type /Page/");
    assert!(pages >= 1, "pages");
    // A subset TrueType font embedded as a CID font, with a ToUnicode map for text extraction.
    assert_eq!(with("/Subtype /Type0"), 1);
    assert_eq!(with("/Subtype /CIDFontType2"), 1);
    assert_eq!(with("/FontFile2"), 1);
    assert_eq!(with("/ToUnicode"), 1);
    assert!(with("/BaseFont /EIGHTB+LiberationSans") >= 2);
    assert!(with("/Length1") == 1);
    // Small enough to email: the font is subset.
    assert!(pdf.len() < 150_000, "{} bytes", pdf.len());
    // Content streams draw rectangles (histogram bars, tornado) and text; decompress one.
    let page = objects
        .iter()
        .position(|o| o.contains("/Contents"))
        .unwrap();
    let contents: usize = objects[page]
        .split("/Contents ")
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let raw = pdf_stream(&pdf, contents);
    let ops = String::from_utf8_lossy(&raw);
    assert!(ops.contains(" re") && ops.contains(" Tj") && ops.contains("/F1"));
    assert!(
        ops.matches(" re").count() >= 20,
        "histogram bars as rectangles"
    );
}

/// Decompressed data of stream object `id`.
fn pdf_stream(pdf: &[u8], id: usize) -> Vec<u8> {
    let head = format!("\n{id} 0 obj");
    let at = pdf
        .windows(head.len())
        .position(|w| w == head.as_bytes())
        .unwrap();
    let rest = &pdf[at..];
    let s = rest.windows(6).position(|w| w == b"stream").unwrap() + 7;
    let e = rest.windows(9).position(|w| w == b"endstream").unwrap();
    miniz_oxide::inflate::decompress_to_vec_zlib(rest[s..e].trim_ascii_end()).unwrap()
}

#[test]
fn workbook_reads_back_with_every_statistic_and_native_charts() {
    use calamine::{Data, Reader, Xlsx, open_workbook_from_rs};
    let m = io::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/beauty-product-launch.8ball.yaml"
    )))
    .unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(2_000),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let bytes = eightball_report::render_xlsx(&m, &r, "2026-12-05").unwrap();
    // Two native charts per output (histogram, tornado) in the package.
    let charts = (1..=8)
        .filter(|i| find(&bytes, format!("xl/charts/chart{i}.xml").as_bytes()).is_some())
        .count();
    assert_eq!(charts, 2 * r.outputs.len());
    let mut wb: Xlsx<_> = open_workbook_from_rs(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(
        wb.sheet_names(),
        [
            "Inputs",
            "Assumptions",
            "Outputs",
            "Sensitivity",
            "Charts",
            "Run"
        ]
    );
    let outputs = wb.worksheet_range("Outputs").unwrap();
    let rows: Vec<&[Data]> = outputs.rows().collect();
    let cell = |label: &str, col: usize| -> f64 {
        let row = rows
            .iter()
            .find(|r| r[0] == Data::String(label.into()))
            .unwrap_or_else(|| panic!("row {label}"));
        match &row[col] {
            Data::Float(v) => *v,
            other => panic!("{label}: {other:?}"),
        }
    };
    for (i, o) in r.outputs.iter().enumerate() {
        let col = i + 1;
        assert_eq!(rows[0][col], Data::String(o.name.clone()));
        let s = o.summary.as_ref().unwrap();
        for (label, v) in [
            ("Mean", s.mean),
            ("Median", s.median),
            ("Standard deviation", s.std),
            ("Skewness", s.skewness),
            ("Kurtosis", s.kurtosis),
            ("Minimum", s.min),
            ("Maximum", s.max),
            ("Mean standard error", s.mean_std_error),
        ] {
            assert_eq!(cell(label, col), v, "{} {label}", o.name);
        }
        for (p, v) in &o.percentiles {
            if *p > 0.0 && *p < 1.0 {
                assert_eq!(cell(&format!("P{}", (p * 100.0).round()), col), *v);
            }
        }
        if let Some(c) = &o.certainty {
            assert_eq!(cell("Certainty", col), c.certainty);
        }
        if let Some(risk) = &o.risk {
            assert_eq!(cell("Value at Risk (95%)", col), risk.var);
        }
    }
    assert_eq!(cell("P1", 1), {
        let mut v = r.outputs[0].values.clone();
        eightball_stats::sort_finite(&mut v);
        eightball_stats::percentile(&v, 0.01)
    });
    let assumptions = wb.worksheet_range("Assumptions").unwrap();
    assert_eq!(assumptions.rows().count(), m.assumptions.len() + 1);
    let sensitivity = wb.worksheet_range("Sensitivity").unwrap();
    let pairs: usize = r.outputs.iter().map(|o| o.sensitivity.len()).sum();
    assert_eq!(sensitivity.rows().count(), pairs + 1);
    let inputs = wb.worksheet_range("Inputs").unwrap();
    assert_eq!(
        inputs.rows().count(),
        m.inputs.len() + r.receipt.decisions.len() + 1
    );
}

#[test]
fn scenario_report_reads_back_with_every_compared_statistic() {
    use calamine::{Data, Reader, Xlsx, open_workbook_from_rs};
    let m = io::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/saas-dcf-scenarios.8ball.yaml"
    )))
    .unwrap();
    let sc = eightball_store::run_scenarios(
        &m,
        &RunOptions {
            trials: Some(2_000),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let pdf = eightball_report::render_scenarios_pdf(&sc, "2026-12-06");
    assert!(pdf.starts_with(b"%PDF-1.") && pdf.trim_ascii_end().ends_with(b"%%EOF"));
    let objects = pdf_objects(&pdf);
    // Comparison tables, then four runs' output sections with histograms: several pages.
    let pages = objects.iter().filter(|o| o.contains("/Contents")).count();
    assert!(pages >= 4, "{pages} pages");

    let bytes = eightball_report::render_scenarios_xlsx(&sc, "2026-12-06").unwrap();
    let mut wb: Xlsx<_> = open_workbook_from_rs(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(
        wb.sheet_names(),
        [
            "Scenarios",
            "Comparison",
            "1 base",
            "2 bear",
            "3 bull",
            "4 higher_discount_rate",
            "Run"
        ]
    );
    let scenarios = wb.worksheet_range("Scenarios").unwrap();
    assert_eq!(
        scenarios.get_value((4, 2)),
        Some(&Data::String("input discount_rate: 0.1 → 0.12".into()))
    );
    let rows: Vec<Vec<Data>> = wb
        .worksheet_range("Comparison")
        .unwrap()
        .rows()
        .map(<[Data]>::to_vec)
        .collect();
    let mut checked = 0;
    for o in &sc.comparison.outputs {
        for s in o
            .stats
            .iter()
            .filter(|s| s.values.iter().any(Option::is_some))
        {
            for (i, run) in sc.comparison.runs.iter().enumerate() {
                let row = rows
                    .iter()
                    .find(|r| {
                        r[0] == Data::String(o.output.clone())
                            && r[1] == Data::String(eightball_report::stat_label(s.stat).into())
                            && r[2] == Data::String(run.label.clone())
                    })
                    .unwrap_or_else(|| panic!("{} {} {}", o.output, s.stat, run.label));
                assert_eq!(row[3], s.values[i].map_or(Data::Empty, Data::Float));
                assert_eq!(row[4], s.deltas[i].map_or(Data::Empty, Data::Float));
                assert_eq!(row[6], s.beyond_error[i].map_or(Data::Empty, Data::Bool));
                checked += 1;
            }
        }
    }
    // 3 outputs × 5 statistics (+ certainty of enterprise value) × 4 runs.
    assert_eq!(checked, (3 * 5 + 1) * 4);
    // Each run's statistics sheet is the single-run Outputs sheet of that run.
    let bear = wb.worksheet_range("2 bear").unwrap();
    let mean = bear
        .rows()
        .find(|r| r[0] == Data::String("Mean".into()))
        .unwrap();
    let bear_run = &sc.scenarios[1].result;
    assert_eq!(
        mean[1],
        Data::Float(bear_run.outputs[0].summary.as_ref().unwrap().mean)
    );
}

#[test]
fn text_outputs_show_category_frequencies() {
    use calamine::{Data, Reader, Xlsx, open_workbook_from_rs};
    let m = io::from_yaml_str("schema: 8ball/v0\nname: t\nassumptions:\n  x: { dist: { type: uniform, min: 0, max: 1 } }\nformulas:\n  band: IF(x < 0.5, \"a<b\", \"high\")\noutputs:\n  band: {}\n  x: {}\n").unwrap();
    let r = run(
        &m,
        &RunOptions {
            trials: Some(2_000),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let html = eightball_report::render(&m, &r, "now");
    assert!(html.contains("<h3>Categories</h3>") && html.contains("<td>a&lt;b</td>"));
    let pdf = eightball_report::render_pdf(&m, &r, "now");
    assert!(pdf.starts_with(b"%PDF-1."));
    let bytes = eightball_report::render_xlsx(&m, &r, "now").unwrap();
    let mut wb: Xlsx<_> = open_workbook_from_rs(std::io::Cursor::new(bytes)).unwrap();
    let outputs = wb.worksheet_range("Outputs").unwrap();
    let share: f64 = outputs
        .rows()
        .filter(|row| matches!(&row[0], Data::String(s) if s.starts_with("Share \"")))
        .flat_map(|row| row[1..].iter())
        .filter_map(|c| match c {
            Data::Float(v) => Some(*v),
            _ => None,
        })
        .sum();
    assert!((share - 1.0).abs() < 1e-9, "shares sum to {share}");
}
