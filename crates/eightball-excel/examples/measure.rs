//! Imported share over a folder of workbooks (by hand on the e15 spike sample):
//! `cargo run -p eightball-excel --example measure -- DIR`
//!
//! Every formula cell is an output. A cell counts as imported when it is converted, approximated
//! or folded, and as handled when imported or presentation (the spike's "convertible", e15s00).
//! Report entries are grouped by their root reason (a cell that depends on a refused cell counts
//! under that cell's reason); `SHOW=phrase` also lists the entries whose reason contains it.
use std::collections::HashMap;

use calamine::{Reader, open_workbook_auto};
use eightball_excel::{CellRef, ImportOptions, Reason, Status, import};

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

/// Reason phrase without the cell-specific parts, so reports group.
fn group(r: &Reason) -> String {
    match r {
        Reason::TextSwitch { .. } => "text switch folded".into(),
        Reason::TextLookup { .. } => "constant text key lookup folded".into(),
        r => r.to_string(),
    }
}

fn main() {
    let dir = std::env::args().nth(1).expect("DIR");
    let (mut cells, mut converted, mut imported, mut handled) = (0usize, 0usize, 0usize, 0usize);
    let mut reasons: HashMap<String, usize> = HashMap::new();
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    paths.sort();
    println!(
        "{:<32} {:>9} {:>9} {:>8} {:>7}",
        "", "converted", "imported", "handled", "cells"
    );
    for p in paths {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let mut o = ImportOptions::default();
        o.outputs = all_formula_cells(&p);
        let (_, r) = match import(&p, &o) {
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
