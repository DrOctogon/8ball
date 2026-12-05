//! Uncertain cells: imported inputs that become assumptions under the user's name, with the
//! user's distribution. The name matters beyond display: sampling streams are keyed by node name.

use std::collections::{HashMap, HashSet};
use std::str::FromStr;

use eightball_formula::Program;
use eightball_model::validate::is_valid_identifier;
use eightball_model::{Assumption, Bounds, Distribution, Model, Param, Severity, validate};
use serde::Deserialize;

use crate::translate::Key;
use crate::workbook;
use crate::{CellRef, ImportError, ImportReport};

/// A cell to import as an assumption. Written inline as `Sheet!A1=name:{distribution}`; in a
/// YAML/JSON list as `{cell, name, dist, truncate}`. A distribution parameter may name another
/// cell (`mean: Sheet!B4`, or `mean: B4` on the same sheet), which is imported as an input.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Uncertain {
    /// A constant cell that an imported formula reads.
    pub cell: CellRef,
    /// The assumption's node name.
    pub name: String,
    pub dist: Distribution,
    #[serde(default)]
    pub truncate: Option<Bounds>,
}

impl FromStr for Uncertain {
    type Err = ImportError;

    /// `Sheet!A1=name:{type: normal, mean: 15000, sd: 1000}` (the distribution in YAML).
    fn from_str(s: &str) -> Result<Self, ImportError> {
        let bad = |why: &str| {
            ImportError::Uncertain(format!(
                "invalid uncertain cell '{s}': {why} (expected Sheet!A1=name:{{type: normal, mean: 15000, sd: 1000}})"
            ))
        };
        let (cell, rest) = s.split_once('=').ok_or_else(|| bad("no '='"))?;
        let (name, dist) = rest
            .split_once(':')
            .ok_or_else(|| bad("no ':' after the name"))?;
        let dist = serde_saphyr::from_str(dist.trim()).map_err(|e| bad(&e.to_string()))?;
        Ok(Uncertain {
            cell: cell.trim().parse()?,
            name: name.trim().to_string(),
            dist,
            truncate: None,
        })
    }
}

impl Uncertain {
    /// A YAML or JSON list of `{cell, name, dist, truncate}`.
    pub fn parse_list(text: &str) -> Result<Vec<Uncertain>, ImportError> {
        serde_saphyr::from_str(text)
            .map_err(|e| ImportError::Uncertain(format!("invalid list of uncertain cells: {e}")))
    }

    /// The cell a distribution parameter names, if it names one.
    fn parameter_cell(&self, param: &Param) -> Option<CellRef> {
        let Param::Expr(e) = param else { return None };
        // Node names never look like cells (see names.rs), so a cell-like parameter is a cell.
        e.parse().ok().or_else(|| {
            let (row, col) = workbook::parse_a1(e.trim())?;
            Some(CellRef {
                sheet: self.cell.sheet.clone(),
                row,
                col,
            })
        })
    }
}

fn error(cell: &CellRef, message: impl std::fmt::Display) -> ImportError {
    ImportError::Uncertain(format!("cannot mark {cell} uncertain: {message}"))
}

/// The uncertain cells of an import, checked against the workbook.
pub(crate) struct Marks<'a> {
    list: &'a [Uncertain],
    /// Marked cell → the user's name; the importer names these nodes so.
    pub names: HashMap<Key, String>,
    /// Cells distribution parameters name; imported like outputs' precedents.
    pub params: Vec<Key>,
}

impl<'a> Marks<'a> {
    pub fn new(
        list: &'a [Uncertain],
        key: impl Fn(&CellRef) -> Result<Key, ImportError>,
        is_formula: impl Fn(Key) -> bool,
    ) -> Result<Self, ImportError> {
        let mut names = HashMap::new();
        let mut taken = HashSet::new();
        let mut params = Vec::new();
        for u in list {
            let k = key(&u.cell)?;
            if !is_valid_identifier(&u.name) {
                return Err(error(&u.cell, format!("'{}' is not a valid name", u.name)));
            }
            if !taken.insert(u.name.to_lowercase()) {
                return Err(error(
                    &u.cell,
                    format!("the name '{}' is given twice", u.name),
                ));
            }
            if is_formula(k) {
                return Err(error(&u.cell, "it is a formula cell, not a constant"));
            }
            if names.insert(k, u.name.clone()).is_some() {
                return Err(error(&u.cell, "the cell is marked twice"));
            }
            for (_, p) in u.dist.params() {
                if let Some(c) = u.parameter_cell(p) {
                    params.push(key(&c)?);
                }
            }
        }
        Ok(Marks {
            list,
            names,
            params,
        })
    }

    /// Turn the marked inputs of a built model into assumptions. The marked nodes already carry
    /// the user's names; parameter cells are referenced by their nodes.
    pub fn apply(&self, model: &mut Model, report: &ImportReport) -> Result<(), ImportError> {
        if self.list.is_empty() {
            return Ok(());
        }
        let not_imported = |cell: &str| match report.cells.iter().find(|e| e.cell == cell) {
            Some(e) => format!("{cell} is not imported ({})", e.reason),
            None => format!("no imported formula reads {cell}"),
        };
        for u in self.list {
            let cell = u.cell.to_string();
            if !report.names.contains_key(&cell) {
                return Err(error(&u.cell, not_imported(&cell)));
            }
            if let Some((other, _)) = report
                .names
                .iter()
                .find(|(c, n)| **c != cell && n.eq_ignore_ascii_case(&u.name))
            {
                return Err(error(
                    &u.cell,
                    format!("the name '{}' is already the node of {other}", u.name),
                ));
            }
            let mut dist = serde_json::to_value(&u.dist).expect("distribution serializes");
            for (field, p) in u.dist.params() {
                if let Some(c) = u.parameter_cell(p) {
                    let node = report.names.get(&c.to_string()).ok_or_else(|| {
                        error(
                            &u.cell,
                            format!("{field}: {}", not_imported(&c.to_string())),
                        )
                    })?;
                    dist[field] = node.clone().into();
                }
            }
            if model.inputs.shift_remove(&u.name).is_none() {
                return Err(error(&u.cell, "it is not an imported input"));
            }
            model.assumptions.insert(
                u.name.clone(),
                Assumption {
                    label: None,
                    dist: Some(serde_json::from_value(dist).expect("node names are parameters")),
                    truncate: u.truncate.clone(),
                    from_forecast: None,
                    from_estimate: None,
                    per_period: false,
                    process: None,
                },
            );
        }

        // Invalid distribution parameters: the model's own checks, on the assumptions.
        let mut diags = validate(model);
        if diags.iter().all(|d| d.severity != Severity::Error) {
            diags.extend(Program::compile(model).err().unwrap_or_default());
        }
        let problem = diags.iter().find_map(|d| {
            let name = d.path.strip_prefix("assumptions.")?.split('.').next()?;
            let u = self.list.iter().find(|u| u.name == name)?;
            (d.severity == Severity::Error).then(|| error(&u.cell, d))
        });
        problem.map_or(Ok(()), Err)
    }
}
