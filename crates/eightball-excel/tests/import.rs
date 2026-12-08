//! Acceptance tests for the Excel importer (e15s01–e15s05, e15s07): the rebuilt Crystal Ball tutorials
//! reproduce their templates' results, synthetic workbooks reproduce LibreOffice's cached values,
//! and every formula cell is either converted or reported.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use calamine::{Data, Reader, open_workbook_auto};
use eightball_excel::{CellRef, ImportOptions, ImportReport, Status, Uncertain, import};
use eightball_model::{InputValue, Model, Severity, TableCell, io, validate};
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
    "text.xlsx",
    "text_functions.xlsx",
    "text_lookups.xlsx",
    "xlookup.xlsx",
    "lookups.xlsx",
    "shared.xlsx",
    "conditional.xlsx",
    "match_index.xlsx",
    "dates.xlsx",
    "dates1904.xlsx",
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
    run_outputs(model).0
}

/// Deterministic run: the numeric outputs' values and the text outputs' texts (an error is
/// neither).
fn run_outputs(model: &Model) -> (HashMap<String, f64>, HashMap<String, String>) {
    let r = run(
        model,
        &RunOptions {
            trials: Some(1),
            seed: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let texts = r
        .outputs
        .iter()
        .filter_map(|o| {
            Some((
                o.name.clone(),
                o.text.as_ref()?.categories.first()?.value.clone(),
            ))
        })
        .collect();
    let values = r
        .outputs
        .iter()
        .filter(|o| o.text.is_none())
        .map(|o| (o.name.clone(), o.values[0]))
        .collect();
    (values, texts)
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
        // Refusals are pinned per fixture so a translation change cannot silently refuse more.
        let expected_refused = match *name {
            "refused.xlsx" => 12,
            "match_index.xlsx" => 3,
            "text.xlsx" => 1,
            "text_functions.xlsx" => 7,
            "text_lookups.xlsx" => 4,
            "xlookup.xlsx" => 3,
            "lookups.xlsx" => 4,
            "conditional.xlsx" => 7,
            "dates1904.xlsx" => 14,
            _ => 0,
        };
        assert_eq!(
            report.summary.refused, expected_refused,
            "{name}: {:?}",
            report.cells
        );
        let (values, texts) = run_outputs(&model);
        let mut compared = 0;
        let mut skipped = Vec::new();
        for (cell, cached) in &cells {
            let Some(node) = report.names.get(&cell.to_string()) else {
                continue; // refused
            };
            if let (Data::String(want), Some(got)) = (cached, texts.get(node)) {
                assert_eq!(got, want, "{name} {cell} ({node})");
                compared += 1;
                continue;
            }
            let expected = match cached {
                Data::Float(v) => *v,
                Data::Int(v) => *v as f64,
                Data::Bool(b) => f64::from(u8::from(*b)),
                Data::DateTime(d) => d.as_f64(),
                // Imported cells showing text show display text, imported as 0.
                Data::String(_) => 0.0,
                other => {
                    skipped.push(format!("{cell} {other:?}"));
                    continue;
                }
            };
            let got = values[node];
            let tolerance = 1e-12 * expected.abs().max(1e-300);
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
        .chain(&["refused_raw.xlsx", "cycles.xlsx"])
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
    assert!(!r.contains_key("Model!B2")); // the text constant B7 reads: a text input (e34)
    assert_eq!(reason("B3"), "function GAMMALN is not supported");
    assert_eq!(reason("B4"), "INDIRECT or OFFSET reference");
    assert_eq!(reason("B5"), "INDIRECT or OFFSET reference");
    assert!(!r.contains_key("Model!B6")); // a text-valued formula: a text node (e34)
    assert_eq!(reason("B7"), "text used as a number"); // text * 2
    assert_eq!(reason("B8"), "circular reference");
    assert_eq!(r["Model!B8"].2, ["Model!B8", "Model!B9"]);
    assert_eq!(r["Model!B10"].2, ["Model!B10"]);
    assert_eq!(reason("B11"), "array formula");
    assert!(!r.contains_key("Model!B12")); // INDEX with a constant row and column: the cell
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
    // #REF! has its own reason, as a literal and as a lookup table.
    assert_eq!(reason("B5"), "#REF! (reference to deleted cells)");
    assert_eq!(reason("B6"), "#REF! (reference to deleted cells)");
    assert_eq!(reason("B7"), "depends on refused cell Model!B5");
}

#[test]
fn ref_as_missing_imports_ref_as_nan() {
    let mut o = ImportOptions::default();
    o.ref_as_missing = true;
    let (model, report) = import(&fixture("refused_raw.xlsx"), &o).unwrap();
    let r: HashMap<&str, (Status, String)> = report
        .cells
        .iter()
        .map(|e| (e.cell.as_str(), (e.status, e.reason.to_string())))
        .collect();
    let missing = (Status::Approximated, "#REF! treated as missing".to_string());
    assert_eq!(r["Model!B5"], missing); // =#REF!
    assert_eq!(r["Model!B6"], missing); // =VLOOKUP(B1,#REF!,2)
    assert!(!r.contains_key("Model!B7")); // =B5+1 converts
    assert_eq!(model.formulas[&report.names["Model!B6"]], "(0/0)");
    let values = evaluate(&model);
    for c in ["Model!B6", "Model!B7"] {
        assert!(values[&report.names[c]].is_nan(), "{c}");
    }
    // Other refusals are unchanged.
    assert_eq!(r["Model!B2"].1, "reference to another workbook");
}

/// Status and reason of every reported cell, importing every formula cell of `name`.
fn report_of(name: &str) -> (Model, ImportReport, HashMap<String, (Status, String)>) {
    let path = fixture(name);
    let everything: Vec<CellRef> = formula_cells(&path).into_iter().map(|(c, _)| c).collect();
    let (model, report) = import(&path, &options(&everything)).unwrap();
    let r = report
        .cells
        .iter()
        .map(|e| (e.cell.clone(), (e.status, e.reason.to_string())))
        .collect();
    (model, report, r)
}

#[test]
fn text_switches_fold_and_display_text_imports_as_zero() {
    let (model, report, r) = report_of("text.xlsx");
    let is = |c: &str, status: Status, reason: &str| {
        assert_eq!(
            r[&format!("Model!{c}")],
            (status, reason.to_string()),
            "{c}"
        );
    };
    let leases = "text switch Model!B1 (\"Yes\") folded to boolean input \
                  do_you_have_operating_leases_is_yes";
    is("B5", Status::Folded, leases);
    is("B7", Status::Folded, leases); // literal on the left, other case
    is(
        "B6",
        Status::Folded,
        "text switch Model!B2 (\"no\") folded to boolean input capitalize_r_d_is_no",
    );
    is(
        "B8",
        Status::Folded,
        "text switch Model!B16 (\"\") folded to boolean input override_is_blank",
    );
    is(
        "B15",
        Status::Folded,
        "text switch Model!B1 (\"Yes\") folded to boolean input \
         do_you_have_operating_leases_is_0",
    );
    let input = |n: &str| model.inputs[n].clone();
    assert_eq!(
        input("do_you_have_operating_leases_is_yes"),
        InputValue::Bool(true)
    );
    assert_eq!(input("capitalize_r_d_is_no"), InputValue::Bool(true));
    assert_eq!(input("override_is_blank"), InputValue::Bool(true));
    assert_eq!(
        input("do_you_have_operating_leases_is_0"),
        InputValue::Bool(false)
    );
    assert_eq!(
        model.formulas["r_d_share"],
        "IF(NOT(capitalize_r_d_is_no), base * 0.1, 0)"
    );
    // The switch cells are not inputs themselves.
    assert!(!report.names.contains_key("Model!B1") && !report.names.contains_key("Model!B2"));

    for c in ["D21", "H21", "D22", "H22"] {
        is(c, Status::Approximated, "display text treated as 0");
    }
    assert_eq!(
        model.formulas["cash_flow_h21"],
        "IF(year_h20 > horizon, 0, year_h20 * 100)"
    );
    // Text formulas are text nodes (e34): a label copy, a text IF, a comparison of its text.
    for c in ["B10", "B11", "B13", "B14"] {
        assert!(!r.contains_key(&format!("Model!{c}")), "{c} converted");
    }
    assert_eq!(
        model.formulas["size"],
        "IF(base > 500, \"Large\", \"Small\")"
    );
    assert_eq!(model.inputs["model_a4"], InputValue::Text("Base".into()));
    // Text in arithmetic: Excel's #VALUE!, refused.
    is("B12", Status::Refused, "text used as a number");
    let s = &report.summary;
    assert_eq!(
        (
            s.converted,
            s.approximated,
            s.folded,
            s.presentation,
            s.refused
        ),
        (7, 10, 5, 0, 1)
    );
}

#[test]
fn text_lookups_return_text_and_plain_decimal_text_reads_as_a_number() {
    let (model, report, r) = report_of("text_lookups.xlsx");
    let reason = |c: &str| r.get(&format!("Model!{c}")).map(|(_, why)| why.as_str());
    // B1–B7 and B11–B15 convert (their values: synthetic_workbooks_reproduce_their_cached_values).
    for row in (1..=7).chain(11..=15) {
        assert_eq!(reason(&format!("B{row}")), None, "B{row}");
    }
    let text = |t: &str| vec![TableCell::Text { text: t.into() }];
    let InputValue::RefTable(labels) = &model.inputs[&report.names["Model!D1:D4"]] else {
        panic!("not a table with text cells")
    };
    assert_eq!(labels[..2], [text("Q1 2023"), text("Q2 2023")]);
    let f = |c: &str| model.formulas[&report.names[c]].as_str();
    assert_eq!(f("Model!B3"), "VALUE(MID(label_b2, 2, 1))");
    assert_eq!(f("Model!B4"), "VALUE(RIGHT(label_b2, 4)) - 2000");
    assert_eq!(f("Model!B5"), "MATCH(label_b2, quarter_number_2, 0)");
    assert_eq!(reason("B8"), Some("text used as a number")); // "Q3" is not a number
    assert_eq!(reason("B9"), Some("locale-dependent VALUE")); // "3 " has a space
    assert_eq!(reason("B10"), Some("text lookup key")); // approximate match on text
    // IF(X="-", 0, X): the guard keeps "-" from VALUE.
    let x = &report.names["Model!B11"];
    assert_eq!(f("Model!B13"), format!("IF({x} = \"-\", 0, VALUE({x}))"));
    assert_eq!(reason("B16"), Some("text used as a number")); // "-" reaches + 1
    // IF(X="-", "-", X*2) with X the constant "-" (directly, or through =J1): folded.
    for c in ["B17", "B18"] {
        assert_eq!(
            r[&format!("Model!{c}")],
            (
                Status::Folded,
                "unreachable branch folded: Model!J1 is the constant text \"-\"".to_string()
            ),
            "{c}"
        );
    }
    assert_eq!(f("Model!B17"), "\"-\"");
}

#[test]
fn an_unreachable_branch_of_a_marked_cell_is_refused() {
    let path = fixture("text_lookups.xlsx");
    // B11 (=J1) reads J1, so J1 can be marked.
    let mut o = options(&["Model!B17".parse().unwrap(), "Model!B11".parse().unwrap()]);
    o.uncertain = vec![
        "Model!J1=dash:{type: uniform, min: 0, max: 1}"
            .parse()
            .unwrap(),
    ];
    let (_, report) = import(&path, &o).unwrap();
    // Not imported: refused, and then presentation as a text cell nothing imported reads.
    assert!(!report.names.contains_key("Model!B17"));
    let e = report.cells.iter().find(|e| e.cell == "Model!B17").unwrap();
    assert_eq!(e.status, Status::Presentation, "{e:?}");
}

#[test]
fn text_functions_convert_and_uncertain_text_is_refused() {
    let (model, _, r) = report_of("text_functions.xlsx");
    let reason = |c: &str| r.get(&format!("Model!{c}")).map(|(_, why)| why.as_str());
    // B10–B26 convert (their values: synthetic_workbooks_reproduce_their_cached_values).
    for row in 10..=26 {
        assert_eq!(reason(&format!("B{row}")), None, "B{row}");
    }
    assert_eq!(model.formulas["lower_and_blank"], "LOWER(\"ABC\") & \"\"");
    let outside = Some("number to text outside the exact range");
    assert_eq!(reason("B27"), outside); // 1e16
    assert_eq!(reason("B28"), outside); // 0.0001
    assert_eq!(reason("B29"), outside); // a formula's number
    assert_eq!(reason("B30"), Some("locale-dependent VALUE")); // "$1,200"
    // VALUE of RIGHT(constant): every value it can take is a plain decimal (e34s05).
    assert_eq!(reason("B31"), None);
    assert_eq!(reason("B36"), None); // VALUE of RIGHT of a constant: known at import
}

#[test]
fn a_number_written_as_text_is_refused_when_marked_uncertain() {
    let path = fixture("text_functions.xlsx");
    // B35 = LEN(B19), B19 = "Total "&B2; B22 reads B2 as a number.
    let mut o = options(&["Model!B35".parse().unwrap(), "Model!B22".parse().unwrap()]);
    o.uncertain = vec![
        "Model!B2=amount:{type: uniform, min: 1000, max: 2000}"
            .parse()
            .unwrap(),
    ];
    let (_, report) = import(&path, &o).unwrap();
    let e = report.cells.iter().find(|e| e.cell == "Model!B19").unwrap();
    assert_eq!(
        e.reason.to_string(),
        "number to text outside the exact range"
    );
}

#[test]
fn xlookup_imports_as_index_match() {
    let (model, report, r) = report_of("xlookup.xlsx");
    let reason = |c: &str| r.get(&format!("Model!{c}")).map(|(_, why)| why.as_str());
    for c in ["B2", "B4", "B5", "B6", "B7"] {
        assert_eq!(reason(c), None, "{c}");
    }
    assert!(
        reason("B3")
            .unwrap()
            .starts_with("lookup of constant text key")
    ); // folded
    let per_trial = &model.formulas[&report.names["Model!B4"]];
    assert!(per_trial.starts_with("IFNA(CHOOSE(MATCH("), "{per_trial}");
    let unsupported = Some("function XLOOKUP is not supported");
    assert_eq!(reason("B8"), unsupported); // match mode -1
    assert_eq!(reason("B9"), Some("text lookup key")); // Excel's XLOOKUP has no wildcards here
    assert_eq!(reason("B10"), unsupported); // ranges of different sizes
}

#[test]
fn lookup_tables_become_table_inputs() {
    let (model, report, r) = report_of("lookups.xlsx");
    let is = |c: &str, status: Status, reason: &str| {
        assert_eq!(
            r[&format!("Model!{c}")],
            (status, reason.to_string()),
            "{c}"
        );
    };
    let f = |n: &str| model.formulas[n].as_str();
    // One table input per range, named from its defined name, its label or its address.
    let tables: Vec<&str> = model
        .inputs
        .iter()
        .filter(|(_, v)| matches!(v, InputValue::Table(_)))
        .map(|(n, _)| n.as_str())
        .collect();
    assert_eq!(
        tables,
        ["discount_by_size", "tables_e10_f13", "tables_h20_l21"]
    );
    assert_eq!(report.names["Tables!A2:C6"], "spread_table");
    // The text rating column, which B17 returns, holds text cells (e34s05).
    let rating = |k: f64, v: f64, t: &str| {
        vec![
            TableCell::Number(k),
            TableCell::Number(v),
            TableCell::Text { text: t.into() },
        ]
    };
    assert_eq!(
        model.inputs["spread_table"],
        InputValue::RefTable(vec![
            rating(0.0, 0.1, "D"),
            rating(1.5, 0.05, "B"),
            rating(3.0, 0.03, "BBB"),
            rating(5.0, 0.02, "A"),
            rating(8.5, 0.01, "AAA"),
        ])
    );
    assert_eq!(f("rating"), "VLOOKUP(coverage, spread_table, 3)");
    assert_eq!(f("spread"), "VLOOKUP(coverage, spread_table, 2)");
    assert_eq!(f("spread_exact"), "VLOOKUP(5, spread_table, 2, FALSE)");
    assert_eq!(
        f("spread_empty_fourth"),
        "VLOOKUP(exact_key, spread_table, 2, FALSE)"
    );
    assert_eq!(f("growth"), "HLOOKUP(year, tables_h20_l21, 2)");
    assert_eq!(
        f("doubled_coverage_spread"),
        "VLOOKUP(coverage * 2, spread_table, 2)"
    );
    for c in ["B6", "B7", "B8", "B9", "B10", "B18", "B20", "B22"] {
        assert!(!r.contains_key(&format!("Model!{c}")), "{c} is converted");
    }

    // Constant text keys fold to the cell they find (an input holding the found value).
    is(
        "B11",
        Status::Folded,
        "lookup of constant text key \"france\" folded to Tables!R3",
    );
    is(
        "B12",
        Status::Folded,
        "lookup of constant text key \"Japan\" folded to Tables!S4",
    );
    assert_eq!(f("equity_risk_premium"), "tables_france");
    assert_eq!(model.inputs["tables_france"], InputValue::Number(0.06));
    is("B19", Status::Refused, "text lookup key"); // the key is a formula's text
    // Approximate match of a text key the table lacks folds to the last key below it (the
    // values are checked against LibreOffice's above); below the first key it is #N/A.
    for (c, key, found) in [
        ("B26", "Germany", "Tables!R3"),
        ("B28", "zambia", "Tables!S5"),
        ("B29", "United States of America", "Tables!V10"),
        ("B30", "NEWCASTLE", "Tables!V7"),
        ("B31", "Oil/Gas (Refining)", "Tables!V8"),
        ("B32", "Guinea-Conakry", "Tables!V5"),
        ("B33", "Zone B", "Tables!V12"),
        ("B35", "Banks", "Tables!V2"),
        ("B36", "Echo", "Tables!I25"),
    ] {
        is(
            c,
            Status::Folded,
            &format!("lookup of constant text key {key:?} folded to {found}"),
        );
    }
    is("B27", Status::Approximated, "#N/A imported as NaN");
    // A space against a hyphen: LibreOffice finds Guinea, Excel ignores the hyphen.
    is("B37", Status::Refused, "text lookup key order not certain");
    is("B21", Status::Approximated, "#N/A imported as NaN"); // blank key on a text table

    is(
        "B13",
        Status::Approximated,
        "approximate match on an unsorted table imported as exact match (equals the workbook value)",
    );
    assert_eq!(
        f("unsorted_agrees"),
        "VLOOKUP(exact_key, tables_e10_f13, 2, FALSE)"
    );
    is(
        "B14",
        Status::Refused,
        "lookup table not sorted for approximate match",
    );
    is(
        "B15",
        Status::Refused,
        "lookup table not sorted for approximate match",
    );
    // Tables with formula cells: those a lookup can read become node references.
    let ref_tables: Vec<(&str, &InputValue)> = model
        .inputs
        .iter()
        .filter(|(n, v)| matches!(v, InputValue::RefTable(_)) && *n != "spread_table")
        .map(|(n, v)| (n.as_str(), v))
        .collect();
    let n = |s: &str| TableCell::Node(s.into());
    let x = TableCell::Number;
    assert_eq!(
        ref_tables,
        [
            (
                "tables_d",
                &InputValue::RefTable(vec![
                    vec![x(1.0), n("tables_d_o2")],
                    vec![x(2.0), n("tables_b_o3")],
                    vec![x(3.0), n("tables_bbb_o4")],
                ])
            ),
            // Formula keys; the text formula column no lookup returns holds 0.
            (
                "tables_h30_j32",
                &InputValue::RefTable(vec![
                    vec![n("tables_h30"), x(200.0), x(0.0)],
                    vec![n("tables_h31"), x(300.0), x(0.0)],
                    vec![n("tables_h32"), x(400.0), x(0.0)],
                ])
            ),
        ]
    );
    assert_eq!(f("formula_table"), "VLOOKUP(2, tables_d, 2)");
    assert_eq!(
        f("formula_keys_exact"),
        "VLOOKUP(exact_key + 4, tables_h30_j32, 2, FALSE)"
    );
    assert_eq!(
        f("formula_column_across"),
        "HLOOKUP(10, tables_d, 3, FALSE)"
    );
    for c in ["B16", "B17", "B23", "B24", "B25"] {
        assert!(!r.contains_key(&format!("Model!{c}")), "{c} is converted");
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
fn shared_formula_children_read_from_their_master_cell() {
    let path = fixture("shared.xlsx");
    // calamine 0.39 expands D2 (master D1, `ref="C1:D4"`) from C1, one column off.
    let mut wb = open_workbook_auto(&path).unwrap();
    let calamine = wb.worksheet_formula("Model").unwrap();
    assert!(calamine.get_value((1, 3)).unwrap().starts_with("C2*2"));

    let formulas: HashMap<String, String> = eightball_excel::formula_cells(&path)
        .unwrap()
        .into_iter()
        .map(|c| (c.cell.to_string(), c.formula))
        .collect();
    for (cell, want) in [
        ("Model!D1", "=B1*2+$A$1+B$1+'Data sheet'!B1+SUM($A1:B1)"),
        ("Model!C2", "=A2*2+$A$1+A$1+'Data sheet'!A2+SUM($A2:A2)"),
        ("Model!D4", "=B4*2+$A$1+B$1+'Data sheet'!B4+SUM($A4:B4)"),
        ("Model!H3", "=D3+1"),
        ("Model!G6", "=D1*10+$B1"),
        ("Model!E7", "=B2*10+$B2"),
    ] {
        assert_eq!(formulas[cell], want, "{cell}");
    }
    // Values: `synthetic_workbooks_reproduce_their_cached_values` (every child converts).
    let everything: Vec<CellRef> = formula_cells(&path).into_iter().map(|(c, _)| c).collect();
    let (model, report) = import(&path, &options(&everything)).unwrap();
    assert_eq!(report.summary.converted, 18, "{:?}", report.cells);
    // `SUM($A1:B1)` reads its range as one table input, mapped to the range (e33).
    let range = &report.names["Model!A1:B1"];
    assert!(
        model.formulas[&report.names["Model!D1"]].ends_with(&format!("SUM({range})")),
        "{}",
        model.formulas[&report.names["Model!D1"]]
    );
    let cell = |c: &str| TableCell::Node(report.names[c].clone());
    assert_eq!(
        model.inputs[range],
        InputValue::RefTable(vec![vec![cell("Model!A1"), cell("Model!B1")]])
    );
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

#[test]
fn formula_cells_flag_the_default_outputs() {
    let cells = eightball_excel::formula_cells(&fixture("cross_sheet.xlsx")).unwrap();
    // Every formula cell, in sheet order, as the import sees it.
    assert_eq!(
        cells.len(),
        formula_cells(&fixture("cross_sheet.xlsx")).len()
    );
    let defaults: Vec<String> = cells
        .iter()
        .filter(|c| c.default_output)
        .map(|c| c.cell.to_string())
        .collect();
    let (model, report) = import(&fixture("cross_sheet.xlsx"), &ImportOptions::default()).unwrap();
    let imported: Vec<&String> = model
        .outputs
        .keys()
        .map(|n| report.names.iter().find(|(_, v)| *v == n).unwrap().0)
        .collect();
    assert_eq!(defaults.iter().collect::<Vec<_>>(), imported);
    assert!(cells.iter().all(|c| c.formula.starts_with('=')));
    let e = eightball_excel::formula_cells(Path::new("missing.xlsx")).unwrap_err();
    assert!(e.to_string().starts_with("cannot read missing.xlsx"), "{e}");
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
        // The template's assumptions marked on their cells, under the template's names (sampling
        // streams are keyed by name); a parameter naming another template node names its cell.
        let mut opts = options(&outputs);
        for (name, a) in &t.assumptions {
            let mut dist = serde_json::to_value(a.dist.as_ref().unwrap()).unwrap();
            for v in dist.as_object_mut().unwrap().values_mut() {
                if let Some(other) = v.as_str().filter(|s| cells.contains_key(*s)) {
                    *v = format!("{sheet}!{}", cells[other]).into();
                }
            }
            opts.uncertain.push(Uncertain {
                cell: format!("{sheet}!{}", cells[name]).parse().unwrap(),
                name: name.clone(),
                dist: serde_json::from_value(dist).unwrap(),
                truncate: a.truncate.clone(),
            });
        }
        let (mut model, report) =
            import(&spike_fixture(&format!("{template}.xlsx")), &opts).unwrap();
        assert!(report.cells.is_empty(), "{template}: {:?}", report.cells);
        let imported = |node: &str| report.names[&format!("{sheet}!{}", cells[node])].clone();
        assert_eq!(
            model.assumptions.keys().collect::<Vec<_>>(),
            t.assumptions.keys().collect::<Vec<_>>()
        );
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

#[test]
fn iterated_cycles_import_and_reach_the_fixed_point() {
    let path = fixture("cycles.xlsx");
    let cells = formula_cells(&path);
    let everything: Vec<CellRef> = cells.iter().map(|(c, _)| c.clone()).collect();
    let mut o = options(&everything);
    o.iterate = true;
    let (model, report) = import(&path, &o).unwrap();
    assert_valid(&model);
    check_report(&path, &report, &cells, false);
    // The workbook's calcPr: iterateCount 200, iterateDelta 1e-6.
    let it = model.settings.iteration.clone().unwrap();
    assert_eq!((it.max_iterations, it.max_change), (200, 1e-6));
    let entry = |c: &str| {
        let c = format!("Model!{c}");
        report.cells.iter().find(|e| e.cell == c)
    };
    let loop_cells = ["B4", "B5", "B6", "B7", "B8"];
    for c in loop_cells {
        let e = entry(c).unwrap_or_else(|| panic!("{c} not reported"));
        assert_eq!(
            (e.status, e.reason.to_string()),
            (Status::Approximated, "iterated to tolerance".into())
        );
        assert_eq!(e.cycle, loop_cells.map(|m| format!("Model!{m}")));
    }
    assert_eq!(entry("B11").unwrap().cycle, ["Model!B11"]);
    for c in ["B9", "B10", "B12"] {
        assert!(entry(c).is_none(), "{c} is converted");
    }

    // Iteration starts from the workbook's cached values (zeros are left out).
    let cached = |c: &str| match &cells.iter().find(|(r, _)| r.to_string() == c).unwrap().1 {
        Data::Float(x) => *x,
        Data::Int(x) => *x as f64,
        other => panic!("{c}: {other:?}"),
    };
    let node = |c: &str| report.names[c].clone();
    let mut want: Vec<(String, f64)> = loop_cells
        .iter()
        .map(|c| format!("Model!{c}"))
        .chain(["Model!B11".to_string()])
        .map(|c| (node(&c), cached(&c)))
        .filter(|(_, v)| *v != 0.0)
        .collect();
    want.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(it.initial.into_iter().collect::<Vec<_>>(), want);

    // LibreOffice's headless recalculation does not settle the five-cell loop (its cached debt,
    // 450, is not 0.4 × its cached value, 861.19), so the loop is checked against the fixed
    // point worked out by hand. Value V = 1125 − 8.375 × interest, interest = 0.4 × r × V, and the
    // cost of debt r = 0.04 + the spread of the coverage band. Two bands are consistent: 5–8.5
    // (r = 0.055, coverage 5.74), where iterating up from 0 settles, and 3–5 (r = 0.07, coverage
    // 4.70), where iterating from the cached values settles: the start matters.
    let values = evaluate(&model);
    let at = |c: &str| values[&report.names[&format!("Model!{c}")]];
    let r = 0.07;
    let v = 1125.0 / (1.0 + 8.375 * 0.4 * r);
    let expected = [
        ("B4", v),
        ("B5", 0.4 * v),
        ("B6", 0.4 * r * v),
        ("B7", 120.0 / (0.4 * r * v)),
        ("B8", r),
        ("B10", 0.6 * v),
        ("B12", r * 0.75),
        ("B9", 0.0), // blank column of the spread table, past the sheet's used range
    ];
    for (c, want) in expected {
        let got = at(c);
        assert!(
            (got - want).abs() <= it.max_change * want.abs().max(1.0),
            "{c}: 8ball {got}, fixed point {want}"
        );
    }
    // The self-reference: LibreOffice's cached value, to the iteration tolerance.
    let cached = cells
        .iter()
        .find(|(c, _)| c.to_string() == "Model!B11")
        .map(|(_, v)| match v {
            Data::Float(x) => *x,
            other => panic!("{other:?}"),
        })
        .unwrap();
    assert!(
        (at("B11") - cached).abs() <= it.max_change,
        "{} {cached}",
        at("B11")
    );

    // Without `iterate` the loop is refused.
    let (model, report) = import(&path, &options(&everything)).unwrap();
    assert!(model.settings.iteration.is_none());
    let b4 = report.cells.iter().find(|e| e.cell == "Model!B4").unwrap();
    assert_eq!(b4.reason.to_string(), "circular reference");
}

#[test]
fn conditional_aggregates_fold_or_compare_per_trial() {
    let (model, _, r) = report_of("conditional.xlsx");
    let cell = |c: &str| r.get(&format!("Model!{c}")).cloned();
    // Text criteria on constant cells fold, reported folded.
    assert_eq!(
        cell("B4"),
        Some((Status::Folded, "text criterion \"North\" folded".into()))
    );
    for c in [
        "B5", "B6", "B7", "B8", "B9", "B10", "B11", "B12", "B13", "B14", "B21", "B25",
    ] {
        assert_eq!(cell(c).map(|x| x.0), Some(Status::Folded), "{c}");
    }
    // Numeric criteria are exact: folded at import or compared per trial.
    for c in [
        "B15", "B16", "B17", "B18", "B19", "B20", "B22", "B23", "B24", "B26", "B27", "B28",
    ] {
        assert_eq!(cell(c), None, "{c} is converted");
    }
    for (c, reason) in [
        ("B30", "criteria match not certain"),
        ("B31", "criteria ranges of different sizes"),
        ("B32", "criteria match not certain"),
        ("B33", "criteria match not certain"),
        ("B34", "criteria match not certain"),
        ("B35", "criteria match not certain"),
        ("B36", "criteria match not certain"),
    ] {
        assert_eq!(cell(c), Some((Status::Refused, reason.into())), "{c}");
    }
    let f = |name: &str| model.formulas[name].as_str();
    // All criteria known: a sum of the selected cells, or a count (blank cells past the used
    // range included).
    // The selected cells are one shared range input (e33).
    assert_eq!(f("north_text_sum"), "SUM(data_year_cells)");
    assert_eq!(
        model.inputs["data_year_cells"],
        InputValue::RefTable(vec![vec![
            TableCell::Node("data_north_c2".into()),
            TableCell::Node("data_north_c7".into())
        ]])
    );
    assert_eq!(f("blanks_in_column"), "1048567");
    // Per trial: table inputs, blank and text criteria cells missing, a mask for known criteria.
    assert_eq!(
        f("north_not_cut"),
        "SUMIFS(data_north, data_north_keys, \"<>\" & cut_year, data_a2_a10_mask, 1)"
    );
    let InputValue::RefTable(rows) = &model.inputs["data_north_keys"] else {
        panic!("{:?}", model.inputs["data_north_keys"])
    };
    assert_eq!(rows[3][0], TableCell::Node("non_numeric_cell".into()));
    assert_eq!(model.formulas["non_numeric_cell"], "NA()");
    assert!(
        f("codes_not_cut").ends_with(" + 1048566)"),
        "{}",
        f("codes_not_cut")
    );
}

fn f_of<'a>(model: &'a Model, name: &str) -> &'a str {
    model.formulas[name].as_str()
}

#[test]
fn match_and_index_fold_or_look_up_per_trial() {
    let (model, _, r) = report_of("match_index.xlsx");
    let cell = |c: &str| r.get(&format!("Model!{c}")).cloned();
    assert_eq!(
        cell("B9"),
        Some((
            Status::Folded,
            "lookup of constant text key \"north\" folded to Data!A2".into()
        ))
    );
    for c in ["B10", "B12", "B13", "B23", "B24", "B25", "B35", "B36"] {
        assert_eq!(cell(c).map(|x| x.0), Some(Status::Folded), "{c}");
    }
    for c in ["B11", "B20", "B26"] {
        assert_eq!(
            cell(c),
            Some((Status::Approximated, "#N/A imported as NaN".into())),
            "{c}"
        );
    }
    for c in ["B21", "B22", "B32", "B33", "B34"] {
        assert_eq!(
            cell(c),
            Some((Status::Approximated, "display text treated as 0".into())),
            "{c}"
        );
    }
    assert_eq!(f_of(&model, "guarded"), "(display_source * 2) + 1");
    assert_eq!(f_of(&model, "empty_sum"), "IFERROR(0, 0)");
    for c in ["B14", "B15", "B16", "B17", "B18", "B19", "B31"] {
        assert_eq!(cell(c), None, "{c} is converted");
    }
    assert_eq!(cell("B28"), Some((Status::Refused, "text value".into())));
    assert_eq!(
        cell("B29"),
        Some((Status::Refused, "criteria match not certain".into()))
    );
    assert_eq!(
        cell("B30"),
        Some((Status::Refused, "unsupported construct".into()))
    );
    let f = |name: &str| model.formulas[name].as_str();
    assert_eq!(f("two_way_fold"), "data_east_d4");
    assert_eq!(f("text_position"), "2");
    assert!(
        f("row_by_constant").starts_with("INDEX("),
        "{}",
        f("row_by_constant")
    );
    assert!(
        f("approximate").starts_with("MATCH(approximate_code, "),
        "{}",
        f("approximate")
    );
}

#[test]
fn date_functions_import_and_refuse_the_1904_date_system() {
    let (model, _, r) = report_of("dates.xlsx");
    assert!(r.is_empty(), "{r:?}");
    assert_eq!(model.formulas["quarter"], "ROUNDUP(MONTH(end) / 3, 0)");
    let (model, _, r) = report_of("dates1904.xlsx");
    for c in [
        "B4", "B5", "B6", "B7", "B8", "B9", "B10", "B11", "B12", "B13", "B14", "B15", "B16",
    ] {
        assert_eq!(
            r.get(&format!("Model!{c}")),
            Some(&(Status::Refused, "1904 date system".into())),
            "{c}"
        );
    }
    assert_eq!(model.formulas["plain"], "months * 10");
}
