//! The results as an Excel workbook: sheets Inputs, Assumptions, Outputs (statistics and
//! percentiles 1–99), Sensitivity, Charts (native Excel charts over the workbook's own data) and
//! Run (the receipt). Values are full-precision numbers; currency and percent outputs get number
//! formats.

use eightball_model::{InputValue, Model, OutputFormat};
use eightball_sim::{OutputResult, SimResult, histogram};
use eightball_stats::{percentile, sort_finite};
use rust_xlsxwriter::{Chart, ChartType, Format, Workbook, Worksheet, XlsxError};

use eightball_store::ScenarioComparison;

use crate::{assumption_rows, sampling_label, stat_label};

/// Rows of the Charts sheet per output (a histogram and a tornado side by side).
const CHART_ROWS: u32 = 18;
/// First column of the histogram data on the Charts sheet (right of the charts).
const CHART_DATA_COL: u16 = 18;

fn number_format(f: Option<OutputFormat>) -> Format {
    match f {
        Some(OutputFormat::Currency) => Format::new().set_num_format("$#,##0.00"),
        Some(OutputFormat::Percent) => Format::new().set_num_format("0.00%"),
        _ => Format::new(),
    }
}

/// Write a number; NaN and infinities (which a cell cannot hold) leave the cell empty.
fn number(ws: &mut Worksheet, row: u32, col: u16, v: f64, f: &Format) -> Result<(), XlsxError> {
    if v.is_finite() {
        ws.write_number_with_format(row, col, v, f)?;
    }
    Ok(())
}

fn header(ws: &mut Worksheet, cells: &[&str]) -> Result<(), XlsxError> {
    let bold = Format::new().set_bold();
    for (c, h) in cells.iter().enumerate() {
        ws.write_string_with_format(0, c as u16, *h, &bold)?;
    }
    ws.set_freeze_panes(1, 0)?;
    Ok(())
}

fn sheet(name: &str) -> Result<Worksheet, XlsxError> {
    let mut ws = Worksheet::new();
    ws.set_name(name)?;
    Ok(ws)
}

fn inputs_sheet(model: &Model, result: &SimResult) -> Result<Worksheet, XlsxError> {
    let mut ws = sheet("Inputs")?;
    header(&mut ws, &["Name", "Kind", "Value"])?;
    let mut row = 1;
    for (name, v) in &model.inputs {
        ws.write_string(row, 0, name)?;
        ws.write_string(row, 1, "input")?;
        match v {
            InputValue::Number(x) => number(&mut ws, row, 2, *x, &Format::new())?,
            InputValue::Bool(b) => {
                ws.write_boolean(row, 2, *b)?;
            }
            InputValue::Text(t) => {
                ws.write_string(row, 2, t)?;
            }
            // Lists and tables as their JSON text.
            other => {
                ws.write_string(row, 2, serde_json::to_string(other).unwrap_or_default())?;
            }
        }
        row += 1;
    }
    for (name, v) in &result.receipt.decisions {
        ws.write_string(row, 0, name)?;
        ws.write_string(row, 1, "decision")?;
        number(&mut ws, row, 2, *v, &Format::new())?;
        row += 1;
    }
    ws.set_column_width(0, 28)?;
    ws.set_column_width(2, 18)?;
    Ok(ws)
}

fn assumptions_sheet(model: &Model, result: &SimResult) -> Result<Worksheet, XlsxError> {
    let mut ws = sheet("Assumptions")?;
    header(
        &mut ws,
        &[
            "Name",
            "Description",
            "Distribution",
            "Mean",
            "Standard deviation",
            "Minimum",
            "Maximum",
        ],
    )?;
    for (i, [name, label, dist]) in assumption_rows(model).into_iter().enumerate() {
        let row = i as u32 + 1;
        ws.write_string(row, 0, &name)?;
        ws.write_string(row, 1, &label)?;
        ws.write_string(row, 2, &dist)?;
        let summary = result
            .assumptions
            .iter()
            .find(|a| a.name == name)
            .and_then(|a| a.summary.as_ref());
        if let Some(s) = summary {
            for (c, v) in [s.mean, s.std, s.min, s.max].into_iter().enumerate() {
                number(&mut ws, row, 3 + c as u16, v, &Format::new())?;
            }
        }
    }
    ws.set_column_width(0, 24)?;
    ws.set_column_width(1, 28)?;
    ws.set_column_width(2, 44)?;
    Ok(ws)
}

/// Statistic rows of the Outputs sheet: label, value, and whether it is in the output's units.
fn output_statistics(o: &OutputResult) -> Vec<(String, f64, bool)> {
    let mut rows = Vec::new();
    if let Some(s) = &o.summary {
        rows.extend([
            ("Trials", s.count as f64, false),
            ("Mean", s.mean, true),
            ("Median", s.median, true),
            ("Standard deviation", s.std, true),
            ("Variance", s.variance, false),
            ("Skewness", s.skewness, false),
            ("Kurtosis", s.kurtosis, false),
            ("Coefficient of variation", s.coeff_of_variation, false),
            ("Minimum", s.min, true),
            ("Maximum", s.max, true),
            ("Range", s.range, true),
            ("Mean standard error", s.mean_std_error, true),
        ]);
    }
    rows.push(("Invalid trials", o.invalid_trials as f64, false));
    let mut rows: Vec<(String, f64, bool)> = rows
        .into_iter()
        .map(|(k, v, units)| (k.to_string(), v, units))
        .collect();
    // A text output: the share of trials per category, most frequent first.
    if let Some(t) = &o.text {
        for c in &t.categories {
            rows.push((format!("Share \"{}\"", c.value), c.share, false));
        }
    }
    if let Some(c) = &o.certainty {
        rows.push(("Certainty".into(), c.certainty, false));
        rows.push(("Certainty minimum".into(), c.min.unwrap_or(f64::NAN), true));
        rows.push(("Certainty maximum".into(), c.max.unwrap_or(f64::NAN), true));
    }
    if let Some(r) = &o.risk {
        let c = crate::pct_label(r.confidence);
        rows.push((format!("Value at Risk ({c}%)"), r.var, true));
        rows.push((format!("Conditional VaR ({c}%)"), r.cvar, true));
    }
    if let Some(c) = &o.capability {
        rows.push(("Cp".into(), c.cp.unwrap_or(f64::NAN), false));
        rows.push(("Cpk".into(), c.cpk.unwrap_or(f64::NAN), false));
        rows.push(("Defects per million".into(), c.ppm_total, false));
    }
    let mut sorted = o.values.clone();
    sort_finite(&mut sorted);
    for p in 1..=99 {
        let v = if sorted.is_empty() {
            f64::NAN
        } else {
            percentile(&sorted, f64::from(p) / 100.0)
        };
        rows.push((format!("P{p}"), v, true));
    }
    rows
}

/// Statistics down, outputs across (column A names the statistic, row 1 the output).
fn outputs_sheet(model: &Model, result: &SimResult) -> Result<Worksheet, XlsxError> {
    let mut ws = sheet("Outputs")?;
    let bold = Format::new().set_bold();
    ws.write_string_with_format(0, 0, "Statistic", &bold)?;
    ws.write_string_with_format(1, 0, "Label", &bold)?;
    let mut labels: Vec<String> = Vec::new();
    for (i, o) in result.outputs.iter().enumerate() {
        let col = i as u16 + 1;
        ws.write_string_with_format(0, col, &o.name, &bold)?;
        ws.write_string(1, col, o.label.as_deref().unwrap_or(&o.name))?;
        let units = number_format(model.outputs.get(&o.name).and_then(|s| s.format));
        let ratio = Format::new().set_num_format("0.0%");
        let general = Format::new();
        for (label, v, in_units) in output_statistics(o) {
            // Outputs share row positions; a statistic only some outputs have gets its own row.
            let row = match labels.iter().position(|l| *l == label) {
                Some(r) => r,
                None => {
                    labels.push(label.clone());
                    labels.len() - 1
                }
            } as u32
                + 2;
            let f = if in_units {
                &units
            } else if label == "Certainty" {
                &ratio
            } else {
                &general
            };
            number(&mut ws, row, col, v, f)?;
        }
        ws.set_column_width(col, 16)?;
    }
    for (r, l) in labels.iter().enumerate() {
        ws.write_string_with_format(r as u32 + 2, 0, l, &bold)?;
    }
    ws.set_column_width(0, 26)?;
    ws.set_freeze_panes(2, 1)?;
    Ok(ws)
}

/// First and last Sensitivity row of each output (`None`: no sensitivity).
type RowSpans = Vec<Option<(u32, u32)>>;

/// One row per output and assumption, grouped by output (strongest first); returns each output's
/// rows for the tornado charts.
fn sensitivity_sheet(result: &SimResult) -> Result<(Worksheet, RowSpans), XlsxError> {
    let mut ws = sheet("Sensitivity")?;
    header(
        &mut ws,
        &[
            "Output",
            "Assumption",
            "Rank correlation",
            "Contribution to variance",
        ],
    )?;
    let pct = Format::new().set_num_format("0.0%");
    let mut row = 1;
    let mut spans = Vec::new();
    for o in &result.outputs {
        let first = row;
        for s in &o.sensitivity {
            ws.write_string(row, 0, &o.name)?;
            ws.write_string(row, 1, &s.assumption)?;
            number(&mut ws, row, 2, s.rank_correlation, &Format::new())?;
            number(&mut ws, row, 3, s.contribution_to_variance, &pct)?;
            row += 1;
        }
        spans.push((row > first).then(|| (first, row - 1)));
    }
    ws.set_column_width(0, 24)?;
    ws.set_column_width(1, 24)?;
    ws.set_column_width(2, 16)?;
    ws.set_column_width(3, 24)?;
    Ok((ws, spans))
}

/// Native Excel charts: a histogram (column chart over 30 bins written to the right of the
/// charts) and a tornado (bar chart of contribution to variance from the Sensitivity sheet).
fn charts_sheet(result: &SimResult, spans: &[Option<(u32, u32)>]) -> Result<Worksheet, XlsxError> {
    let mut ws = sheet("Charts")?;
    let bold = Format::new().set_bold();
    for (i, o) in result.outputs.iter().enumerate() {
        let label = o.label.as_deref().unwrap_or(&o.name);
        let top = i as u32 * CHART_ROWS;
        let h = histogram(&o.values, 30, None);
        if !h.counts.is_empty() {
            let col = CHART_DATA_COL + 2 * i as u16;
            ws.write_string_with_format(0, col, format!("{} bin", o.name), &bold)?;
            ws.write_string_with_format(0, col + 1, format!("{} trials", o.name), &bold)?;
            for (b, &c) in h.counts.iter().enumerate() {
                let mid = (h.edges[b] + h.edges[b + 1]) / 2.0;
                number(
                    &mut ws,
                    b as u32 + 1,
                    col,
                    mid,
                    &Format::new().set_num_format("#,##0.00"),
                )?;
                ws.write_number(b as u32 + 1, col + 1, c as f64)?;
            }
            let n = h.counts.len() as u32;
            let mut chart = Chart::new(ChartType::Column);
            chart
                .add_series()
                .set_name(&format!("{label} (trials)"))
                .set_categories(("Charts", 1, col, n, col))
                .set_values(("Charts", 1, col + 1, n, col + 1))
                .set_gap(10);
            chart
                .title()
                .set_name(&format!("{label}: forecast distribution"));
            chart.legend().set_hidden();
            chart.x_axis().set_num_format("#,##0");
            chart.set_width(480).set_height(320);
            ws.insert_chart(top, 0, &chart)?;
        }
        if let Some((first, last)) = spans[i] {
            let mut chart = Chart::new(ChartType::Bar);
            chart
                .add_series()
                .set_name("Contribution to variance")
                .set_categories(("Sensitivity", first, 1, last, 1))
                .set_values(("Sensitivity", first, 3, last, 3));
            chart.title().set_name(&format!("{label}: what drives it"));
            chart.legend().set_hidden();
            // Strongest driver on top.
            chart.y_axis().set_reverse();
            chart.x_axis().set_num_format("0%");
            chart.set_width(480).set_height(320);
            ws.insert_chart(top, 8, &chart)?;
        }
    }
    Ok(ws)
}

fn run_sheet(
    model: &Model,
    result: &SimResult,
    generated_at: &str,
) -> Result<Worksheet, XlsxError> {
    let mut ws = sheet("Run")?;
    header(&mut ws, &["Field", "Value"])?;
    let rc = &result.receipt;
    let rows = [
        ("Model", model.name.clone()),
        ("Generated", generated_at.to_string()),
        ("Run id", rc.run_id.clone()),
        ("Model SHA-256", rc.model_sha256.clone()),
        ("Seed", rc.seed.to_string()),
        ("Trials", rc.trials_run.to_string()),
        ("Sampling", sampling_label(rc.sampling).to_string()),
        ("Engine", format!("8ball {}", rc.engine_version)),
        ("Platform", rc.platform.clone()),
    ];
    for (r, (k, v)) in rows.iter().enumerate() {
        ws.write_string(r as u32 + 1, 0, *k)?;
        ws.write_string(r as u32 + 1, 1, v)?;
    }
    for (r, w) in result.warnings.iter().enumerate() {
        ws.write_string((rows.len() + 1 + r) as u32, 0, "Warning")?;
        ws.write_string((rows.len() + 1 + r) as u32, 1, w)?;
    }
    ws.set_column_width(0, 18)?;
    ws.set_column_width(1, 70)?;
    Ok(ws)
}

/// Render the results as an `.xlsx` workbook.
pub fn render_xlsx(
    model: &Model,
    result: &SimResult,
    generated_at: &str,
) -> Result<Vec<u8>, String> {
    let build = || -> Result<Vec<u8>, XlsxError> {
        let mut wb = Workbook::new();
        wb.push_worksheet(inputs_sheet(model, result)?);
        wb.push_worksheet(assumptions_sheet(model, result)?);
        wb.push_worksheet(outputs_sheet(model, result)?);
        let (sensitivity, spans) = sensitivity_sheet(result)?;
        wb.push_worksheet(sensitivity);
        wb.push_worksheet(charts_sheet(result, &spans)?);
        wb.push_worksheet(run_sheet(model, result, generated_at)?);
        wb.save_to_buffer()
    };
    build().map_err(|e| format!("cannot build the workbook: {e}"))
}

/// One row per scenario: name, description, overrides (one per line).
fn scenarios_sheet(sc: &ScenarioComparison) -> Result<Worksheet, XlsxError> {
    let mut ws = sheet("Scenarios")?;
    header(&mut ws, &["Scenario", "Description", "Overrides"])?;
    let wrap = Format::new().set_text_wrap();
    for (r, run) in sc.scenarios.iter().enumerate() {
        let row = r as u32 + 1;
        ws.write_string(row, 0, &run.name)?;
        ws.write_string(row, 1, run.description.as_deref().unwrap_or(""))?;
        ws.write_string_with_format(row, 2, run.overrides.join("\n"), &wrap)?;
    }
    ws.set_column_width(0, 18)?;
    ws.set_column_width(1, 40)?;
    ws.set_column_width(2, 70)?;
    Ok(ws)
}

/// The comparison in long form: one row per output, statistic and run.
fn comparison_sheet(sc: &ScenarioComparison) -> Result<Worksheet, XlsxError> {
    let mut ws = sheet("Comparison")?;
    header(
        &mut ws,
        &[
            "Output",
            "Statistic",
            "Scenario",
            "Value",
            "Difference from base",
            "Std. error of difference",
            "Beyond Monte Carlo error",
        ],
    )?;
    let base = &sc.scenarios[0].model;
    let mut row = 1;
    for o in &sc.comparison.outputs {
        let units = number_format(base.outputs.get(&o.output).and_then(|s| s.format));
        let ratio = Format::new().set_num_format("0.00%");
        for s in &o.stats {
            if s.values.iter().all(Option::is_none) {
                continue;
            }
            let f = if s.stat == "certainty" {
                &ratio
            } else {
                &units
            };
            for (i, run) in sc.comparison.runs.iter().enumerate() {
                ws.write_string(row, 0, &o.output)?;
                ws.write_string(row, 1, stat_label(s.stat))?;
                ws.write_string(row, 2, &run.label)?;
                if let Some(v) = s.values[i] {
                    number(&mut ws, row, 3, v, f)?;
                }
                if let Some(d) = s.deltas[i] {
                    number(&mut ws, row, 4, d, f)?;
                }
                if let Some(e) = s.delta_std_errors[i] {
                    number(&mut ws, row, 5, e, f)?;
                }
                if let Some(b) = s.beyond_error[i] {
                    ws.write_boolean(row, 6, b)?;
                }
                row += 1;
            }
        }
    }
    for (c, w) in [24, 16, 18, 16, 20, 22, 24].into_iter().enumerate() {
        ws.set_column_width(c as u16, w)?;
    }
    Ok(ws)
}

/// The scenario comparison as a workbook: sheets Scenarios, Comparison, one statistics sheet per
/// run (as the Outputs sheet of [`render_xlsx`], named `1 base`, `2 <scenario>`, …) and Run (the
/// base receipt; every run shares its seed, trials and sampling).
pub fn render_scenarios_xlsx(
    sc: &ScenarioComparison,
    generated_at: &str,
) -> Result<Vec<u8>, String> {
    let build = || -> Result<Vec<u8>, XlsxError> {
        let mut wb = Workbook::new();
        wb.push_worksheet(scenarios_sheet(sc)?);
        wb.push_worksheet(comparison_sheet(sc)?);
        for (i, run) in sc.scenarios.iter().enumerate() {
            let mut ws = outputs_sheet(&run.model, &run.result)?;
            // Sheet names: at most 31 characters, none of []:*?/\
            let name: String = format!("{} {}", i + 1, run.name)
                .chars()
                .map(|c| if "[]:*?/\\".contains(c) { '_' } else { c })
                .take(31)
                .collect();
            ws.set_name(name.trim_end())?;
            wb.push_worksheet(ws);
        }
        let base = &sc.scenarios[0];
        wb.push_worksheet(run_sheet(&base.model, &base.result, generated_at)?);
        wb.save_to_buffer()
    };
    build().map_err(|e| format!("cannot build the workbook: {e}"))
}
