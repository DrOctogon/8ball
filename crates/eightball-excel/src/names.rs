//! Node names for cells: the defined name of a single cell, else the nearest text label to the
//! left in the same row, else `<sheet>_<A1>`; other sheets' names get the sheet slug as prefix.
//! Lookup tables are named the same way from the range's defined name or its top-left cell's
//! label, else `<sheet>_<A1>_<B9>`; text switches `<switch cell's name>_is_<literal>`.
//! Names are at most 40 characters and de-duplicated after truncation.

use std::collections::{HashMap, HashSet};

use calamine::Data;
use eightball_model::validate::is_valid_identifier;

use crate::translate::{Key, Names, Rect};
use crate::workbook::{Book, a1};

pub(crate) const MAX_LEN: usize = 40;
const SHEET_PREFIX_LEN: usize = 12;

/// Lowercase `[a-z0-9]` runs joined by `_`.
pub(crate) fn slug(text: &str) -> String {
    let mut s = String::new();
    let mut gap = false;
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            if gap && !s.is_empty() {
                s.push('_');
            }
            gap = false;
            s.push(c.to_ascii_lowercase());
        } else {
            gap = true;
        }
    }
    s
}

/// `base` cut so that `base + suffix` fits in [`MAX_LEN`], made a valid 8ball identifier.
fn finish(base: &str, suffix: &str) -> String {
    let base = if base.is_empty() || base.starts_with(|c: char| c.is_ascii_digit()) {
        format!("n_{base}")
    } else {
        base.to_string()
    };
    // One character is kept in reserve for the `_` that makes a cell-like name valid.
    let room = MAX_LEN - 1 - suffix.len();
    let cut: String = base.chars().take(room).collect();
    let mut name = format!("{}{suffix}", cut.trim_end_matches('_'));
    if !is_valid_identifier(&name) {
        name.push('_');
    }
    name
}

/// The nearest text label to the left of a cell in the same row.
fn label(book: &Book, (sheet, (row, col)): Key) -> Option<&str> {
    let s = &book.sheets[sheet];
    (0..col).rev().find_map(|c| match s.value((row, c)) {
        Data::String(t)
            if !s.formulas.contains_key(&(row, c)) && t.chars().any(char::is_alphabetic) =>
        {
            Some(t.as_str())
        }
        _ => None,
    })
}

/// Base names (before de-duplication) for the nodes of one import.
pub(crate) struct Namer<'a> {
    book: &'a Book,
    /// Defined names of exactly one cell, or of exactly a table range.
    by_cell: HashMap<Key, &'a str>,
    by_range: HashMap<Rect, &'a str>,
    /// The outputs' sheet, whose names carry no sheet prefix.
    main: usize,
}

impl<'a> Namer<'a> {
    pub fn new(book: &'a Book, defined: &Names, main: usize) -> Self {
        let mut by_cell = HashMap::new();
        let mut by_range = HashMap::new();
        let mut sorted: Vec<_> = book.names.iter().map(|(n, _)| n.as_str()).collect();
        sorted.sort_unstable();
        for n in sorted {
            if let Some(Some(r)) = defined.get(&n.to_lowercase())
                && !n.starts_with("_xlnm")
            {
                if r.from == r.to {
                    by_cell.entry((r.sheet, r.from)).or_insert(n);
                } else {
                    by_range.entry(*r).or_insert(n);
                }
            }
        }
        Namer {
            book,
            by_cell,
            by_range,
            main,
        }
    }

    fn defined(n: &str) -> String {
        if is_valid_identifier(n) && n.len() <= MAX_LEN {
            n.to_string()
        } else {
            slug(n)
        }
    }

    /// The base name of the node for cell `k`.
    pub fn cell(&self, k: Key) -> String {
        match self.by_cell.get(&k) {
            Some(n) => Self::defined(n),
            None => self.labelled(k, || slug(&format!("{}_{}", self.sheet(k.0), a1(k.1)))),
        }
    }

    /// The base name of the table input for range `r`.
    pub fn table(&self, r: Rect) -> String {
        match self.by_range.get(&r) {
            Some(n) => Self::defined(n),
            None => self.labelled((r.sheet, r.from), || {
                slug(&format!(
                    "{}_{}_{}",
                    self.sheet(r.sheet),
                    a1(r.from),
                    a1(r.to)
                ))
            }),
        }
    }

    fn sheet(&self, i: usize) -> &str {
        &self.book.sheets[i].name
    }

    /// The slug of `k`'s label (prefixed with the sheet off the main sheet), else `fallback`.
    fn labelled(&self, k: Key, fallback: impl FnOnce() -> String) -> String {
        match label(self.book, k) {
            Some(l) if k.0 == self.main => slug(l),
            Some(l) => {
                let prefix: String = slug(self.sheet(k.0))
                    .chars()
                    .take(SHEET_PREFIX_LEN)
                    .collect();
                format!("{}_{}", prefix.trim_end_matches('_'), slug(l))
            }
            None => fallback(),
        }
    }
}

/// Name every cell in `keys` (sorted, distinct).
pub(crate) fn assign(namer: &Namer, keys: &[Key]) -> HashMap<Key, String> {
    let bases: Vec<String> = keys.iter().map(|&k| namer.cell(k)).collect();
    let mut count: HashMap<String, usize> = HashMap::new();
    for b in &bases {
        *count.entry(finish(b, "").to_lowercase()).or_default() += 1;
    }
    let mut used = HashSet::new();
    let mut out = HashMap::new();
    for (&k, base) in keys.iter().zip(&bases) {
        let cell = a1(k.1).to_lowercase();
        let plain = finish(base, "");
        let mut name = if count[&plain.to_lowercase()] > 1 {
            finish(base, &format!("_{cell}"))
        } else {
            plain
        };
        let mut n = 2;
        while !used.insert(name.to_lowercase()) {
            name = finish(base, &format!("_{cell}_{n}"));
            n += 1;
        }
        out.insert(k, name);
    }
    out
}

/// A name for a node that is not a cell (a table, a switch): `base` cut to fit before `suffix`,
/// distinct from every name in `used` (lowercase), which it joins.
pub(crate) fn extra(base: &str, suffix: &str, used: &mut HashSet<String>) -> String {
    let mut name = finish(base, suffix);
    let mut n = 2;
    while !used.insert(name.to_lowercase()) {
        name = finish(base, &format!("{suffix}_{n}"));
        n += 1;
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_valid_identifiers_of_at_most_40_characters() {
        assert_eq!(slug("Profit or loss / month ($)"), "profit_or_loss_month");
        for (base, suffix) in [
            ("", ""),
            ("2019 revenue", ""),
            ("ab12", ""),
            ("true", ""),
            (&"x".repeat(60), "_ab1234_17"),
        ] {
            let n = finish(&slug(base), suffix);
            assert!(is_valid_identifier(&n), "{n}");
            assert!(n.len() <= MAX_LEN, "{n}");
        }
    }
}
