//! The import: translate every formula cell, walk the outputs' precedents, refuse cycles (or
//! keep them for iteration) and everything that depends on a refused cell, name the nodes, and
//! build the model and report.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use calamine::Data;
use eightball_formula::Program;
use eightball_model::{
    Grid, InputValue, Iteration, Model, NamedMap, Output, SCHEMA_V0, Settings, Severity, TableCell,
    validate,
};
use indexmap::IndexMap;
use ironcalc_base::expressions::parser::new_parser_english;

use crate::mark::Marks;
use crate::names::{self, Namer};
use crate::translate::{self, Key, Names, Note, Piece, Rect, Switch, Translation};
use crate::workbook::{self, Book, Special};
use crate::{
    CellRef, FormulaCell, ImportError, ImportOptions, ImportReport, Reason, ReportEntry, Status,
    Summary,
};

/// Formula cells: their text (the book's) and translation.
type Formulas<'b> = HashMap<Key, (&'b str, Result<Translation, Reason>)>;

/// Import a workbook as an 8ball model plus a report of every cell that does not convert
/// exactly. The model passes `eightball_model::validate` and compiles. See the crate docs.
pub fn import(path: &Path, options: &ImportOptions) -> Result<(Model, ImportReport), ImportError> {
    let book = read(path)?;
    let sheet_index = |name: &str| {
        book.sheets
            .iter()
            .position(|s| s.name == name)
            .ok_or_else(|| ImportError::UnknownSheet(name.to_string()))
    };
    let (defined, formulas) = translate_all(&book, options.ref_as_missing);

    let default_sheet = match &options.sheet {
        Some(s) => sheet_index(s)?,
        None => 0,
    };
    let mut outputs: Vec<Key> = Vec::new();
    if options.outputs.is_empty() {
        outputs = unread(&formulas, default_sheet);
    } else {
        let mut seen = HashSet::new();
        for c in &options.outputs {
            let k = (sheet_index(&c.sheet)?, (c.row, c.col));
            if seen.insert(k) {
                outputs.push(k);
            }
        }
    }
    let main = outputs.first().map_or(default_sheet, |k| k.0);
    let marks = Marks::new(
        &options.uncertain,
        |c| Ok((sheet_index(&c.sheet)?, (c.row, c.col))),
        |k| formulas.contains_key(&k),
    )?;

    // Formulas the engine rejects are refused and the import is redone without them.
    let mut forced: HashMap<Key, Reason> = HashMap::new();
    loop {
        let (mut model, report, node_of) = build(
            path,
            &book,
            &defined,
            &formulas,
            &outputs,
            main,
            &forced,
            &marks,
            options.iterate,
        );
        marks.apply(&mut model, &report)?;
        let errors: Vec<String> = validate(&model)
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| d.to_string())
            .collect();
        if !errors.is_empty() {
            return Err(ImportError::InvalidModel(errors.join("; ")));
        }
        let diags = match Program::compile(&model) {
            Ok(_) => return Ok((model, report)),
            Err(diags) => diags,
        };
        let by_name: HashMap<&str, Key> = node_of.iter().map(|(k, n)| (n.as_str(), *k)).collect();
        let mut progressed = false;
        for d in &diags {
            if let Some(&k) = d
                .path
                .strip_prefix("formulas.")
                .and_then(|n| by_name.get(n))
            {
                let reason = if d.code == "E028" {
                    Reason::TextAsNumber
                } else {
                    Reason::RejectedByEngine
                };
                progressed |= forced.insert(k, reason).is_none();
            }
        }
        if !progressed {
            let msgs: Vec<String> = diags.iter().map(|d| d.to_string()).collect();
            return Err(ImportError::InvalidModel(msgs.join("; ")));
        }
    }
}

/// Every formula cell of a workbook in sheet, row, column order, flagging the default outputs
/// (the unread formula cells of the first sheet), for choosing the outputs of an [`import`].
pub fn formula_cells(path: &Path) -> Result<Vec<FormulaCell>, ImportError> {
    let book = read(path)?;
    let (_, formulas) = translate_all(&book, false);
    let defaults: HashSet<Key> = unread(&formulas, 0).into_iter().collect();
    let mut keys: Vec<&Key> = formulas.keys().collect();
    keys.sort_unstable();
    Ok(keys
        .into_iter()
        .map(|k| FormulaCell {
            cell: CellRef {
                sheet: book.sheets[k.0].name.clone(),
                row: k.1.0,
                col: k.1.1,
            },
            formula: format!("={}", formulas[k].0),
            default_output: defaults.contains(k),
        })
        .collect())
}

fn read(path: &Path) -> Result<Book, ImportError> {
    let book = workbook::read(path)?;
    if book.sheets.is_empty() {
        return Err(ImportError::NoWorksheets);
    }
    Ok(book)
}

/// Defined names and every formula cell with its translation.
fn translate_all(book: &Book, ref_as_missing: bool) -> (Names, Formulas<'_>) {
    let mut parser = new_parser_english(
        book.sheets.iter().map(|s| s.name.clone()).collect(),
        vec![],
        HashMap::new(),
    );
    let defined = translate::defined_names(book, &mut parser);
    let mut formulas = Formulas::new();
    for (i, sheet) in book.sheets.iter().enumerate() {
        for (&p, f) in &sheet.formulas {
            let t = match sheet.special.get(&p) {
                Some(Special::Array) => Err(Reason::ArrayFormula),
                Some(Special::DataTable) => Err(Reason::DataTable),
                None => translate::translate(book, &defined, &mut parser, i, p, f, ref_as_missing),
            };
            formulas.insert((i, p), (f.as_str(), t));
        }
    }
    (defined, formulas)
}

/// Formula cells on `sheet` that no other formula reads, in row, column order.
fn unread(formulas: &Formulas<'_>, sheet: usize) -> Vec<Key> {
    let read: HashSet<Key> = formulas
        .iter()
        .filter_map(|(k, (_, t))| Some((k, t.as_ref().ok()?)))
        .flat_map(|(k, t)| t.cells().filter(move |p| p != k))
        .collect();
    let mut unread: Vec<Key> = formulas
        .keys()
        .filter(|k| k.0 == sheet && !read.contains(k))
        .copied()
        .collect();
    unread.sort_unstable();
    unread
}

enum State {
    Pending,
    Ok,
    Input(InputValue),
    /// A text-valued formula cell no imported cell reads.
    Presentation,
    Refused {
        reason: Reason,
        cycle: Vec<Key>,
    },
}

fn display(book: &Book, k: Key) -> String {
    format!("{}!{}", book.sheets[k.0].name, workbook::a1(k.1))
}

#[allow(clippy::too_many_arguments)]
fn build(
    path: &Path,
    book: &Book,
    defined: &Names,
    formulas: &Formulas<'_>,
    outputs: &[Key],
    main: usize,
    forced: &HashMap<Key, Reason>,
    marks: &Marks,
    iterate: bool,
) -> (Model, ImportReport, HashMap<Key, String>) {
    let ok = |k: &Key| -> Option<&Translation> {
        match formulas.get(k) {
            Some((_, Ok(t))) if !forced.contains_key(k) => Some(t),
            _ => None,
        }
    };

    // A formula cell whose value is text and that does not import (or the engine rejects) is
    // display only. One that imports is a text node, or display text imported as 0
    // (`IF(year>n, " ", x)`).
    let text_cell = |k: &Key| {
        formulas.contains_key(k)
            && translate::is_text(book.sheets[k.0].value(k.1))
            && ok(k).is_none()
    };

    // Precedent closure of the outputs; refused formulas and text cells are not walked further.
    let mut visited = BTreeSet::new();
    let mut stack = outputs.to_vec();
    stack.extend(&marks.params);
    while let Some(k) = stack.pop() {
        if visited.insert(k)
            && !text_cell(&k)
            && let Some(t) = ok(&k)
        {
            stack.extend(t.cells());
        }
    }
    // Text cells another imported cell reads are refused; the others are presentation.
    let read_text: HashSet<Key> = visited
        .iter()
        .filter(|k| !text_cell(k))
        .filter_map(ok)
        .flat_map(Translation::cells)
        .filter(text_cell)
        .collect();

    let mut state: HashMap<Key, State> = HashMap::new();
    for &k in &visited {
        let s = match formulas.get(&k) {
            Some((_, t)) if text_cell(&k) => match (read_text.contains(&k), t) {
                (false, _) => State::Presentation,
                (true, Err(r)) => State::Refused {
                    reason: r.clone(),
                    cycle: vec![],
                },
                (true, Ok(_)) => State::Refused {
                    reason: forced.get(&k).cloned().unwrap_or(Reason::TextValue),
                    cycle: vec![],
                },
            },
            Some((_, Err(r))) => State::Refused {
                reason: r.clone(),
                cycle: vec![],
            },
            // A branch unreachable for the constant text the marks make uncertain may be reached.
            Some((_, Ok(t)))
                if t.notes.iter().any(
                    |n| matches!(n, Note::UnreachableBranch { cell, .. } if marks.names.contains_key(cell)),
                ) =>
            {
                State::Refused {
                    reason: Reason::TextAsNumber,
                    cycle: vec![],
                }
            }
            // A number written as text that the marks make uncertain may leave the exact range.
            Some((_, Ok(t)))
                if t.notes
                    .iter()
                    .any(|n| matches!(n, Note::NumberAsText(c) if marks.names.contains_key(c))) =>
            {
                State::Refused {
                    reason: Reason::NumberAsTextRange,
                    cycle: vec![],
                }
            }
            Some(_) => match forced.get(&k) {
                Some(r) => State::Refused {
                    reason: r.clone(),
                    cycle: vec![],
                },
                None => State::Pending,
            },
            None => match book.sheets[k.0].value(k.1) {
                Data::Int(v) => State::Input(InputValue::Number(*v as f64)),
                Data::Float(v) => State::Input(InputValue::Number(*v)),
                Data::DateTime(d) => State::Input(InputValue::Number(d.as_f64())),
                Data::Bool(b) => State::Input(InputValue::Bool(*b)),
                // Excel reads a blank cell as 0.
                Data::Empty => State::Input(InputValue::Number(0.0)),
                Data::String(t) => State::Input(InputValue::Text(t.clone())),
                Data::DateTimeIso(_) | Data::DurationIso(_) => State::Refused {
                    reason: Reason::TextValue,
                    cycle: vec![],
                },
                Data::Error(e) => State::Refused {
                    reason: if *e == calamine::CellErrorType::Ref {
                        Reason::BrokenReference
                    } else {
                        Reason::ErrorValue
                    },
                    cycle: vec![],
                },
            },
        };
        state.insert(k, s);
    }

    // Strongly connected components come out precedents first.
    let pending: Vec<Key> = visited
        .iter()
        .filter(|k| matches!(state[k], State::Pending))
        .copied()
        .collect();
    let edges: HashMap<Key, Vec<Key>> = pending
        .iter()
        .map(|k| {
            let succ = ok(k)
                .into_iter()
                .flat_map(Translation::cells)
                .filter(|p| matches!(state.get(p), Some(State::Pending)))
                .collect();
            (*k, succ)
        })
        .collect();
    // Members of each iterated cycle (sorted), by member.
    let mut cycle_of: HashMap<Key, Vec<Key>> = HashMap::new();
    for comp in sccs(&pending, &edges) {
        let k = comp[0];
        let cyclic = comp.len() > 1 || edges[&k].contains(&k);
        let mut members = comp.clone();
        members.sort_unstable();
        if cyclic && !iterate {
            for m in comp {
                state.insert(
                    m,
                    State::Refused {
                        reason: Reason::CircularReference,
                        cycle: members.clone(),
                    },
                );
            }
            continue;
        }
        // Precedents outside the component are settled (components come precedents first).
        let refused = members.iter().find_map(|m| {
            ok(m)
                .expect("pending cells translate")
                .cells()
                .find(|p| matches!(state.get(p), Some(State::Refused { .. })))
        });
        for &m in &members {
            let s = match refused {
                Some(p) => State::Refused {
                    reason: Reason::DependsOnRefused(display(book, p)),
                    cycle: vec![],
                },
                None => State::Ok,
            };
            state.insert(m, s);
            if cyclic && refused.is_none() {
                cycle_of.insert(m, members.clone());
            }
        }
    }

    // A cell showing text that is refused (it reads a refused cell, or the engine rejects it) is
    // presentation when no other imported or refused cell reads it, as other text-valued cells
    // are; a refused reader keeps it refused, so the report shows why the reader is.
    loop {
        let read: HashSet<Key> = state
            .iter()
            .filter(|(_, s)| !matches!(s, State::Presentation))
            .filter_map(|(k, _)| match formulas.get(k) {
                Some((_, Ok(t))) => Some(t.cells().filter(move |c| c != k)),
                _ => None,
            })
            .flatten()
            .collect();
        let mut changed = false;
        for (k, s) in state.iter_mut() {
            if matches!(s, State::Refused { .. })
                && translate::is_text(book.sheets[k.0].value(k.1))
                && formulas.contains_key(k)
                && !read.contains(k)
            {
                *s = State::Presentation;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    // Nodes: converted formulas, the constants they read, and constant outputs; plus a table
    // input per lookup table and a boolean input per text switch.
    let mut needed: BTreeSet<Key> = BTreeSet::new();
    // Lookup tables with the formula cells they hold as node references.
    let mut tables: std::collections::BTreeMap<Rect, BTreeSet<Key>> = Default::default();
    let mut switches: BTreeSet<Switch> = BTreeSet::new();
    // Ranges with missing values for blank and text cells, with their formula cells.
    let mut keys_tables: std::collections::BTreeMap<Rect, BTreeSet<Key>> = Default::default();
    // 0/1 lists → the range that names them.
    let mut masks: std::collections::BTreeMap<&[bool], Rect> = Default::default();
    // Aggregates' cell lists (two or more cells) → the range that names them (the first). A list
    // through a cell on an iterated cycle stays a list: a table node would join the cycle and
    // change its sweep order.
    let mut ranges: std::collections::BTreeMap<&[Key], Rect> = Default::default();
    // Tables a converted lookup returns or matches text from: their constant text cells are text.
    let mut text_tables: HashSet<Rect> = HashSet::new();
    let output_set: HashSet<&Key> = outputs.iter().collect();
    for (&k, s) in &state {
        match s {
            State::Ok => {
                needed.insert(k);
                let t = ok(&k).expect("converted cells translate");
                text_tables.extend(t.notes.iter().filter_map(|n| match n {
                    Note::TextTable(r) => Some(*r),
                    _ => None,
                }));
                for p in &t.pieces {
                    match p {
                        Piece::Cell(c) => {
                            needed.insert(*c);
                        }
                        Piece::Cells(r, refs) => {
                            needed.extend(refs);
                            if refs.len() > 1 && !refs.iter().any(|c| cycle_of.contains_key(c)) {
                                ranges
                                    .entry(refs.as_slice())
                                    .and_modify(|first| *first = (*first).min(*r))
                                    .or_insert(*r);
                            }
                        }
                        Piece::Table(r, refs) => {
                            needed.extend(refs);
                            tables.entry(*r).or_default().extend(refs);
                        }
                        Piece::Switch(w) => {
                            switches.insert(w.clone());
                        }
                        Piece::Keys(r, refs) => {
                            needed.extend(refs);
                            keys_tables.entry(*r).or_default().extend(refs);
                        }
                        Piece::Mask(r, bits) => {
                            masks.entry(bits.as_slice()).or_insert(*r);
                        }
                        Piece::Text(_) => {}
                    }
                }
            }
            State::Input(_) if output_set.contains(&k) || marks.params.contains(&k) => {
                needed.insert(k);
            }
            _ => {}
        }
    }
    let keys: Vec<Key> = needed.into_iter().collect();
    let namer = Namer::new(book, defined, main);
    let mut node_of = names::assign(&namer, &keys);
    // Marked cells take the user's name (sampling streams are keyed by name).
    for (k, name) in &marks.names {
        if let Some(n) = node_of.get_mut(k) {
            name.clone_into(n);
        }
    }
    let mut used: HashSet<String> = node_of.values().map(|n| n.to_lowercase()).collect();
    let table_of: HashMap<Rect, String> = tables
        .keys()
        .map(|&r| (r, names::extra(&namer.table(r), "", &mut used)))
        .collect();
    let keys_of: HashMap<Rect, String> = keys_tables
        .keys()
        .map(|&r| (r, names::extra(&namer.table(r), "_keys", &mut used)))
        .collect();
    let mask_of: HashMap<&[bool], String> = masks
        .iter()
        .map(|(&bits, &r)| (bits, names::extra(&namer.table(r), "_mask", &mut used)))
        .collect();
    let non_numeric = names::extra("non_numeric_cell", "", &mut used);
    let switch_of: HashMap<&Switch, String> = switches
        .iter()
        .map(|w| {
            let what: String = names::slug(&w.literal).chars().take(16).collect();
            let what = match what.trim_end_matches('_') {
                "" => "blank",
                s => s,
            };
            let suffix = format!("_is_{what}");
            (w, names::extra(&namer.cell(w.cell), &suffix, &mut used))
        })
        .collect();
    let range_of: HashMap<&[Key], String> = ranges
        .iter()
        .map(|(&cells, &r)| (cells, names::extra(&namer.table(r), "_cells", &mut used)))
        .collect();

    let mut inputs = NamedMap::new();
    let mut exprs = NamedMap::new();
    let mut grid = NamedMap::new();
    let mut names = IndexMap::new();
    for &k in &keys {
        let name = node_of[&k].clone();
        match &state[&k] {
            State::Input(v) => {
                inputs.insert(name.clone(), v.clone());
            }
            _ => {
                let t = ok(&k).expect("converted cells translate");
                let mut text = String::new();
                for p in &t.pieces {
                    match p {
                        Piece::Text(s) => text.push_str(s),
                        Piece::Cell(c) => text.push_str(&node_of[c]),
                        Piece::Cells(_, cells) if range_of.contains_key(cells.as_slice()) => {
                            text.push_str(&range_of[cells.as_slice()]);
                        }
                        Piece::Cells(_, cells) => {
                            for (i, c) in cells.iter().enumerate() {
                                if i > 0 {
                                    text.push_str(", ");
                                }
                                text.push_str(&node_of[c]);
                            }
                        }
                        Piece::Table(r, _) => text.push_str(&table_of[r]),
                        Piece::Switch(w) => text.push_str(&switch_of[w]),
                        Piece::Keys(r, _) => text.push_str(&keys_of[r]),
                        Piece::Mask(_, bits) => text.push_str(&mask_of[bits.as_slice()]),
                    }
                }
                exprs.insert(name.clone(), text);
            }
        }
        if k.0 == main {
            grid.insert(workbook::a1(k.1), name.clone());
        }
        names.insert(display(book, k), name);
    }
    for (r, refs) in &tables {
        let name = table_of[r].clone();
        let values = translate::table_input(book, *r);
        let value = if refs.is_empty() && !text_tables.contains(r) {
            InputValue::Table(values)
        } else {
            let cell = |row: usize, col: usize, v: f64| {
                let k = (r.sheet, (r.from.0 + row as u32, r.from.1 + col as u32));
                if refs.contains(&k) {
                    TableCell::Node(node_of[&k].clone())
                } else if let (true, Data::String(text)) =
                    (text_tables.contains(r), book.sheets[k.0].value(k.1))
                {
                    TableCell::Text { text: text.clone() }
                } else {
                    TableCell::Number(v)
                }
            };
            InputValue::RefTable(
                values
                    .into_iter()
                    .enumerate()
                    .map(|(i, row)| {
                        row.into_iter()
                            .enumerate()
                            .map(|(j, v)| cell(i, j, v))
                            .collect()
                    })
                    .collect(),
            )
        };
        inputs.insert(name.clone(), value);
        let range = format!(
            "{}:{}",
            display(book, (r.sheet, r.from)),
            workbook::a1(r.to)
        );
        names.insert(range, name);
    }
    let mut missing = false;
    for (r, refs) in &keys_tables {
        let rows = (r.from.0..=r.to.0)
            .map(|row| {
                (r.from.1..=r.to.1)
                    .map(|col| {
                        let k = (r.sheet, (row, col));
                        if refs.contains(&k) {
                            return TableCell::Node(node_of[&k].clone());
                        }
                        match book.sheets[r.sheet].value(k.1) {
                            v @ (Data::Int(_) | Data::Float(_) | Data::DateTime(_)) => {
                                TableCell::Number(translate::number_of(v).unwrap_or(0.0))
                            }
                            _ => {
                                missing = true;
                                TableCell::Node(non_numeric.clone())
                            }
                        }
                    })
                    .collect()
            })
            .collect();
        inputs.insert(keys_of[r].clone(), InputValue::RefTable(rows));
    }
    if missing {
        exprs.insert(non_numeric.clone(), "NA()".to_string());
    }
    for (bits, name) in &mask_of {
        let list = bits.iter().map(|&b| f64::from(u8::from(b))).collect();
        inputs.insert(name.clone(), InputValue::Vector(list));
    }
    for w in &switches {
        inputs.insert(switch_of[w].clone(), InputValue::Bool(w.on));
    }
    // An aggregate's range: one row of its cells, read as a list (e33).
    for (&cells, &r) in &ranges {
        let name = range_of[cells].clone();
        let row = cells
            .iter()
            .map(|c| TableCell::Node(node_of[c].clone()))
            .collect();
        inputs.insert(name.clone(), InputValue::RefTable(vec![row]));
        let range = format!(
            "{}:{}",
            display(book, (r.sheet, r.from)),
            workbook::a1(r.to)
        );
        names.entry(range).or_insert(name);
    }
    let model_outputs = outputs
        .iter()
        .filter_map(|k| node_of.get(k))
        .map(|n| (n.clone(), Output::default()))
        .collect();

    let mut summary = Summary {
        formula_cells: formulas.len(),
        ..Summary::default()
    };
    let mut cells = Vec::new();
    for &k in &visited {
        let formula = formulas.get(&k).map(|(f, _)| format!("={f}"));
        let entry = |status, reason, cycle: &[Key]| ReportEntry {
            cell: display(book, k),
            formula: formula.clone(),
            status,
            reason,
            node: node_of.get(&k).cloned(),
            cycle: cycle.iter().map(|&m| display(book, m)).collect(),
        };
        match &state[&k] {
            State::Ok if cycle_of.contains_key(&k) => {
                summary.approximated += 1;
                cells.push(entry(
                    Status::Approximated,
                    Reason::IteratedToTolerance,
                    &cycle_of[&k],
                ));
            }
            State::Ok => {
                let notes: Vec<&Note> = ok(&k)
                    .expect("converted cells translate")
                    .notes
                    .iter()
                    .filter(|n| !matches!(n, Note::NumberAsText(_) | Note::TextTable(_)))
                    .collect();
                // One entry per cell: the first approximation, else the first folding.
                let note = notes
                    .iter()
                    .find(|n| note_status(n) == Status::Approximated)
                    .or(notes.first())
                    .copied();
                match note {
                    None => summary.converted += 1,
                    Some(n) => {
                        let status = note_status(n);
                        let reason = match n {
                            Note::NotAvailable => Reason::NotAvailableAsNan,
                            Note::RefAsMissing => Reason::RefAsMissing,
                            Note::DisplayText => Reason::DisplayTextAsZero,
                            Note::UnsortedAsExact => Reason::UnsortedLookupAsExact,
                            Note::Switch(w) => Reason::TextSwitch {
                                cell: display(book, w.cell),
                                text: match book.sheets[w.cell.0].value(w.cell.1) {
                                    Data::Empty => String::new(),
                                    v => v.to_string(),
                                },
                                input: switch_of[w].clone(),
                            },
                            Note::TextLookup { key, found } => Reason::TextLookup {
                                key: key.clone(),
                                cell: display(book, *found),
                            },
                            Note::TextCriterion(c) => Reason::TextCriterion {
                                criterion: c.clone(),
                            },
                            Note::UnreachableBranch { cell, text } => Reason::UnreachableBranch {
                                cell: display(book, *cell),
                                text: text.clone(),
                            },
                            Note::NumberAsText(_) | Note::TextTable(_) => {
                                unreachable!("filtered out")
                            }
                        };
                        if status == Status::Approximated {
                            summary.approximated += 1;
                        } else {
                            summary.folded += 1;
                        }
                        cells.push(entry(status, reason, &[]));
                    }
                }
            }
            State::Presentation => {
                summary.presentation += 1;
                cells.push(entry(Status::Presentation, Reason::PresentationText, &[]));
            }
            State::Refused { reason, cycle } => {
                if formula.is_some() {
                    summary.refused += 1;
                }
                cells.push(entry(Status::Refused, reason.clone(), cycle));
            }
            State::Input(_) | State::Pending => {}
        }
    }
    summary.not_imported = formulas.keys().filter(|k| !visited.contains(k)).count();

    let stem = path.file_stem().map_or("imported workbook".into(), |s| {
        s.to_string_lossy().into_owned()
    });
    let model = Model {
        schema: SCHEMA_V0.into(),
        name: stem,
        description: None,
        units: None,
        settings: Settings {
            // Iterate from the workbook's last values, as Excel does.
            iteration: (!cycle_of.is_empty()).then(|| Iteration {
                initial: cycle_of
                    .keys()
                    .filter_map(|k| {
                        let v = translate::number_of(book.sheets[k.0].value(k.1))?;
                        (v != 0.0 && v.is_finite()).then(|| (node_of[k].clone(), v))
                    })
                    .collect(),
                ..book.iteration.clone()
            }),
            ..Settings::default()
        },
        timeline: None,
        inputs,
        assumptions: NamedMap::new(),
        correlations: None,
        formulas: exprs,
        outputs: model_outputs,
        decisions: NamedMap::new(),
        optimize: None,
        decision_tree: None,
        data: NamedMap::new(),
        forecasts: NamedMap::new(),
        estimates: NamedMap::new(),
        scenarios: NamedMap::new(),
        grid: (!grid.is_empty()).then(|| Grid {
            sheet: book.sheets[main].name.clone(),
            cells: grid,
        }),
        meta: None,
    };
    let report = ImportReport {
        workbook: path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
        summary,
        cells,
        names,
    };
    (model, report, node_of)
}

fn note_status(n: &Note) -> Status {
    match n {
        Note::NotAvailable | Note::RefAsMissing | Note::DisplayText | Note::UnsortedAsExact => {
            Status::Approximated
        }
        Note::Switch(..)
        | Note::TextLookup { .. }
        | Note::TextCriterion(_)
        | Note::UnreachableBranch { .. } => Status::Folded,
        Note::NumberAsText(_) | Note::TextTable(_) => unreachable!("not reported"),
    }
}

/// Tarjan's strongly connected components, iterative; each component is emitted after every
/// component it has edges to.
fn sccs(nodes: &[Key], edges: &HashMap<Key, Vec<Key>>) -> Vec<Vec<Key>> {
    let mut index: HashMap<Key, usize> = HashMap::new();
    let mut low: HashMap<Key, usize> = HashMap::new();
    let mut on_stack: HashSet<Key> = HashSet::new();
    let mut stack: Vec<Key> = Vec::new();
    let mut out = Vec::new();
    for &root in nodes {
        if index.contains_key(&root) {
            continue;
        }
        let visit = |v: Key, index: &mut HashMap<Key, usize>, low: &mut HashMap<Key, usize>| {
            let n = index.len();
            index.insert(v, n);
            low.insert(v, n);
        };
        visit(root, &mut index, &mut low);
        stack.push(root);
        on_stack.insert(root);
        let mut calls: Vec<(Key, usize)> = vec![(root, 0)];
        while let Some(&(v, i)) = calls.last() {
            let succ = &edges[&v];
            if i < succ.len() {
                calls.last_mut().expect("non-empty").1 += 1;
                let w = succ[i];
                if !index.contains_key(&w) {
                    visit(w, &mut index, &mut low);
                    stack.push(w);
                    on_stack.insert(w);
                    calls.push((w, 0));
                } else if on_stack.contains(&w) {
                    let m = low[&v].min(index[&w]);
                    low.insert(v, m);
                }
                continue;
            }
            calls.pop();
            if let Some(&(u, _)) = calls.last() {
                let m = low[&u].min(low[&v]);
                low.insert(u, m);
            }
            if low[&v] == index[&v] {
                let mut comp = Vec::new();
                loop {
                    let w = stack.pop().expect("v is on the stack");
                    on_stack.remove(&w);
                    comp.push(w);
                    if w == v {
                        break;
                    }
                }
                out.push(comp);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_come_precedents_first() {
        let k = |i: u32| (0, (i, 0));
        // 0 → 1 → 2 → 1 (cycle {1, 2}), 0 → 3
        let edges: HashMap<Key, Vec<Key>> = [
            (k(0), vec![k(1), k(3)]),
            (k(1), vec![k(2)]),
            (k(2), vec![k(1)]),
            (k(3), vec![]),
        ]
        .into_iter()
        .collect();
        let comps = sccs(&[k(0), k(1), k(2), k(3)], &edges);
        let pos = |x: Key| comps.iter().position(|c| c.contains(&x)).unwrap();
        assert_eq!(comps.len(), 3);
        assert!(pos(k(1)) < pos(k(0)) && pos(k(3)) < pos(k(0)));
        assert_eq!(comps[pos(k(1))].len(), 2);
    }
}
