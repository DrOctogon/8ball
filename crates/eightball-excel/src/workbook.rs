//! Reading a workbook with calamine: cell values (constants and cached results), formula text in
//! Excel syntax, defined names, and what calamine does not expose or gets wrong, read from the
//! .xlsx sheet XML: array formulas, data tables, and the master cell of each shared formula.
//!
//! Shared formulas: calamine 0.39.0 expands an .xlsx shared-formula child relative to the top-left
//! of the master's `ref` range instead of the master cell (`cells_reader.rs:458`,
//! `expand_shared_formula(&template.formula, template.range.start, pos)`), so when the master is
//! not that corner every child reads shifted references. The import therefore takes a child's
//! formula from its master cell (see [`Sheet::shared`]). .xls is not affected: calamine decodes the
//! `PtgRefN`/`PtgAreaN` tokens of a shared formula separately for each cell, anchored at that cell
//! (`xls.rs:834-856`). .ods has no shared formulas: every cell carries its own formula.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use std::rc::Rc;

use calamine::{Data, Reader, SheetType, Sheets, open_workbook_auto};
use eightball_model::Iteration;
use ironcalc_base::expressions::parser::new_parser_english;
use ironcalc_base::expressions::parser::stringify::to_excel_string;
use ironcalc_base::expressions::types::CellReferenceRC;
use rustc_hash::FxHashMap;

use crate::translate::Rect;
use crate::{ImportError, Reason};

/// 0-based (row, column).
pub(crate) type Pos = (u32, u32);

/// A formula cell calamine reads as a plain formula (or not at all) but which is not one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Special {
    /// Part of an array (CSE) or dynamic-array formula.
    Array,
    /// Part of a what-if data table (`{=TABLE(…)}`).
    DataTable,
}

pub(crate) struct Sheet {
    pub name: String,
    /// Fx hashing: translation looks up every cell of the ranges it reads.
    pub values: FxHashMap<Pos, Data>,
    /// Formula text in Excel syntax without the leading `=` (shared formulas expanded).
    pub formulas: BTreeMap<Pos, String>,
    pub special: HashMap<Pos, Special>,
    /// .xlsx shared-formula children → the master cell whose formula they share. A child's
    /// formula is the master's, written at the master cell: translate it from there.
    pub shared: HashMap<Pos, Pos>,
    /// Last used (row, column), inclusive.
    pub max: Pos,
}

impl Sheet {
    pub fn value(&self, p: Pos) -> &Data {
        self.values.get(&p).unwrap_or(&Data::Empty)
    }
}

pub(crate) struct Book {
    pub sheets: Vec<Sheet>,
    /// Defined names: (name, reference text in Excel syntax).
    pub names: Vec<(String, String)>,
    /// Iteration count and max change from the .xlsx `calcPr` (whether or not iteration is on
    /// there); Excel's defaults when absent and for .xls/.ods.
    pub iteration: Iteration,
    /// The workbook counts dates from 1904-01-01 (Excel for Mac's old date system), not 1900.
    pub date1904: bool,
    /// Whether a range holds a text cell, memoized: INDEX and NETWORKDAYS ask it of the same
    /// ranges in many formulas.
    pub text_in: RefCell<HashMap<Rect, bool>>,
    /// Conditional aggregates' scans, memoized: many formulas apply the same criteria to the
    /// same ranges. See [`Area`].
    pub selected: RefCell<FxHashMap<(Area, Option<String>), Selection>>,
    pub numeric_in: RefCell<FxHashMap<Area, Classes>>,
}

/// A range's first cell (sheet, position) and its clipped size (rows, columns), either 0 when
/// the range lies past the used area.
pub(crate) type Area = (usize, Pos, u32, u32);

/// Which cells of an [`Area`] a criterion (its `Debug` text; `None`: compared per trial) selects,
/// and whether some depend on the trial; or the reason the criterion's range is refused.
pub(crate) type Selection = Result<(Rc<[bool]>, bool), Reason>;

/// A conditional aggregate's value range: per cell 0 (skipped), 1 (number), 2 (logical), up to
/// the first refused cell, with its reason.
pub(crate) type Classes = (Rc<[u8]>, Option<Reason>);

pub(crate) fn read(path: &Path) -> Result<Book, ImportError> {
    let open_err = |e: &dyn std::fmt::Display| ImportError::Read {
        path: path.display().to_string(),
        message: e.to_string(),
    };
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "xlsx" | "xlsm" | "xls" | "ods") {
        return Err(ImportError::Unsupported(ext));
    }
    let ods = ext == "ods";
    let (mut from_xml, iteration) = if matches!(ext.as_str(), "xlsx" | "xlsm") {
        xlsx_sheets(path).map_err(|e| open_err(&e))?
    } else {
        (HashMap::new(), Iteration::default())
    };
    let mut wb = open_workbook_auto(path).map_err(|e| open_err(&e))?;
    let date1904 = match &wb {
        Sheets::Xlsx(x) => x.has_1904_epoch(),
        Sheets::Xls(x) => x.has_1904_epoch(),
        Sheets::Xlsb(x) => x.has_1904_epoch(),
        Sheets::Ods(_) => false,
    };
    let names = wb
        .defined_names()
        .iter()
        .map(|(n, r)| {
            let r = if ods {
                ods_to_excel(&format!("[{r}]"))
            } else {
                r.clone()
            };
            (n.clone(), r)
        })
        .collect();
    let sheet_names: Vec<String> = wb
        .sheets_metadata()
        .iter()
        .filter(|s| s.typ == SheetType::WorkSheet)
        .map(|s| s.name.clone())
        .collect();
    let mut parser = new_parser_english(sheet_names.clone(), vec![], HashMap::new());
    let mut sheets = Vec::new();
    for name in sheet_names {
        let range = wb.worksheet_range(&name).map_err(|e| open_err(&e))?;
        let formula_range = wb.worksheet_formula(&name).map_err(|e| open_err(&e))?;
        let xml = from_xml.remove(&name).unwrap_or_default();
        let mut sheet = Sheet {
            special: xml.special,
            shared: xml.shared,
            name,
            values: FxHashMap::default(),
            formulas: BTreeMap::new(),
            max: (0, 0),
        };
        let (r0, c0) = range.start().unwrap_or((0, 0));
        for (r, c, v) in range.used_cells() {
            sheet
                .values
                .insert((r0 + r as u32, c0 + c as u32), v.clone());
        }
        let (r0, c0) = formula_range.start().unwrap_or((0, 0));
        for (r, c, f) in formula_range.used_cells() {
            let f = f.trim();
            let f = if ods {
                ods_to_excel(f)
            } else {
                f.strip_prefix('=').unwrap_or(f).to_string()
            };
            if !f.is_empty() {
                sheet.formulas.insert((r0 + r as u32, c0 + c as u32), f);
            }
        }
        // Re-expand the children's text from the master cell, for the report (translation reads
        // the master's formula itself, see `Sheet::shared`).
        let Sheet {
            name,
            formulas,
            shared,
            ..
        } = &mut sheet;
        shared.retain(|_, m| formulas.contains_key(m));
        let ctx = |(row, col): Pos| CellReferenceRC {
            sheet: name.clone(),
            column: col as i32 + 1,
            row: row as i32 + 1,
        };
        for (&p, &m) in shared.iter() {
            if formulas.contains_key(&p) {
                let tree = parser.parse(&formulas[&m], &ctx(m));
                formulas.insert(p, to_excel_string(&tree, &ctx(p)));
            }
        }
        // Data table cells carry no formula text; list them as formula cells so they are reported.
        for (&p, &s) in &sheet.special {
            if s == Special::DataTable {
                sheet.formulas.entry(p).or_insert_with(|| "TABLE()".into());
            }
        }
        sheet.max = sheet
            .values
            .keys()
            .chain(sheet.formulas.keys())
            .fold((0, 0), |(mr, mc), &(r, c)| (mr.max(r), mc.max(c)));
        sheets.push(sheet);
    }
    Ok(Book {
        sheets,
        names,
        iteration,
        date1904,
        text_in: RefCell::default(),
        selected: RefCell::default(),
        numeric_in: RefCell::default(),
    })
}

/// What one .xlsx sheet's XML tells that calamine does not.
#[derive(Default)]
struct SheetXml {
    special: HashMap<Pos, Special>,
    /// Shared-formula children → master cell.
    shared: HashMap<Pos, Pos>,
}

/// Cells of array formulas and data tables and shared-formula masters per sheet name, and the
/// iteration settings, from the .xlsx package.
fn xlsx_sheets(path: &Path) -> Result<(HashMap<String, SheetXml>, Iteration), String> {
    use quick_xml::XmlVersion::Implicit1_0;
    use quick_xml::events::Event;

    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(BufReader::new(file)).map_err(|e| e.to_string())?;
    let mut part = |name: &str| -> Result<Option<String>, String> {
        let Ok(mut f) = zip.by_name(name) else {
            return Ok(None);
        };
        let mut s = String::new();
        f.read_to_string(&mut s).map_err(|e| e.to_string())?;
        Ok(Some(s))
    };
    // Calls `f(element local name, attributes as (local name, value))` for every start/empty tag.
    fn scan(xml: &str, mut f: impl FnMut(&str, &[(String, String)])) -> Result<(), String> {
        let mut reader = quick_xml::Reader::from_str(xml);
        loop {
            match reader.read_event().map_err(|e| e.to_string())? {
                Event::Start(e) | Event::Empty(e) => {
                    let attrs = e
                        .attributes()
                        .filter_map(Result::ok)
                        .map(|a| {
                            let v = a.normalized_value(Implicit1_0).unwrap_or_default();
                            (a.key.local_name().as_ref().to_string(), v.into_owned())
                        })
                        .collect::<Vec<_>>();
                    f(e.local_name().as_ref(), &attrs);
                }
                Event::Eof => return Ok(()),
                _ => {}
            }
        }
    }
    let attr = |attrs: &[(String, String)], k: &str| {
        attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
    };

    let mut iteration = Iteration::default();
    let (Some(workbook), Some(rels)) = (
        part("xl/workbook.xml")?,
        part("xl/_rels/workbook.xml.rels")?,
    ) else {
        return Ok((HashMap::new(), iteration));
    };
    let mut targets = HashMap::new();
    scan(&rels, |tag, a| {
        if tag == "Relationship"
            && let (Some(id), Some(t)) = (attr(a, "Id"), attr(a, "Target"))
        {
            let t = match t.strip_prefix('/') {
                Some(abs) => abs.to_string(),
                None => format!("xl/{t}"),
            };
            targets.insert(id, t);
        }
    })?;
    let mut sheets = Vec::new();
    scan(&workbook, |tag, a| {
        if tag == "sheet"
            && let (Some(name), Some(id)) = (attr(a, "name"), attr(a, "id"))
            && let Some(t) = targets.get(&id)
        {
            sheets.push((name, t.clone()));
        }
        if tag == "calcPr" {
            // Out-of-range values (which 8ball would reject) keep the default.
            if let Some(n) = attr(a, "iterateCount").and_then(|v| v.parse().ok())
                && n >= 1
            {
                iteration.max_iterations = n;
            }
            if let Some(d) = attr(a, "iterateDelta").and_then(|v| v.parse::<f64>().ok())
                && d >= 0.0
                && d.is_finite()
            {
                iteration.max_change = d;
            }
        }
    })?;
    let mut out = HashMap::new();
    for (name, target) in sheets {
        let Some(xml) = part(&target)? else { continue };
        let mut cells = HashMap::new();
        // Shared index → master cell; (child cell, shared index).
        let (mut masters, mut children) = (HashMap::new(), Vec::new());
        let mut current = None;
        scan(&xml, |tag, a| match tag {
            "c" => current = attr(a, "r").and_then(|r| parse_a1(&r)),
            "f" => {
                let kind = match attr(a, "t").as_deref() {
                    Some("array") => Special::Array,
                    Some("dataTable") => Special::DataTable,
                    Some("shared") => {
                        if let (Some(p), Some(si)) = (current, attr(a, "si")) {
                            if attr(a, "ref").is_some() {
                                masters.insert(si, p);
                            } else {
                                children.push((p, si));
                            }
                        }
                        return;
                    }
                    _ => return,
                };
                let range = attr(a, "ref").and_then(|r| parse_range(&r));
                if let Some(((r1, c1), (r2, c2))) = range.or(current.map(|p| (p, p))) {
                    for r in r1..=r2 {
                        for c in c1..=c2 {
                            cells.insert((r, c), kind);
                        }
                    }
                }
            }
            _ => {}
        })?;
        let shared: HashMap<Pos, Pos> = children
            .into_iter()
            .filter_map(|(p, si)| Some((p, *masters.get(&si)?)))
            .collect();
        if !cells.is_empty() || !shared.is_empty() {
            out.insert(
                name,
                SheetXml {
                    special: cells,
                    shared,
                },
            );
        }
    }
    Ok((out, iteration))
}

/// `B12` → (11, 1), 0-based; `$` signs are ignored.
pub(crate) fn parse_a1(s: &str) -> Option<Pos> {
    let s = s.replace('$', "");
    let letters = s.chars().take_while(|c| c.is_ascii_alphabetic()).count();
    if !(1..=3).contains(&letters) {
        return None;
    }
    let col = s[..letters].bytes().fold(0u32, |n, b| {
        n * 26 + u32::from(b.to_ascii_uppercase() - b'A' + 1)
    });
    let row: u32 = s[letters..].parse().ok()?;
    (row >= 1).then(|| (row - 1, col - 1))
}

fn parse_range(s: &str) -> Option<(Pos, Pos)> {
    match s.split_once(':') {
        Some((a, b)) => Some((parse_a1(a)?, parse_a1(b)?)),
        None => parse_a1(s).map(|p| (p, p)),
    }
}

/// 0-based (row, column) → `B12`.
pub(crate) fn a1((row, col): Pos) -> String {
    let mut c = col + 1;
    let mut letters = Vec::new();
    while c > 0 {
        letters.push(b'A' + ((c - 1) % 26) as u8);
        c = (c - 1) / 26;
    }
    letters.reverse();
    format!("{}{}", String::from_utf8_lossy(&letters), row + 1)
}

/// OpenDocument formula (`of:=SUM([.B1:.B3];[$Other.A1])`) → Excel syntax (`SUM(B1:B3,'Other'!A1)`).
/// A reference to another document (`['file:///x.ods'#$Sheet1.A1]`) becomes `[1]x!A1` so it is
/// refused as an external link.
pub(crate) fn ods_to_excel(f: &str) -> String {
    let f = f.strip_prefix("of:").unwrap_or(f);
    let f = f.strip_prefix('=').unwrap_or(f);
    let mut out = String::new();
    let mut chars = f.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                out.push('"');
                for c in chars.by_ref() {
                    out.push(c);
                    if c == '"' {
                        break;
                    }
                }
            }
            ';' => out.push(','),
            '[' => {
                let mut inner = String::new();
                let mut quoted = false;
                for c in chars.by_ref() {
                    if c == '\'' {
                        quoted = !quoted;
                    }
                    if c == ']' && !quoted {
                        break;
                    }
                    inner.push(c);
                }
                out.push_str(&ods_reference(&inner));
            }
            c => out.push(c),
        }
    }
    out
}

fn ods_reference(inner: &str) -> String {
    if inner.contains('#') {
        return "[1]external!A1".into();
    }
    // Split `$Sheet.A1:.B2` at ':' outside quotes, then each part at its last '.'.
    let mut parts = Vec::new();
    let (mut cur, mut quoted) = (String::new(), false);
    for c in inner.chars() {
        match c {
            '\'' => {
                quoted = !quoted;
                cur.push(c);
            }
            ':' if !quoted => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    parts.push(cur);
    let mut sheet = None;
    let cells: Vec<String> = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (s, cell) = p.rsplit_once('.').unwrap_or(("", p));
            let s = s.trim_start_matches('$');
            if i == 0 && !s.is_empty() {
                let s = s.trim_matches('\'').replace("''", "'");
                sheet = Some(format!("'{}'!", s.replace('\'', "''")));
            }
            cell.to_string()
        })
        .collect();
    format!("{}{}", sheet.unwrap_or_default(), cells.join(":"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a1_round_trips() {
        for p in [(0, 0), (11, 1), (99, 25), (0, 26), (4, 701), (9, 702)] {
            assert_eq!(parse_a1(&a1(p)), Some(p));
        }
        assert_eq!(a1((0, 27)), "AB1");
        assert_eq!(parse_a1("$C$5"), Some((4, 2)));
    }

    #[test]
    fn ods_formulas_become_excel_syntax() {
        assert_eq!(
            ods_to_excel("of:=SUM([.B1:.B3];[$Other.A1])*2"),
            "SUM(B1:B3,'Other'!A1)*2"
        );
        assert_eq!(
            ods_to_excel("of:=[$'My sheet'.$C$4]&\"a;b\""),
            "'My sheet'!$C$4&\"a;b\""
        );
        assert!(ods_to_excel("of:=['file:///x.ods'#$Sheet1.A1]").contains("[1]"));
    }
}
