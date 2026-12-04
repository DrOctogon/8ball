//! The import: translate every formula cell, walk the outputs' precedents, refuse cycles and
//! everything that depends on a refused cell, name the nodes, and build the model and report.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use calamine::Data;
use eightball_formula::Program;
use eightball_model::{
    Grid, InputValue, Model, NamedMap, Output, SCHEMA_V0, Settings, Severity, validate,
};
use indexmap::IndexMap;
use ironcalc_base::expressions::parser::new_parser_english;

use crate::translate::{self, Key, Names, Piece, Translation};
use crate::workbook::{self, Book, Special};
use crate::{ImportError, ImportOptions, ImportReport, Reason, ReportEntry, Status, Summary};

type Formulas = HashMap<Key, (String, Result<Translation, Reason>)>;

/// Import a workbook as an 8ball model plus a report of every cell that does not convert
/// exactly. The model passes `eightball_model::validate` and compiles. See the crate docs.
pub fn import(path: &Path, options: &ImportOptions) -> Result<(Model, ImportReport), ImportError> {
    let book = workbook::read(path)?;
    if book.sheets.is_empty() {
        return Err(ImportError::NoWorksheets);
    }
    let sheet_index = |name: &str| {
        book.sheets
            .iter()
            .position(|s| s.name == name)
            .ok_or_else(|| ImportError::UnknownSheet(name.to_string()))
    };
    let mut parser = new_parser_english(
        book.sheets.iter().map(|s| s.name.clone()).collect(),
        vec![],
        HashMap::new(),
    );
    let defined = translate::defined_names(&book, &mut parser);
    let mut formulas = Formulas::new();
    for (i, sheet) in book.sheets.iter().enumerate() {
        for (&p, f) in &sheet.formulas {
            let t = match sheet.special.get(&p) {
                Some(Special::Array) => Err(Reason::ArrayFormula),
                Some(Special::DataTable) => Err(Reason::DataTable),
                None => translate::translate(&book, &defined, &mut parser, i, p, f),
            };
            formulas.insert((i, p), (f.clone(), t));
        }
    }

    let default_sheet = match &options.sheet {
        Some(s) => sheet_index(s)?,
        None => 0,
    };
    let mut outputs: Vec<Key> = Vec::new();
    if options.outputs.is_empty() {
        let read: HashSet<Key> = formulas
            .iter()
            .filter_map(|(k, (_, t))| Some((k, t.as_ref().ok()?)))
            .flat_map(|(k, t)| t.cells().filter(move |p| p != k))
            .collect();
        let mut unread: Vec<Key> = formulas
            .keys()
            .filter(|k| k.0 == default_sheet && !read.contains(k))
            .copied()
            .collect();
        unread.sort_unstable();
        outputs = unread;
    } else {
        for c in &options.outputs {
            let k = (sheet_index(&c.sheet)?, (c.row, c.col));
            if !outputs.contains(&k) {
                outputs.push(k);
            }
        }
    }
    let main = outputs.first().map_or(default_sheet, |k| k.0);

    // Formulas the engine rejects are refused and the import is redone without them.
    let mut forced: HashMap<Key, Reason> = HashMap::new();
    loop {
        let (model, report, node_of) =
            build(path, &book, &defined, &formulas, &outputs, main, &forced);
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
                progressed |= forced.insert(k, Reason::RejectedByEngine).is_none();
            }
        }
        if !progressed {
            let msgs: Vec<String> = diags.iter().map(|d| d.to_string()).collect();
            return Err(ImportError::InvalidModel(msgs.join("; ")));
        }
    }
}

enum State {
    Pending,
    Ok { approximated: bool },
    Input(InputValue),
    Refused { reason: Reason, cycle: Vec<Key> },
}

fn display(book: &Book, k: Key) -> String {
    format!("{}!{}", book.sheets[k.0].name, workbook::a1(k.1))
}

fn build(
    path: &Path,
    book: &Book,
    defined: &Names,
    formulas: &Formulas,
    outputs: &[Key],
    main: usize,
    forced: &HashMap<Key, Reason>,
) -> (Model, ImportReport, HashMap<Key, String>) {
    let ok = |k: &Key| -> Option<&Translation> {
        match formulas.get(k) {
            Some((_, Ok(t))) if !forced.contains_key(k) => Some(t),
            _ => None,
        }
    };

    // Precedent closure of the outputs; refused formulas are not walked further.
    let mut visited = BTreeSet::new();
    let mut stack = outputs.to_vec();
    while let Some(k) = stack.pop() {
        if visited.insert(k)
            && let Some(t) = ok(&k)
        {
            stack.extend(t.cells());
        }
    }

    let mut state: HashMap<Key, State> = HashMap::new();
    for &k in &visited {
        let s = match formulas.get(&k) {
            Some((_, Err(r))) => State::Refused {
                reason: r.clone(),
                cycle: vec![],
            },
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
                Data::String(_) | Data::DateTimeIso(_) | Data::DurationIso(_) => State::Refused {
                    reason: Reason::TextNotYetSupported,
                    cycle: vec![],
                },
                Data::Error(_) => State::Refused {
                    reason: Reason::ErrorValue,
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
    for comp in sccs(&pending, &edges) {
        let k = comp[0];
        if comp.len() > 1 || edges[&k].contains(&k) {
            let mut members = comp.clone();
            members.sort_unstable();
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
        let t = ok(&k).expect("pending cells translate");
        let refused = t
            .cells()
            .find(|p| matches!(state.get(p), Some(State::Refused { .. })));
        let s = match refused {
            Some(p) => State::Refused {
                reason: Reason::DependsOnRefused(display(book, p)),
                cycle: vec![],
            },
            None => State::Ok {
                approximated: t.approximated,
            },
        };
        state.insert(k, s);
    }

    // Nodes: converted formulas, the constants they read, and constant outputs.
    let mut needed: BTreeSet<Key> = BTreeSet::new();
    for (&k, s) in &state {
        match s {
            State::Ok { .. } => {
                needed.insert(k);
                for p in ok(&k).into_iter().flat_map(Translation::cells) {
                    needed.insert(p);
                }
            }
            State::Input(_) if outputs.contains(&k) => {
                needed.insert(k);
            }
            _ => {}
        }
    }
    let keys: Vec<Key> = needed.into_iter().collect();
    let node_of = crate::names::assign(book, defined, &keys, main);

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
                let text: String = t
                    .pieces
                    .iter()
                    .map(|p| match p {
                        Piece::Text(s) => s.as_str(),
                        Piece::Cell(c) => node_of[c].as_str(),
                    })
                    .collect();
                exprs.insert(name.clone(), text);
            }
        }
        if k.0 == main {
            grid.insert(workbook::a1(k.1), name.clone());
        }
        names.insert(display(book, k), name);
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
            State::Ok { approximated: true } => {
                summary.approximated += 1;
                cells.push(entry(Status::Approximated, Reason::NotAvailableAsNan, &[]));
            }
            State::Ok { .. } => summary.converted += 1,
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
        settings: Settings::default(),
        timeline: None,
        inputs,
        assumptions: NamedMap::new(),
        correlations: None,
        formulas: exprs,
        outputs: model_outputs,
        decisions: NamedMap::new(),
        optimize: None,
        data: NamedMap::new(),
        forecasts: NamedMap::new(),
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
