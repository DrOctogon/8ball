//! Acceptance tests for the Excel importer (e15s01, e15s02): the rebuilt Crystal Ball tutorials
//! reproduce their templates' results, synthetic workbooks reproduce LibreOffice's cached values,
//! and every formula cell is either converted or reported.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use calamine::{Data, Reader, open_workbook_auto};
use eightball_excel::{CellRef, ImportOptions, ImportReport, Status, import};
use eightball_model::{Model, Severity, io, validate};
use eightball_sim::{RunOptions, run};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn spike_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../specs/epics/e15-excel-model-import/spike/fixtures")
        .join(name)
}

const SYNTHETIC: &[&str] = &[
    "arithmetic.xlsx",
    "cross_sheet.xlsx",
    "cross_sheet.ods",
    "cross_sheet.xls",
    "names.xlsx",
    "refused.xlsx",
];

fn options(outputs: &[CellRef]) -> ImportOptions {
    let mut o = ImportOptions::default();
    o.outputs = outputs.to_vec();
    o
}

/// Every formula cell calamine sees, with its cached value.
fn formula_cells(path: &Path) -> Vec<(CellRef, Data)> {
    let mut wb = open_workbook_auto(path).unwrap();
    let mut out = Vec::new();
    for sheet in wb.sheet_names() {
        let formulas = wb.worksheet_formula(&sheet).unwrap();
        let values = wb.worksheet_range(&sheet).unwrap();
        let (r0, c0) = formulas.start().unwrap_or((0, 0));
        for (r, c, f) in formulas.used_cells() {
            if f.is_empty() {
                continue;
            }
            let (row, col) = (r0 + r as u32, c0 + c as u32);
            let v = values.get_value((row, col)).cloned().unwrap_or(Data::Empty);
            out.push((
                CellRef {
                    sheet: sheet.clone(),
                    row,
                    col,
                },
                v,
            ));
        }
    }
    out
}

/// Deterministic run: no assumptions, one trial.
fn evaluate(model: &Model) -> HashMap<String, f64> {
    let r = run(
        model,
        &RunOptions {
            trials: Some(1),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    r.outputs
        .iter()
        .map(|o| (o.name.clone(), o.values[0]))
        .collect()
}

fn assert_valid(model: &Model) {
    let errors: Vec<_> = validate(model)
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn synthetic_workbooks_reproduce_their_cached_values() {
    for name in SYNTHETIC {
        let path = fixture(name);
        let cells = formula_cells(&path);
        let outputs: Vec<CellRef> = cells.iter().map(|(c, _)| c.clone()).collect();
        let (model, report) = import(&path, &options(&outputs)).unwrap();
        assert_valid(&model);
        let values = evaluate(&model);
        let mut compared = 0;
        let mut skipped = Vec::new();
        for (cell, cached) in &cells {
            let Some(node) = report.names.get(&cell.to_string()) else {
                continue; // refused
            };
            let expected = match cached {
                Data::Float(v) => *v,
                Data::Int(v) => *v as f64,
                Data::Bool(b) => f64::from(u8::from(*b)),
                other => {
                    skipped.push(format!("{cell} {other:?}"));
                    continue;
                }
            };
            let got = values[node];
            let tolerance = 1e-9 * expected.abs().max(1e-300);
            assert!(
                (got - expected).abs() <= tolerance,
                "{name} {cell} ({node}): 8ball {got}, workbook {expected}"
            );
            compared += 1;
        }
        // Only cells whose cached value is an error (#N/A imported as NaN) go uncompared.
        assert!(compared > 0, "{name}");
        assert!(
            skipped.iter().all(|s| s.contains("Error(")),
            "{name}: {skipped:?}"
        );
    }
}

#[test]
fn every_formula_cell_is_converted_or_reported_once() {
    let all = SYNTHETIC
        .iter()
        .chain(&["refused_raw.xlsx"])
        .map(|n| fixture(n))
        .chain(["futura-apartments.xlsx", "vision-research.xlsx"].map(spike_fixture));
    for path in all {
        let cells = formula_cells(&path);
        let everything: Vec<CellRef> = cells.iter().map(|(c, _)| c.clone()).collect();
        for opts in [ImportOptions::default(), options(&everything)] {
            let (model, report) = import(&path, &opts).unwrap();
            assert_valid(&model);
            check_report(&path, &report, &cells, opts.outputs.is_empty());
        }
    }
}

fn check_report(path: &Path, report: &ImportReport, cells: &[(CellRef, Data)], default: bool) {
    let s = &report.summary;
    assert_eq!(
        s.formula_cells,
        s.converted + s.approximated + s.folded + s.presentation + s.refused + s.not_imported,
        "{path:?}"
    );
    let mut listed: HashMap<&str, usize> = HashMap::new();
    for e in &report.cells {
        *listed.entry(e.cell.as_str()).or_default() += 1;
    }
    let mut converted = 0;
    for (cell, _) in cells {
        let key = cell.to_string();
        let times = listed.get(key.as_str()).copied().unwrap_or(0);
        let node = report.names.get(&key);
        match times {
            0 if node.is_some() => converted += 1,
            0 => assert!(default, "{path:?} {key} is neither converted nor reported"),
            1 => {}
            n => panic!("{path:?} {key} reported {n} times"),
        }
    }
    assert_eq!(converted, s.converted, "{path:?}");
    if !default {
        // Data table cells have no formula text, so calamine does not list them as outputs.
        assert_eq!(s.not_imported, s.formula_cells - cells.len(), "{path:?}");
    }
}

#[test]
fn refused_cells_carry_their_reason() {
    // Default outputs: every unread formula cell, including the data table and the cycles.
    let reasons = |name: &str| -> HashMap<String, (Status, String, Vec<String>)> {
        let (_, report) = import(&fixture(name), &ImportOptions::default()).unwrap();
        report
            .cells
            .into_iter()
            .map(|e| (e.cell, (e.status, e.reason.to_string(), e.cycle)))
            .collect()
    };
    let r = reasons("refused.xlsx");
    let reason = |c: &str| r[&format!("Model!{c}")].1.as_str();
    assert_eq!(reason("B2"), "text not yet supported"); // the text constant B7 reads
    assert_eq!(reason("B3"), "function GAMMALN is not supported");
    assert_eq!(reason("B4"), "INDIRECT or OFFSET reference");
    assert_eq!(reason("B5"), "INDIRECT or OFFSET reference");
    assert_eq!(reason("B6"), "text not yet supported");
    assert_eq!(reason("B7"), "depends on refused cell Model!B2");
    assert_eq!(reason("B8"), "circular reference");
    assert_eq!(r["Model!B8"].2, ["Model!B8", "Model!B9"]);
    assert_eq!(r["Model!B10"].2, ["Model!B10"]);
    assert_eq!(reason("B11"), "array formula");
    assert_eq!(reason("B12"), "INDEX with row and column");
    assert_eq!(reason("B13"), "range outside an aggregate");
    assert_eq!(r["Model!B14"].0, Status::Approximated);
    assert_eq!(reason("B14"), "#N/A imported as NaN");
    assert_eq!(reason("B16"), "depends on refused cell Model!B3");
    assert_eq!(reason("B17"), "depends on refused cell Model!B9");
    assert_eq!(reason("B20"), "formula rejected by the 8ball engine");
    assert!(!r.contains_key("Model!B15") && !r.contains_key("Model!B19"));

    let r = reasons("refused_raw.xlsx");
    let reason = |c: &str| r[&format!("Model!{c}")].1.as_str();
    assert_eq!(reason("B2"), "reference to another workbook");
    assert_eq!(reason("B3"), "reference to a missing sheet");
    for c in ["D2", "D3", "D4"] {
        assert_eq!(reason(c), "data table");
    }
}

#[test]
fn names_are_one_per_cell_and_never_collide() {
    let path = fixture("names.xlsx");
    let everything: Vec<CellRef> = formula_cells(&path).into_iter().map(|(c, _)| c).collect();
    let (model, report) = import(&path, &options(&everything)).unwrap();
    let mut seen = HashSet::new();
    for (cell, name) in &report.names {
        assert!(name.len() <= 40, "{cell}: {name}");
        assert!(
            eightball_model::validate::is_valid_identifier(name),
            "{cell}: {name}"
        );
        assert!(seen.insert(name.to_lowercase()), "{name} names two cells");
    }
    let name = |c: &str| report.names[c].as_str();
    // Labels equal after truncation to 40 characters get the cell suffix; a label that slugs to
    // one of those suffixed names still gets a name of its own.
    assert_eq!(
        name("Valuation!B3"),
        "present_value_of_free_cash_flow_to_t_b3"
    );
    assert_ne!(name("Valuation!B5"), name("Valuation!B3"));
    assert_eq!(name("Valuation!C11"), "fcff_c11"); // a year row shares its label
    assert_eq!(name("Valuation!B6"), "ab12_"); // a label that looks like a cell
    assert_eq!(name("Valuation!B7"), "n_2019_revenue");
    assert_eq!(name("Valuation!B8"), "true_");
    assert_eq!(name("Valuation!B9"), "valuation_b9"); // no label
    assert_eq!(name("Valuation!G1"), "tax_rate"); // defined name
    assert_eq!(name("Other!B1"), "other_discount_rate"); // other sheet: prefixed
    assert_eq!(name("Valuation!B1"), "discount_rate");
    // The grid maps the outputs' sheet only.
    let grid = model.grid.unwrap();
    assert_eq!(grid.sheet, "Valuation");
    assert_eq!(grid.cells["B3"], name("Valuation!B3"));
    assert!(!grid.cells.values().any(|n| n == "other_discount_rate"));
}

#[test]
fn ods_and_xls_import_like_xlsx() {
    let reference = import(&fixture("cross_sheet.xlsx"), &ImportOptions::default()).unwrap();
    for name in ["cross_sheet.ods", "cross_sheet.xls"] {
        let (model, report) = import(&fixture(name), &ImportOptions::default()).unwrap();
        assert_eq!(model.formulas, reference.0.formulas, "{name}");
        assert_eq!(model.inputs, reference.0.inputs, "{name}");
        assert_eq!(report.names, reference.1.names, "{name}");
    }
}

#[test]
fn default_outputs_are_the_unread_formula_cells_of_the_first_sheet() {
    let (model, report) = import(&fixture("cross_sheet.xlsx"), &ImportOptions::default()).unwrap();
    let outputs: Vec<&str> = model.outputs.keys().map(String::as_str).collect();
    assert_eq!(outputs, ["profit", "present_value", "indexed_revenue"]);
    // Precedents on other sheets are imported with prefixed names and listed in the report.
    assert_eq!(report.names["Calc Sheet!B1"], "calc_sheet_revenue");
    assert_eq!(report.names["Inputs!B3"], "discount_rate");
    assert_eq!(report.summary.converted, 6);

    let mut o = ImportOptions::default();
    o.sheet = Some("Calc Sheet".into());
    let (model, _) = import(&fixture("cross_sheet.xlsx"), &o).unwrap();
    assert_eq!(model.outputs.keys().collect::<Vec<_>>(), ["margin"]);
    assert_eq!(model.grid.unwrap().sheet, "Calc Sheet");
}

// ---------------------------------------------------------------- template round trip

/// Cells of the template nodes the rebuilt workbooks hold off the template's grid
/// (`EXTRA_CELLS` in spike/measure.py).
fn template_cells(template: &str, model: &Model) -> HashMap<String, String> {
    let mut cells: HashMap<String, String> = model
        .grid
        .as_ref()
        .unwrap()
        .cells
        .iter()
        .map(|(cell, node)| (node.clone(), cell.clone()))
        .collect();
    let extra: &[(&str, &str)] = match template {
        "futura-apartments" => &[("revenue", "C6")],
        _ => &[("cure_threshold", "C12"), ("nearsighted_now", "C14")],
    };
    for (n, c) in extra {
        cells.insert((*n).into(), (*c).into());
    }
    cells
}

/// Replace whole identifiers `from` → `to` in an expression.
fn rename_in(expr: &str, from: &str, to: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if word.eq_ignore_ascii_case(from) {
            out.push_str(to);
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in expr.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// Stand-in for e15s07: turn the input imported from `cell` into the template's assumption,
/// under the template's name (sampling streams are keyed by name).
fn mark_uncertain(model: &mut Model, imported: &str, name: &str, a: eightball_model::Assumption) {
    model
        .inputs
        .shift_remove(imported)
        .expect("cell imported as an input");
    for e in model.formulas.values_mut() {
        *e = rename_in(e, imported, name);
    }
    for n in model.grid.as_mut().unwrap().cells.values_mut() {
        if n == imported {
            *n = name.into();
        }
    }
    model.assumptions.insert(name.into(), a);
}

#[test]
fn tutorials_reproduce_the_template_outputs_sha256() {
    for template in ["futura-apartments", "vision-research"] {
        let t = io::load(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../templates/{template}.8ball.yaml")),
        )
        .unwrap();
        let cells = template_cells(template, &t);
        let sheet = &t.grid.as_ref().unwrap().sheet;
        let outputs: Vec<CellRef> = t
            .outputs
            .keys()
            .map(|o| format!("{sheet}!{}", cells[o]).parse().unwrap())
            .collect();
        let (mut model, report) = import(
            &spike_fixture(&format!("{template}.xlsx")),
            &options(&outputs),
        )
        .unwrap();
        assert!(report.cells.is_empty(), "{template}: {:?}", report.cells);
        let imported = |node: &str| report.names[&format!("{sheet}!{}", cells[node])].clone();
        for (name, a) in &t.assumptions {
            let mut a = a.clone();
            // A distribution parameter naming another template node names that cell's node;
            // a cell no formula reads (patients_tested) comes in as an input.
            let mut dist = serde_json::to_value(&a.dist).unwrap();
            for v in dist.as_object_mut().unwrap().values_mut() {
                if let Some(other) = v.as_str().filter(|s| cells.contains_key(*s)) {
                    let key = format!("{sheet}!{}", cells[other]);
                    let node = report.names.get(&key).cloned().unwrap_or_else(|| {
                        model.inputs.insert(other.into(), t.inputs[other].clone());
                        other.to_string()
                    });
                    *v = node.into();
                }
            }
            a.dist = serde_json::from_value(dist).unwrap();
            mark_uncertain(&mut model, &imported(name), name, a);
        }
        model.settings = t.settings.clone();
        assert_valid(&model);
        let opts = RunOptions {
            seed: Some(1),
            ..Default::default()
        };
        let expected = run(&t, &opts).unwrap().receipt.outputs_sha256;
        let got = run(&model, &opts).unwrap().receipt.outputs_sha256;
        for (output, sha) in &expected {
            assert_eq!(&got[&imported(output)], sha, "{template} {output}");
        }
    }
}
