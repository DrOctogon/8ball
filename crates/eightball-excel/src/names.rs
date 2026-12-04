//! Node names for cells: the defined name of a single cell, else the nearest text label to the
//! left in the same row, else `<sheet>_<A1>`; other sheets' names get the sheet slug as prefix.
//! Names are at most 40 characters and de-duplicated after truncation.

use std::collections::{HashMap, HashSet};

use calamine::Data;
use eightball_model::validate::is_valid_identifier;

use crate::translate::{Key, Names};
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

/// Name every cell in `keys` (sorted, distinct); `main` is the outputs' sheet.
pub(crate) fn assign(
    book: &Book,
    defined: &Names,
    keys: &[Key],
    main: usize,
) -> HashMap<Key, String> {
    // A defined name that refers to exactly one cell names that cell.
    let mut by_cell: HashMap<Key, &str> = HashMap::new();
    let mut sorted: Vec<_> = book.names.iter().map(|(n, _)| n.as_str()).collect();
    sorted.sort_unstable();
    for n in sorted {
        if let Some(Some(r)) = defined.get(&n.to_lowercase())
            && r.from == r.to
            && !n.starts_with("_xlnm")
        {
            by_cell.entry((r.sheet, r.from)).or_insert(n);
        }
    }
    let bases: Vec<String> = keys
        .iter()
        .map(|&k| {
            if let Some(n) = by_cell.get(&k) {
                return if is_valid_identifier(n) && n.len() <= MAX_LEN {
                    (*n).to_string()
                } else {
                    slug(n)
                };
            }
            let sheet = &book.sheets[k.0].name;
            match label(book, k) {
                Some(l) if k.0 == main => slug(l),
                Some(l) => {
                    let prefix: String = slug(sheet).chars().take(SHEET_PREFIX_LEN).collect();
                    format!("{}_{}", prefix.trim_end_matches('_'), slug(l))
                }
                None => slug(&format!("{sheet}_{}", a1(k.1))),
            }
        })
        .collect();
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
