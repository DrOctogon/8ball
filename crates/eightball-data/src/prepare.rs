//! Data preparation: the `prepare:` steps of a data entry, applied in order to a loaded table.
//! Each step kind matches pandas (`oracles/gen_prepare.py`). Expressions are 8ball formulas
//! evaluated row-wise, each column a vector of numbers (missing = NaN).

use std::cmp::Ordering;
use std::collections::HashMap;

use eightball_model::{
    AggregateColumn, AggregateHow, FillMethod, FillMissing, Filter, NamedMap, PrepareStep,
    PrepareValue, Recode,
};
use serde::Serialize;

use crate::{Cell, Column, DataError, Table};

/// Rows before and after one step (`step` is 1-based).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StepRows {
    pub step: usize,
    pub kind: &'static str,
    pub rows_in: usize,
    pub rows_out: usize,
}

/// Apply `steps` in order. Errors name the step (1-based) and its kind.
pub fn prepare(
    mut table: Table,
    steps: &[PrepareStep],
) -> Result<(Table, Vec<StepRows>), DataError> {
    let mut counts = Vec::with_capacity(steps.len());
    for (i, step) in steps.iter().enumerate() {
        let rows_in = table.rows();
        table = apply(table, step).map_err(|m| {
            DataError::Invalid(format!("prepare step {} ({}): {m}", i + 1, step.kind()))
        })?;
        counts.push(StepRows {
            step: i + 1,
            kind: step.kind(),
            rows_in,
            rows_out: table.rows(),
        });
    }
    Ok((table, counts))
}

fn apply(t: Table, step: &PrepareStep) -> Result<Table, String> {
    match step {
        PrepareStep::Compute { name, expr } => {
            let values = eval(&t, expr)?;
            let cells = values
                .into_iter()
                .map(|v| {
                    if v.is_finite() {
                        Cell::Number(v)
                    } else {
                        Cell::Empty
                    }
                })
                .collect();
            Ok(put(t, name, cells))
        }
        PrepareStep::Recode(r) => recode(t, r),
        PrepareStep::Filter(f) => filter(t, f),
        PrepareStep::Sort { by, descending } => sort(t, by, *descending),
        PrepareStep::Aggregate { by, columns } => aggregate(&t, by, columns),
        PrepareStep::PivotWider {
            id,
            names_from,
            values_from,
        } => pivot_wider(&t, id.names(), names_from, values_from),
        PrepareStep::PivotLonger {
            id,
            columns,
            names_to,
            values_to,
        } => pivot_longer(&t, id.names(), columns.as_deref(), names_to, values_to),
        PrepareStep::Rename(map) => {
            let mut t = t;
            let mut renamed = vec![];
            for (old, new) in map {
                renamed.push((idx(&t, old)?, new));
            }
            for (i, new) in renamed {
                t.columns[i].name.clone_from(new);
            }
            unique_names(&t)?;
            Ok(t)
        }
        PrepareStep::Select(cols) => {
            let columns = cols
                .iter()
                .map(|c| idx(&t, c).map(|i| t.columns[i].clone()))
                .collect::<Result<_, _>>()?;
            Ok(Table { columns })
        }
        PrepareStep::DropMissing { columns } => {
            let cols: Vec<usize> = match columns {
                Some(c) => c.iter().map(|c| idx(&t, c)).collect::<Result<_, _>>()?,
                None => (0..t.columns.len()).collect(),
            };
            let keep: Vec<usize> = (0..t.rows())
                .filter(|&r| cols.iter().all(|&c| t.columns[c].cells[r] != Cell::Empty))
                .collect();
            Ok(take(&t, &keep))
        }
        PrepareStep::FillMissing(f) => fill_missing(t, f),
    }
}

fn idx(t: &Table, name: &str) -> Result<usize, String> {
    t.columns
        .iter()
        .position(|c| c.name == name)
        .ok_or_else(|| {
            format!(
                "no column '{name}' (have: {})",
                t.columns
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
}

fn unique_names(t: &Table) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    match t.columns.iter().find(|c| !seen.insert(c.name.as_str())) {
        Some(c) => Err(format!("column '{}' would appear twice", c.name)),
        None => Ok(()),
    }
}

/// Replace column `name`, or append it.
fn put(mut t: Table, name: &str, cells: Vec<Cell>) -> Table {
    match t.columns.iter_mut().find(|c| c.name == name) {
        Some(c) => c.cells = cells,
        None => t.columns.push(Column {
            name: name.to_string(),
            cells,
        }),
    }
    t
}

fn take(t: &Table, rows: &[usize]) -> Table {
    Table {
        columns: t
            .columns
            .iter()
            .map(|c| Column {
                name: c.name.clone(),
                cells: rows.iter().map(|&r| c.cells[r].clone()).collect(),
            })
            .collect(),
    }
}

fn cell(v: &PrepareValue) -> Cell {
    match v {
        PrepareValue::Number(x) => Cell::Number(*x),
        PrepareValue::Text(s) if s.is_empty() => Cell::Empty,
        PrepareValue::Text(s) => Cell::Text(s.clone()),
    }
}

/// Mostly text (dates included): not usable in arithmetic.
fn is_text(c: &Column) -> bool {
    c.cells.iter().any(|x| *x != Cell::Empty) && c.numeric_share() < 0.5
}

/// Values of a column for numeric aggregation, refusing text.
fn numbers(c: &Column) -> Result<Vec<Option<f64>>, String> {
    c.cells
        .iter()
        .map(|x| match (x, x.number()) {
            (Cell::Empty, _) => Ok(None),
            (_, Some(v)) => Ok(Some(v)),
            (_, None) => Err(format!(
                "column '{}' has text ({:?}); use count, first or last, or recode it",
                c.name,
                x.text()
            )),
        })
        .collect()
}

/// Evaluate a formula row-wise: one value per row (NaN = missing).
fn eval(t: &Table, expr: &str) -> Result<Vec<f64>, String> {
    use eightball_formula::{Program, Val};
    // Each column is an input of a throwaway model; text columns are text inputs, which the
    // compiler refuses in calculations.
    let inputs: serde_json::Map<String, serde_json::Value> = t
        .columns
        .iter()
        .map(|c| {
            let v = if is_text(c) {
                serde_json::json!("text")
            } else {
                serde_json::json!(0.0)
            };
            (c.name.clone(), v)
        })
        .collect();
    let model: eightball_model::Model = serde_json::from_value(serde_json::json!({
        "schema": eightball_model::SCHEMA_V0, "name": "prepare", "inputs": inputs,
    }))
    .map_err(|e| e.to_string())?;
    let program = Program::compile(&model).map_err(|d| {
        d.iter()
            .map(|x| x.message.clone())
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let e = program
        .compile_expr(expr)
        .map_err(|e| format!("{} in `{expr}`", e.message))?;
    let n = t.rows();
    let env: Vec<Val> = program
        .nodes
        .iter()
        .map(
            |node| match t.columns.iter().find(|c| c.name == node.name) {
                Some(c) => Val::Trials(
                    c.numbers()
                        .into_iter()
                        .map(|v| v.unwrap_or(f64::NAN))
                        .collect(),
                ),
                None => Val::Const(f64::NAN),
            },
        )
        .collect();
    Ok(program.eval(&e, &env, n).to_trials(n))
}

fn recode(t: Table, r: &Recode) -> Result<Table, String> {
    let c = &t.columns[idx(&t, &r.column)?];
    let unmatched = |x: &Cell, keep: bool| match (&r.default, keep) {
        (Some(d), _) => cell(d),
        (None, true) => x.clone(),
        (None, false) => Cell::Empty,
    };
    let cells = c
        .cells
        .iter()
        .map(|x| {
            if *x == Cell::Empty {
                return Ok(Cell::Empty);
            }
            match (&r.map, &r.bins) {
                (Some(map), _) => Ok(map.get(&x.text()).map_or_else(|| unmatched(x, true), cell)),
                (None, Some(edges)) => {
                    let bin = x
                        .number()
                        .and_then(|v| edges.windows(2).position(|w| w[0] < v && v <= w[1]));
                    Ok(match bin.and_then(|i| r.labels.get(i)) {
                        Some(l) => cell(l),
                        None => unmatched(x, false),
                    })
                }
                (None, None) => Err("give either `map` or `bins`".to_string()),
            }
        })
        .collect::<Result<_, _>>()?;
    let name = r.name.as_deref().unwrap_or(&r.column).to_string();
    Ok(put(t, &name, cells))
}

fn filter(t: Table, f: &Filter) -> Result<Table, String> {
    let keep: Vec<usize> = match (&f.expr, &f.column) {
        (Some(expr), _) => eval(&t, expr)?
            .iter()
            .enumerate()
            .filter(|(_, v)| **v != 0.0 && !v.is_nan())
            .map(|(r, _)| r)
            .collect(),
        (None, Some(column)) => {
            let c = &t.columns[idx(&t, column)?];
            let text = |v: &PrepareValue| cell(v).text();
            let (wanted, keep_matches): (Vec<String>, bool) =
                match (&f.equals, &f.one_of, &f.not_in) {
                    (Some(v), None, None) => (vec![text(v)], true),
                    (None, Some(l), None) => (l.iter().map(text).collect(), true),
                    (None, None, Some(l)) => (l.iter().map(text).collect(), false),
                    _ => return Err("give one of `equals`, `in` or `not_in`".into()),
                };
            (0..t.rows())
                .filter(|&r| {
                    let x = &c.cells[r];
                    *x != Cell::Empty && wanted.contains(&x.text()) == keep_matches
                })
                .collect()
        }
        (None, None) => return Err("give `expr` or `column`".into()),
    };
    Ok(take(&t, &keep))
}

/// Sort/group key of a cell: numbers (parsed from text too), text, or missing.
#[derive(Debug, Clone, PartialEq)]
enum Key {
    Num(f64),
    Text(String),
    Missing,
}

impl Key {
    fn of(x: &Cell) -> Key {
        match (x, x.number()) {
            (Cell::Empty, _) => Key::Missing,
            (_, Some(v)) => Key::Num(v),
            (_, None) => Key::Text(x.text()),
        }
    }

    /// Hashable identity: equal numbers group together however they are written.
    fn id(&self) -> String {
        match self {
            // `+ 0.0` folds -0 into 0.
            Key::Num(v) => format!("n{}", v + 0.0),
            Key::Text(s) => format!("t{s}"),
            Key::Missing => String::new(),
        }
    }
}

fn sort(t: Table, by: &[String], descending: bool) -> Result<Table, String> {
    let keys: Vec<Vec<Key>> = by
        .iter()
        .map(|b| idx(&t, b).map(|i| t.columns[i].cells.iter().map(Key::of).collect()))
        .collect::<Result<_, _>>()?;
    let cmp = |a: &Key, b: &Key| -> Ordering {
        let o = match (a, b) {
            (Key::Missing, Key::Missing) => return Ordering::Equal,
            // Missing last in either direction (pandas na_position="last").
            (Key::Missing, _) => return Ordering::Greater,
            (_, Key::Missing) => return Ordering::Less,
            (Key::Num(x), Key::Num(y)) => x.total_cmp(y),
            (Key::Num(_), Key::Text(_)) => Ordering::Less,
            (Key::Text(_), Key::Num(_)) => Ordering::Greater,
            (Key::Text(x), Key::Text(y)) => x.cmp(y),
        };
        if descending { o.reverse() } else { o }
    };
    let mut order: Vec<usize> = (0..t.rows()).collect();
    // Stable: ties keep file order.
    order.sort_by(|&a, &b| {
        keys.iter()
            .map(|k| cmp(&k[a], &k[b]))
            .find(|o| o.is_ne())
            .unwrap_or(Ordering::Equal)
    });
    Ok(take(&t, &order))
}

/// Row groups by the key columns, in first-seen order.
#[allow(clippy::needless_range_loop)] // `r` indexes every key column, not one slice
fn groups(t: &Table, cols: &[usize]) -> Vec<Vec<usize>> {
    let mut index: HashMap<Vec<String>, usize> = HashMap::new();
    let mut out: Vec<Vec<usize>> = vec![];
    for r in 0..t.rows() {
        let key = cols
            .iter()
            .map(|&c| Key::of(&t.columns[c].cells[r]).id())
            .collect();
        let g = *index.entry(key).or_insert_with(|| {
            out.push(vec![]);
            out.len() - 1
        });
        out[g].push(r);
    }
    out
}

fn aggregate(
    t: &Table,
    by: &[String],
    columns: &NamedMap<AggregateColumn>,
) -> Result<Table, String> {
    let keys: Vec<usize> = by.iter().map(|b| idx(t, b)).collect::<Result<_, _>>()?;
    let groups = groups(t, &keys);
    let mut out: Vec<Column> = keys
        .iter()
        .map(|&k| Column {
            name: t.columns[k].name.clone(),
            cells: groups
                .iter()
                .map(|g| t.columns[k].cells[g[0]].clone())
                .collect(),
        })
        .collect();
    for (name, a) in columns {
        if by.contains(name) {
            return Err(format!("output column '{name}' is also a `by` column"));
        }
        let c = &t.columns[idx(t, &a.column)?];
        let filled = |g: &[usize]| -> Vec<Cell> {
            g.iter()
                .map(|&r| c.cells[r].clone())
                .filter(|x| *x != Cell::Empty)
                .collect()
        };
        let cells = match a.how {
            AggregateHow::Count => groups
                .iter()
                .map(|g| Cell::Number(filled(g).len() as f64))
                .collect(),
            AggregateHow::First => groups
                .iter()
                .map(|g| filled(g).first().cloned().unwrap_or(Cell::Empty))
                .collect(),
            AggregateHow::Last => groups
                .iter()
                .map(|g| filled(g).last().cloned().unwrap_or(Cell::Empty))
                .collect(),
            how => {
                let nums = numbers(c)?;
                groups
                    .iter()
                    .map(|g| {
                        let mut v: Vec<f64> = g.iter().filter_map(|&r| nums[r]).collect();
                        if v.is_empty() {
                            return Cell::Empty;
                        }
                        let n = v.len() as f64;
                        Cell::Number(match how {
                            AggregateHow::Sum => v.iter().sum(),
                            AggregateHow::Mean => v.iter().sum::<f64>() / n,
                            AggregateHow::Min => v.iter().copied().fold(f64::INFINITY, f64::min),
                            AggregateHow::Max => {
                                v.iter().copied().fold(f64::NEG_INFINITY, f64::max)
                            }
                            _ => {
                                v.sort_by(f64::total_cmp);
                                let m = v.len() / 2;
                                if v.len() % 2 == 1 {
                                    v[m]
                                } else {
                                    (v[m - 1] + v[m]) / 2.0
                                }
                            }
                        })
                    })
                    .collect()
            }
        };
        out.push(Column {
            name: name.clone(),
            cells,
        });
    }
    let t = Table { columns: out };
    unique_names(&t)?;
    Ok(t)
}

fn pivot_wider(
    t: &Table,
    id: &[String],
    names_from: &str,
    values_from: &str,
) -> Result<Table, String> {
    let ids: Vec<usize> = id.iter().map(|c| idx(t, c)).collect::<Result<_, _>>()?;
    let (nc, vc) = (idx(t, names_from)?, idx(t, values_from)?);
    let rows = groups(t, &ids);
    let mut names: Vec<String> = vec![];
    let mut wide: Vec<Vec<Cell>> = vec![];
    let mut seen = std::collections::HashSet::new();
    for (g, members) in rows.iter().enumerate() {
        for &r in members {
            let name = t.columns[nc].cells[r].text();
            if name.is_empty() {
                return Err(format!(
                    "row {} has no value in names_from column '{names_from}'",
                    r + 1
                ));
            }
            let j = match names.iter().position(|n| *n == name) {
                Some(j) => j,
                None => {
                    names.push(name.clone());
                    wide.push(vec![Cell::Empty; rows.len()]);
                    names.len() - 1
                }
            };
            if !seen.insert((j, g)) {
                return Err(format!(
                    "more than one '{values_from}' for '{name}' at row {} of the same id",
                    r + 1
                ));
            }
            wide[j][g] = t.columns[vc].cells[r].clone();
        }
    }
    let mut columns: Vec<Column> = ids
        .iter()
        .map(|&k| Column {
            name: t.columns[k].name.clone(),
            cells: rows
                .iter()
                .map(|g| t.columns[k].cells[g[0]].clone())
                .collect(),
        })
        .collect();
    columns.extend(
        names
            .into_iter()
            .zip(wide)
            .map(|(name, cells)| Column { name, cells }),
    );
    let t = Table { columns };
    unique_names(&t)?;
    Ok(t)
}

fn pivot_longer(
    t: &Table,
    id: &[String],
    columns: Option<&[String]>,
    names_to: &str,
    values_to: &str,
) -> Result<Table, String> {
    let ids: Vec<usize> = id.iter().map(|c| idx(t, c)).collect::<Result<_, _>>()?;
    let melt: Vec<usize> = match columns {
        Some(cols) => cols.iter().map(|c| idx(t, c)).collect::<Result<_, _>>()?,
        None => (0..t.columns.len()).filter(|i| !ids.contains(i)).collect(),
    };
    if let Some(&m) = melt.iter().find(|m| ids.contains(m)) {
        return Err(format!(
            "column '{}' is both an id and a column to pivot",
            t.columns[m].name
        ));
    }
    let n = t.rows();
    let mut out: Vec<Column> = ids
        .iter()
        .map(|&k| Column {
            name: t.columns[k].name.clone(),
            cells: melt
                .iter()
                .flat_map(|_| t.columns[k].cells.iter().cloned())
                .collect(),
        })
        .collect();
    out.push(Column {
        name: names_to.to_string(),
        cells: melt
            .iter()
            .flat_map(|&m| std::iter::repeat_n(Cell::Text(t.columns[m].name.clone()), n))
            .collect(),
    });
    out.push(Column {
        name: values_to.to_string(),
        cells: melt
            .iter()
            .flat_map(|&m| t.columns[m].cells.iter().cloned())
            .collect(),
    });
    let t = Table { columns: out };
    unique_names(&t)?;
    Ok(t)
}

fn fill_missing(mut t: Table, f: &FillMissing) -> Result<Table, String> {
    let i = idx(&t, &f.column)?;
    let c = &mut t.columns[i];
    match (&f.value, f.method) {
        (Some(v), None) => {
            for x in c.cells.iter_mut().filter(|x| **x == Cell::Empty) {
                *x = cell(v);
            }
        }
        (None, Some(FillMethod::Previous)) => {
            let mut last = Cell::Empty;
            for x in &mut c.cells {
                if *x == Cell::Empty {
                    x.clone_from(&last);
                } else {
                    last = x.clone();
                }
            }
        }
        (None, Some(FillMethod::Next)) => {
            let mut next = Cell::Empty;
            for x in c.cells.iter_mut().rev() {
                if *x == Cell::Empty {
                    x.clone_from(&next);
                } else {
                    next = x.clone();
                }
            }
        }
        (None, Some(FillMethod::Mean)) => {
            let v: Vec<f64> = numbers(c)?.into_iter().flatten().collect();
            if !v.is_empty() {
                let mean = Cell::Number(v.iter().sum::<f64>() / v.len() as f64);
                for x in c.cells.iter_mut().filter(|x| **x == Cell::Empty) {
                    x.clone_from(&mean);
                }
            }
        }
        _ => return Err("give either `value` or `method`".into()),
    }
    Ok(t)
}
