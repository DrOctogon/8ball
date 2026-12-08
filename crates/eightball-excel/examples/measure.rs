//! Imported share over a folder of workbooks (by hand on the e15 spike sample):
//! `cargo run -p eightball-excel --example measure -- DIR [--iterate] [--ref-as-missing]`
//! `cargo run -p eightball-excel --example measure -- DIR --functions`
//!
//! `--iterate` imports circular references for iteration and also runs each imported model
//! deterministically, counting imported cells whose value matches the workbook's cached number
//! (relative 1e-6, and 1e-3 for cells on iterated cycles) and listing the cycle cells that do not
//! (`SHOW=cells` lists every non-matching cell). `--ref-as-missing` imports `#REF!` as NaN.
//! Every formula cell is an output. A cell counts as imported when it is converted, approximated
//! or folded, and as handled when imported or presentation (the spike's "convertible", e15s00).
//! Report entries are grouped by their root reason (a cell that depends on a refused cell counts
//! under that cell's reason); `SHOW=phrase` also lists the entries whose reason contains it.
//! `--functions` imports nothing and prints, per function name in the formulas, the number of
//! formula cells that call it and whether 8ball has it (the spike's function histogram).
use std::collections::HashMap;

use calamine::{Data, Reader, open_workbook_auto};
use eightball_excel::{CellRef, ImportOptions, ImportReport, Reason, Status, import};
use eightball_model::Model;
use eightball_sim::{RunOptions, run};

/// Every formula cell of every sheet, so the share covers the whole workbook.
fn all_formula_cells(p: &std::path::Path) -> Vec<CellRef> {
    let mut wb = open_workbook_auto(p).unwrap();
    let mut out = vec![];
    for sheet in wb.sheet_names().to_vec() {
        let Ok(r) = wb.worksheet_formula(&sheet) else {
            continue;
        };
        let (r0, c0) = r.start().unwrap_or((0, 0));
        for (i, row) in r.rows().enumerate() {
            for (j, f) in row.iter().enumerate() {
                if !f.is_empty() {
                    out.push(CellRef {
                        sheet: sheet.clone(),
                        row: r0 + i as u32,
                        col: c0 + j as u32,
                    });
                }
            }
        }
    }
    out
}

/// Function names a formula calls (uppercase, without `_xlfn.`), outside text and quoted sheet
/// names.
fn functions(formula: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut quote, mut name) = (None, String::new());
    for c in formula.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c.is_ascii_alphanumeric() || c == '.' || c == '_' => name.push(c),
            None => {
                let n = name.to_ascii_uppercase();
                let n = n.trim_start_matches("_XLFN.").trim_start_matches("_XLWS.");
                if c == '(' && n.starts_with(|c: char| c.is_ascii_alphabetic()) {
                    out.push(n.to_string());
                }
                name.clear();
            }
        }
        if quote.is_some() {
            name.clear();
        }
    }
    out.sort();
    out.dedup();
    out
}

/// `--functions`: formula cells per function over every workbook of `paths`.
fn function_histogram(paths: &[std::path::PathBuf]) {
    let mut cells: HashMap<String, usize> = HashMap::new();
    for p in paths {
        let Ok(mut wb) = open_workbook_auto(p) else {
            continue;
        };
        for sheet in wb.sheet_names().to_vec() {
            let Ok(r) = wb.worksheet_formula(&sheet) else {
                continue;
            };
            for f in r.used_cells().map(|(_, _, f)| f).filter(|f| !f.is_empty()) {
                for name in functions(f) {
                    *cells.entry(name).or_default() += 1;
                }
            }
        }
    }
    let mut cells: Vec<_> = cells.into_iter().collect();
    cells.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    println!("{:<20} {:>9}  in 8ball", "function", "cells");
    for (name, n) in cells {
        let yes = eightball_formula::Func::from_name(&name).is_some();
        println!("{name:<20} {n:>9}  {}", if yes { "yes" } else { "no" });
    }
}

/// Reason phrase without the cell-specific parts, so reports group.
fn group(r: &Reason) -> String {
    match r {
        Reason::TextSwitch { .. } => "text switch folded".into(),
        Reason::TextLookup { .. } => "constant text key lookup folded".into(),
        Reason::UnreachableBranch { .. } => "unreachable branch folded".into(),
        Reason::TextCriterion { .. } => "text criterion folded".into(),
        r => r.to_string(),
    }
}

/// Imported cells whose deterministic value matches the cached number: (compared, within 1e-6
/// relative, cycle cells compared, cycle cells within 1e-3 relative, text cells compared, text
/// cells equal to the cached text).
fn compare(
    p: &std::path::Path,
    model: &Model,
    r: &ImportReport,
) -> (usize, usize, usize, usize, usize, usize) {
    let res = match run(
        model,
        &RunOptions {
            trials: Some(1),
            seed: Some(1),
            ..Default::default()
        },
    ) {
        Ok(res) => res,
        Err(e) => {
            println!("  run failed: {e}");
            return (0, 0, 0, 0, 0, 0);
        }
    };
    let value: HashMap<&str, f64> = res
        .outputs
        .iter()
        .filter(|o| o.text.is_none())
        .map(|o| (o.name.as_str(), o.values[0]))
        .collect();
    // A text output's one trial: its only category (an error has none).
    let text: HashMap<&str, Option<&str>> = res
        .outputs
        .iter()
        .filter_map(|o| {
            let t = o.text.as_ref()?;
            Some((
                o.name.as_str(),
                t.categories.first().map(|c| c.value.as_str()),
            ))
        })
        .collect();
    let on_cycle: HashMap<&str, usize> = r
        .cells
        .iter()
        .filter(|e| e.reason == Reason::IteratedToTolerance)
        .map(|e| (e.cell.as_str(), e.cycle.len()))
        .collect();
    let show = std::env::var("SHOW").is_ok_and(|s| s == "cells");
    let mut wb = open_workbook_auto(p).unwrap();
    let (mut n, mut ok, mut nc, mut okc, mut nt, mut okt) = (0, 0, 0, 0, 0, 0);
    for sheet in wb.sheet_names().to_vec() {
        let Ok(range) = wb.worksheet_range(&sheet) else {
            continue;
        };
        let (r0, c0) = range.start().unwrap_or((0, 0));
        for (i, j, v) in range.used_cells() {
            let cell = CellRef {
                sheet: sheet.clone(),
                row: r0 + i as u32,
                col: c0 + j as u32,
            }
            .to_string();
            if let Data::String(want) = v
                && let Some(&got) = r.names.get(&cell).and_then(|node| text.get(node.as_str()))
            {
                nt += 1;
                okt += usize::from(got == Some(want.as_str()));
                if show && got != Some(want.as_str()) {
                    println!("  {cell}: 8ball {got:?}, workbook {want:?}");
                }
                continue;
            }
            let cached = match v {
                Data::Float(x) => *x,
                Data::Int(x) => *x as f64,
                Data::DateTime(d) => d.as_f64(),
                _ => continue,
            };
            let Some(&got) = r.names.get(&cell).and_then(|node| value.get(node.as_str())) else {
                continue;
            };
            let rel = (got - cached).abs() / cached.abs().max(1e-9);
            n += 1;
            ok += usize::from(rel <= 1e-6);
            if let Some(&size) = on_cycle.get(cell.as_str()) {
                nc += 1;
                okc += usize::from(rel <= 1e-3);
                if !(rel <= 1e-3) {
                    println!(
                        "  cycle cell {cell} (cycle of {size}): 8ball {got}, workbook {cached}"
                    );
                }
            } else if show && !(rel <= 1e-6) {
                println!("  {cell}: 8ball {got}, workbook {cached}");
            }
        }
    }
    (n, ok, nc, okc, nt, okt)
}

fn main() {
    let dir = std::env::args().nth(1).expect("DIR");
    let iterate = std::env::args().any(|a| a == "--iterate");
    let ref_as_missing = std::env::args().any(|a| a == "--ref-as-missing");
    let (mut cells, mut converted, mut imported, mut handled) = (0usize, 0usize, 0usize, 0usize);
    let mut reasons: HashMap<String, usize> = HashMap::new();
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    paths.sort();
    if std::env::args().any(|a| a == "--functions") {
        assert_eq!(
            functions("=IF(SUM('A (b)'!B1:B2)>0,_xlfn.IFNA(\"x(\",1),N2(3))"),
            ["IF", "IFNA", "N2", "SUM"]
        );
        return function_histogram(&paths);
    }
    println!(
        "{:<32} {:>9} {:>9} {:>8} {:>7}",
        "", "converted", "imported", "handled", "cells"
    );
    for p in paths {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let mut o = ImportOptions::default();
        o.outputs = all_formula_cells(&p);
        o.iterate = iterate;
        o.ref_as_missing = ref_as_missing;
        let (model, r) = match import(&p, &o) {
            Ok(x) => x,
            Err(e) => {
                println!("{name:<32} error: {e}");
                continue;
            }
        };
        let s = &r.summary;
        let ok = s.converted + s.approximated + s.folded;
        cells += s.formula_cells;
        converted += s.converted;
        imported += ok;
        handled += ok + s.presentation;
        println!(
            "{name:<32} {:>9} {ok:>9} {:>8} {:>7}",
            s.converted,
            ok + s.presentation,
            s.formula_cells
        );
        if iterate {
            let (n, ok, nc, okc, nt, okt) = compare(&p, &model, &r);
            println!(
                "  values: {ok} of {n} imported cells match the workbook (1e-6), \
                 {okc} of {nc} iterated cells (1e-3)"
            );
            if nt > 0 {
                println!("  text: {okt} of {nt} imported text cells equal the workbook's text");
            }
        }
        let by_cell: HashMap<&str, &Reason> = r
            .cells
            .iter()
            .map(|e| (e.cell.as_str(), &e.reason))
            .collect();
        for e in r.cells.iter().filter(|e| e.formula.is_some()) {
            if let Ok(f) = std::env::var("SHOW")
                && e.reason.to_string().contains(&f)
            {
                println!("  {name} {} {:?} {}", e.cell, e.formula, e.reason);
            }
            let mut reason = &e.reason;
            let mut hops = 0;
            while let Reason::DependsOnRefused(c) = reason
                && let Some(next) = by_cell.get(c.as_str())
                && hops < 10_000
            {
                reason = next;
                hops += 1;
            }
            let via = if matches!(e.reason, Reason::DependsOnRefused(_)) {
                " (via precedents)"
            } else {
                ""
            };
            let status = match e.status {
                Status::Refused => "refused",
                Status::Approximated => "approximated",
                Status::Folded => "folded",
                Status::Presentation => "presentation",
                Status::Converted => "converted",
            };
            *reasons
                .entry(format!("{status}: {}{via}", group(reason)))
                .or_default() += 1;
        }
    }
    let pct = |n: usize| 100.0 * n as f64 / cells.max(1) as f64;
    println!(
        "total {cells} cells: converted {converted} ({:.1}%), imported {imported} ({:.1}%), \
         handled {handled} ({:.1}%)",
        pct(converted),
        pct(imported),
        pct(handled)
    );
    let mut reasons: Vec<_> = reasons.into_iter().collect();
    reasons.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (reason, n) in &reasons {
        println!("{n:>6}  {reason}");
    }
}
