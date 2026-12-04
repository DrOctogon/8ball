//! Converted-cell share over a folder of workbooks (by hand on the e15 spike sample):
//! `cargo run -p eightball-excel --example measure -- DIR`
use calamine::{Reader, open_workbook_auto};
use eightball_excel::{CellRef, ImportOptions, import};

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

fn main() {
    let dir = std::env::args().nth(1).expect("DIR");
    let (mut cells, mut converted) = (0usize, 0usize);
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    paths.sort();
    for p in paths {
        let mut o = ImportOptions::default();
        o.outputs = all_formula_cells(&p);
        match import(&p, &o) {
            Ok((_, r)) => {
                let s = &r.summary;
                cells += s.formula_cells;
                converted += s.converted;
                println!(
                    "{:<32} {:>5} / {:>5}",
                    p.file_name().unwrap().to_string_lossy(),
                    s.converted,
                    s.formula_cells
                );
            }
            Err(e) => println!(
                "{:<32} error: {e}",
                p.file_name().unwrap().to_string_lossy()
            ),
        }
    }
    println!(
        "total {converted} / {cells} = {:.1}%",
        100.0 * converted as f64 / cells.max(1) as f64
    );
}
