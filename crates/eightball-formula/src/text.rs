//! Text values: categories per value, one id per trial, and the text functions.

use std::collections::HashMap;
use std::sync::Arc;

use crate::func::{Func, plain_number};
use crate::program::Val;

/// The id of a trial whose text is an error (Excel's #VALUE!, #N/A).
pub const TEXT_ERROR: u32 = u32::MAX;

/// An argument in one trial, as text functions read it.
#[derive(Clone, Copy)]
enum Piece<'a> {
    Text(&'a str),
    Num(f64),
    Error,
}

fn piece(v: &Val, t: usize) -> Piece<'_> {
    match v {
        Val::Text { cats, ids } => match ids[if ids.len() == 1 { 0 } else { t }] {
            TEXT_ERROR => Piece::Error,
            id => Piece::Text(&cats[id as usize]),
        },
        v => match v.at(t) {
            x if x.is_nan() => Piece::Error,
            x => Piece::Num(x),
        },
    }
}

/// A key identifying an argument's value in one trial (text id or number bits).
fn key(v: &Val, t: usize) -> u64 {
    match v {
        Val::Text { ids, .. } => u64::from(ids[if ids.len() == 1 { 0 } else { t }]),
        v => v.at(t).to_bits(),
    }
}

fn varies(v: &Val) -> bool {
    match v {
        Val::Text { ids, .. } => ids.len() > 1,
        Val::Const(_) => false,
        _ => true,
    }
}

#[derive(Default)]
struct Interner {
    cats: Vec<String>,
    index: HashMap<String, u32>,
}

impl Interner {
    fn intern(&mut self, s: Option<String>) -> u32 {
        let Some(s) = s else { return TEXT_ERROR };
        if let Some(&id) = self.index.get(&s) {
            return id;
        }
        let id = self.cats.len() as u32;
        self.index.insert(s.clone(), id);
        self.cats.push(s);
        id
    }
}

/// A text result per trial from up to three arguments, computed once per distinct combination.
fn text_map(n: usize, args: &[&Val], f: impl Fn(&[Piece]) -> Option<String>) -> Val {
    let trials = if args.iter().any(|a| varies(a)) { n } else { 1 };
    let mut memo: HashMap<[u64; 3], u32> = HashMap::new();
    let mut table = Interner::default();
    let mut pieces = Vec::with_capacity(args.len());
    let ids = (0..trials)
        .map(|t| {
            let mut k = [0u64; 3];
            for (slot, a) in k.iter_mut().zip(args) {
                *slot = key(a, t);
            }
            *memo.entry(k).or_insert_with(|| {
                pieces.clear();
                pieces.extend(args.iter().map(|a| piece(a, t)));
                table.intern(f(&pieces))
            })
        })
        .collect();
    Val::Text {
        cats: Arc::new(table.cats),
        ids,
    }
}

/// A number per trial from up to three arguments (at least one text).
fn num_map(n: usize, args: &[&Val], f: impl Fn(&[Piece]) -> f64) -> Val {
    if !args.iter().any(|a| varies(a)) {
        let pieces: Vec<Piece> = args.iter().map(|a| piece(a, 0)).collect();
        return Val::Const(f(&pieces));
    }
    let mut memo: HashMap<[u64; 3], f64> = HashMap::new();
    let mut pieces = Vec::with_capacity(args.len());
    Val::Trials(
        (0..n)
            .map(|t| {
                let mut k = [0u64; 3];
                for (slot, a) in k.iter_mut().zip(args) {
                    *slot = key(a, t);
                }
                *memo.entry(k).or_insert_with(|| {
                    pieces.clear();
                    pieces.extend(args.iter().map(|a| piece(a, t)));
                    f(&pieces)
                })
            })
            .collect(),
    )
}

/// The text of a piece: text as is, a number as Excel writes it (see [`general_text`]).
fn text_of(p: Piece) -> Option<String> {
    match p {
        Piece::Text(s) => Some(s.to_string()),
        Piece::Num(x) => general_text(x),
        Piece::Error => None,
    }
}

fn whole(p: Piece) -> Option<usize> {
    match p {
        Piece::Num(x) if x >= 0.0 => Some(x.trunc().min(u32::MAX as f64) as usize),
        _ => None,
    }
}

/// `a & b`.
pub fn concat(a: &Val, b: &Val, n: usize) -> Val {
    text_map(n, &[a, b], |p| Some(text_of(p[0])? + &text_of(p[1])?))
}

/// `a = b` (`eq`) or `a <> b` on text: case-insensitive, as Excel; an error gives NaN.
pub fn compare(a: &Val, b: &Val, eq: bool, n: usize) -> Val {
    num_map(n, &[a, b], |p| match (p[0], p[1]) {
        (Piece::Text(x), Piece::Text(y)) => {
            let same = x == y || x.to_lowercase() == y.to_lowercase();
            f64::from(u8::from(same == eq))
        }
        _ => f64::NAN,
    })
}

/// The branch functions with text branches: per trial the argument chosen (`None`: an error).
pub fn select(f: Func, vals: &[Val], n: usize) -> Val {
    let truthy = |v: f64| v != 0.0 && !v.is_nan();
    let is_error = |v: &Val, t: usize| matches!(piece(v, t), Piece::Error);
    let choose = |t: usize| -> Option<usize> {
        match f {
            Func::If => {
                let c = vals[0].at(t);
                if c.is_nan() {
                    None
                } else if truthy(c) {
                    Some(1)
                } else {
                    Some(2)
                }
            }
            Func::Ifs => vals
                .chunks(2)
                .position(|pair| truthy(pair[0].at(t)))
                .map(|k| 2 * k + 1),
            Func::Iferror | Func::Ifna => Some(usize::from(is_error(&vals[0], t))),
            Func::Choose => {
                let k = vals[0].at(t);
                (k >= 1.0 && (k as usize) < vals.len()).then_some(k as usize)
            }
            _ => None,
        }
    };
    let trials = if vals.iter().any(varies) { n } else { 1 };
    let mut memo: HashMap<(usize, u64), u32> = HashMap::new();
    let mut table = Interner::default();
    let ids = (0..trials)
        .map(|t| match choose(t) {
            None => TEXT_ERROR,
            Some(k) => *memo
                .entry((k, key(&vals[k], t)))
                .or_insert_with(|| table.intern(text_of(piece(&vals[k], t)))),
        })
        .collect();
    Val::Text {
        cats: Arc::new(table.cats),
        ids,
    }
}

/// Which cells (row-major) of a `rows` × `cols` table INDEX, VLOOKUP or HLOOKUP with `nargs`
/// arguments can return: the column (INDEX with a column, VLOOKUP) or row (HLOOKUP) a constant
/// `index` (the third argument) picks, else every cell.
pub fn returned(
    f: Func,
    nargs: usize,
    rows: usize,
    cols: usize,
    index: Option<f64>,
) -> impl Fn(usize) -> bool {
    let pick = |n: usize| {
        index
            .map(f64::trunc)
            .filter(|k| *k >= 1.0 && *k <= n as f64)
            .map(|k| k as usize - 1)
    };
    let (col, row) = match f {
        Func::Index if nargs == 3 => (pick(cols), None),
        Func::Vlookup => (pick(cols), None),
        Func::Hlookup => (None, pick(rows)),
        _ => (None, None),
    };
    let cols = cols.max(1);
    move |i| col.is_none_or(|c| i % cols == c) && row.is_none_or(|r| i / cols == r)
}

/// Cell `i` (row-major) of a lookup range in trial `t`.
fn cell(range: &Val, i: usize, t: usize) -> Piece<'_> {
    match range {
        Val::RefTable { cells, .. } => piece(&cells[i], t),
        v => match crate::program::range_at(v, i, t) {
            x if x.is_nan() => Piece::Error,
            x => Piece::Num(x),
        },
    }
}

/// Whether lookup text `key` equals text `s`: case-insensitive, as Excel; a key with Excel's
/// wildcard characters (`*`, `?`, `~`) matches nothing (an error).
fn same_key(key: &str, s: &str) -> bool {
    !key.contains(['*', '?', '~']) && (key == s || key.to_lowercase() == s.to_lowercase())
}

/// INDEX, MATCH, VLOOKUP and HLOOKUP where a key or a table cell is text. A text key matches
/// exactly (approximate match is an error); a number key matches number cells as without text.
/// The result is text when a cell the lookup can return is text (see [`returned`]).
pub fn lookup(f: Func, vals: &[Val], n: usize) -> Val {
    let range = &vals[if f == Func::Index { 0 } else { 1 }];
    let (rows, cols) = crate::program::range_dims(range);
    let arg = |k: usize, t: usize| vals.get(k).map(|v| v.at(t));
    // The 0-based position of the matching line (MATCH: cell) in trial `t`.
    let find = |t: usize, len: usize, at: &dyn Fn(usize) -> usize, kind: f64| -> Option<usize> {
        match piece(&vals[0], t) {
            Piece::Text(key) if kind.trunc() == 0.0 => (0..len)
                .find(|&i| matches!(cell(range, at(i), t), Piece::Text(s) if same_key(key, s))),
            Piece::Num(key) => {
                let p = crate::func::find(
                    len,
                    |i| crate::program::range_at(range, at(i), t),
                    key,
                    kind,
                );
                (!p.is_nan()).then(|| p as usize - 1)
            }
            _ => None,
        }
    };
    // The position of the returned cell (MATCH: the 1-based match) in trial `t`.
    let position = |t: usize| -> Option<usize> {
        match f {
            Func::Match => find(t, rows * cols, &|i| i, arg(2, t).unwrap_or(1.0)).map(|i| i + 1),
            Func::Index => {
                let p = crate::func::index(
                    rows,
                    cols,
                    |r, c| (r * cols + c) as f64,
                    arg(1, t)?,
                    arg(2, t),
                );
                (!p.is_nan()).then_some(p as usize)
            }
            _ => {
                let horizontal = f == Func::Hlookup;
                let (lines, across) = if horizontal {
                    (cols, rows)
                } else {
                    (rows, cols)
                };
                let at = |i: usize, j: usize| {
                    if horizontal {
                        j * cols + i
                    } else {
                        i * cols + j
                    }
                };
                let k = arg(2, t)?.trunc();
                if !(k >= 1.0 && k <= across as f64) {
                    return None;
                }
                let approximate = arg(3, t).unwrap_or(1.0);
                if approximate.is_nan() {
                    return None;
                }
                let kind = if approximate != 0.0 { 1.0 } else { 0.0 };
                let i = find(t, lines, &|i| at(i, 0), kind)?;
                Some(at(i, k as usize - 1))
            }
        }
    };
    let trials = if vals.iter().any(|v| match v {
        Val::RefTable { cells, .. } => cells.iter().any(varies),
        v => varies(v),
    }) {
        n
    } else {
        1
    };
    let returned = returned(
        f,
        vals.len(),
        rows,
        cols,
        vals.get(2).and_then(|v| match v {
            Val::Const(x) => Some(*x),
            _ => None,
        }),
    );
    let text = f != Func::Match
        && matches!(range, Val::RefTable { cells, .. }
            if cells.iter().enumerate().any(|(i, c)| returned(i) && matches!(c, Val::Text { .. })));
    if f == Func::Match || !text {
        let at = |t: usize| match (f, position(t)) {
            (_, None) => f64::NAN,
            (Func::Match, Some(p)) => p as f64,
            (_, Some(p)) => match cell(range, p, t) {
                Piece::Num(x) => x,
                _ => f64::NAN,
            },
        };
        return if trials == 1 {
            Val::Const(at(0))
        } else {
            Val::Trials((0..n).map(at).collect())
        };
    }
    let mut table = Interner::default();
    let ids = (0..trials)
        .map(|t| {
            table.intern(position(t).and_then(|p| match cell(range, p, t) {
                Piece::Text(s) => Some(s.to_string()),
                _ => None,
            }))
        })
        .collect();
    Val::Text {
        cats: Arc::new(table.cats),
        ids,
    }
}

/// Whether `f` is a text function (evaluated here rather than by [`Func::apply`]).
pub fn is_text_func(f: Func) -> bool {
    use Func::*;
    matches!(
        f,
        Left | Right | Mid | Len | Upper | Lower | Trim | Value | Text | Concatenate
    )
}

/// Whether `f` returns text (the others of [`is_text_func`] return numbers).
pub fn returns_text(f: Func) -> bool {
    is_text_func(f) && !matches!(f, Func::Len | Func::Value)
}

/// A text function over a block of `n` trials.
pub fn call(f: Func, vals: &[Val], n: usize) -> Val {
    let r: Vec<&Val> = vals.iter().collect();
    match f {
        Func::Left | Func::Right => {
            let one = Val::Const(1.0);
            let k = r.get(1).copied().unwrap_or(&one);
            text_map(n, &[r[0], k], |p| {
                let s = text_of(p[0])?;
                let k = whole(p[1])?;
                let len = s.chars().count();
                Some(if f == Func::Left {
                    s.chars().take(k).collect()
                } else {
                    s.chars().skip(len.saturating_sub(k)).collect()
                })
            })
        }
        Func::Mid => text_map(n, &r, |p| {
            let s = text_of(p[0])?;
            let start = whole(p[1]).filter(|&s| s >= 1)?;
            let k = whole(p[2])?;
            Some(s.chars().skip(start - 1).take(k).collect())
        }),
        Func::Upper => text_map(n, &r, |p| Some(text_of(p[0])?.to_uppercase())),
        Func::Lower => text_map(n, &r, |p| Some(text_of(p[0])?.to_lowercase())),
        Func::Trim => text_map(n, &r, |p| {
            let s = text_of(p[0])?;
            Some(
                s.split(' ')
                    .filter(|w| !w.is_empty())
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        }),
        Func::Len => num_map(n, &r, |p| {
            text_of(p[0]).map_or(f64::NAN, |s| s.chars().count() as f64)
        }),
        Func::Value => num_map(n, &r, |p| match p[0] {
            Piece::Num(x) => x,
            Piece::Text(s) => value(s).unwrap_or(f64::NAN),
            Piece::Error => f64::NAN,
        }),
        Func::Text => {
            let Val::Text { cats, .. } = &vals[1] else {
                unreachable!("compile: TEXT's format is a text literal")
            };
            let format = TextFormat::parse(&cats[0]).expect("compile: supported TEXT format");
            text_map(n, &r[..1], |p| match p[0] {
                Piece::Num(x) => format.apply(x),
                Piece::Text(s) => Some(s.to_string()),
                Piece::Error => None,
            })
        }
        Func::Concatenate => {
            let mut acc = vals[0].clone();
            if !matches!(acc, Val::Text { .. }) {
                acc = text_map(n, &[&acc], |p| text_of(p[0]));
            }
            for v in &vals[1..] {
                acc = concat(&acc, v, n);
            }
            acc
        }
        _ => unreachable!("not a text function"),
    }
}

/// VALUE's reading of text: a plain number (see [`plain_number`]), or one followed by `%`.
fn value(s: &str) -> Option<f64> {
    let t = s.trim_matches(' ');
    match t.strip_suffix('%') {
        Some(p) => plain_number(p).map(|x| x / 100.0),
        None => plain_number(t),
    }
}

/// The 15 significant digits of `x` (no trailing zeros, at least one) and the position of the
/// decimal point relative to them, as Excel rounds a number for display.
fn digits15(x: f64) -> (Vec<u8>, i32) {
    let s = format!("{:.14e}", x.abs());
    let (m, e) = s.split_once('e').expect("exponent form");
    let mut d: Vec<u8> = m
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|b| b - b'0')
        .collect();
    while d.len() > 1 && d.last() == Some(&0) {
        d.pop();
    }
    (d, e.parse::<i32>().expect("exponent") + 1)
}

/// Digits `d` with the decimal point after `point` of them, as decimal text (`decimals` digits
/// after the point, padded with zeros).
fn place(d: &[u8], point: i32, decimals: usize) -> (String, String) {
    let at = |i: i32| {
        if i >= 0 && (i as usize) < d.len() {
            char::from(b'0' + d[i as usize])
        } else {
            '0'
        }
    };
    let int: String = if point > 0 {
        (0..point).map(at).collect()
    } else {
        "0".into()
    };
    let frac: String = (0..decimals as i32).map(|i| at(point + i)).collect();
    (int, frac)
}

/// A number as Excel writes it as text in the General format (`&`, TEXT "General"): up to 15
/// significant digits, no trailing zeros. Only where Excel and LibreOffice write it in plain decimal
/// for certain: whole numbers below 1e15 and other numbers with 1e-3 ≤ |x| < 1e15. `None` otherwise
/// (scientific notation, which differs).
pub fn general_text(x: f64) -> Option<String> {
    if !x.is_finite() {
        return None;
    }
    if x == 0.0 {
        return Some("0".into());
    }
    let a = x.abs();
    if !(1e-3..1e15).contains(&a) {
        return None;
    }
    let (d, point) = digits15(x);
    let decimals = (d.len() as i32 - point).max(0) as usize;
    let (int, frac) = place(&d, point, decimals);
    let sign = if x < 0.0 { "-" } else { "" };
    Some(if frac.is_empty() {
        format!("{sign}{int}")
    } else {
        format!("{sign}{int}.{frac}")
    })
}

/// A TEXT format of the supported, locale-free subset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextFormat {
    general: bool,
    thousands: bool,
    decimals: usize,
    percent: bool,
}

impl TextFormat {
    /// `General`, `@`, `0`, `0.0…`, `#,##0`, `#,##0.0…`, each fixed format optionally followed by `%`.
    pub fn parse(s: &str) -> Option<TextFormat> {
        if s.eq_ignore_ascii_case("general") || s == "@" {
            return Some(TextFormat {
                general: true,
                thousands: false,
                decimals: 0,
                percent: false,
            });
        }
        let (body, percent) = match s.strip_suffix('%') {
            Some(b) => (b, true),
            None => (s, false),
        };
        let (body, thousands) = match body.strip_prefix("#,##") {
            Some(b) => (b, true),
            None => (body, false),
        };
        let (int, frac) = body.split_once('.').unwrap_or((body, ""));
        if int != "0" || frac.bytes().any(|b| b != b'0') || (body.contains('.') && frac.is_empty())
        {
            return None;
        }
        Some(TextFormat {
            general: false,
            thousands,
            decimals: frac.len(),
            percent,
        })
    }

    /// `x` formatted; `None` where the result is uncertain (|x| ≥ 1e15, a nonzero number shown
    /// as zero, whose sign Excel and LibreOffice write differently).
    pub fn apply(self, x: f64) -> Option<String> {
        if self.general {
            return general_text(x);
        }
        if !x.is_finite() || x.abs() >= 1e15 {
            return None;
        }
        let (mut d, mut point) = if x == 0.0 { (vec![0], 1) } else { digits15(x) };
        if self.percent {
            point += 2;
        }
        // Round half away from zero at `decimals` digits after the point.
        let keep = point + self.decimals as i32;
        if keep < 0 {
            d = vec![0];
            point = 1;
        } else if (keep as usize) < d.len() {
            let up = d[keep as usize] >= 5;
            d.truncate(keep as usize);
            if up {
                let mut i = d.len();
                loop {
                    if i == 0 {
                        d.insert(0, 1);
                        point += 1;
                        break;
                    }
                    i -= 1;
                    if d[i] == 9 {
                        d[i] = 0;
                    } else {
                        d[i] += 1;
                        break;
                    }
                }
            }
        }
        if d.iter().all(|&v| v == 0) {
            if x != 0.0 {
                return None;
            }
            d = vec![0];
            point = 1;
        }
        let (mut int, frac) = place(&d, point, self.decimals);
        let int_trim = int.trim_start_matches('0');
        int = if int_trim.is_empty() {
            "0".into()
        } else {
            int_trim.into()
        };
        if self.thousands {
            let b = int.as_bytes();
            let mut s = String::new();
            for (i, c) in b.iter().enumerate() {
                if i > 0 && (b.len() - i).is_multiple_of(3) {
                    s.push(',');
                }
                s.push(char::from(*c));
            }
            int = s;
        }
        let sign = if x < 0.0 { "-" } else { "" };
        let pct = if self.percent { "%" } else { "" };
        Some(if self.decimals == 0 {
            format!("{sign}{int}{pct}")
        } else {
            format!("{sign}{int}.{frac}{pct}")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Val {
        Val::Text {
            cats: Arc::new(vec![s.to_string()]),
            ids: vec![0],
        }
    }

    fn one(v: &Val) -> Option<String> {
        match v {
            Val::Text { cats, ids } => {
                (ids[0] != TEXT_ERROR).then(|| cats[ids[0] as usize].clone())
            }
            _ => panic!("not text: {v:?}"),
        }
    }

    #[test]
    fn general_text_writes_15_significant_digits() {
        assert_eq!(
            general_text(1.0 / 3.0).as_deref(),
            Some("0.333333333333333")
        );
        assert_eq!(general_text(0.1 + 0.2).as_deref(), Some("0.3"));
        assert_eq!(general_text(-12.5).as_deref(), Some("-12.5"));
        assert_eq!(general_text(42.0).as_deref(), Some("42"));
        assert_eq!(general_text(0.001).as_deref(), Some("0.001"));
        assert_eq!(general_text(1e-4), None);
        assert_eq!(general_text(1e15), None);
    }

    #[test]
    fn text_formats_round_half_away_from_zero() {
        let f = |fmt: &str, x: f64| TextFormat::parse(fmt).unwrap().apply(x);
        assert_eq!(f("0", 2.5).as_deref(), Some("3"));
        assert_eq!(f("0", -2.5).as_deref(), Some("-3"));
        assert_eq!(f("0.00", 1.005).as_deref(), Some("1.01"));
        assert_eq!(f("#,##0", 1234567.4).as_deref(), Some("1,234,567"));
        assert_eq!(f("#,##0.00", 999.999).as_deref(), Some("1,000.00"));
        assert_eq!(f("0%", 0.125).as_deref(), Some("13%"));
        assert_eq!(f("0.0%", 0.0004), None);
        assert_eq!(f("0", 0.0).as_deref(), Some("0"));
        assert_eq!(f("0.00", 0.5).as_deref(), Some("0.50"));
        assert!(TextFormat::parse("yyyy-mm-dd").is_none());
        assert!(TextFormat::parse("0.").is_none());
        assert!(TextFormat::parse("$#,##0").is_none());
    }

    #[test]
    fn functions_follow_excel() {
        let s = text("  Hello   World ");
        assert_eq!(
            one(&call(Func::Trim, &[s], 1)).as_deref(),
            Some("Hello World")
        );
        let w = text("Monte");
        let num = |x: f64| Val::Const(x);
        assert_eq!(
            one(&call(Func::Left, &[w.clone(), num(2.0)], 1)).as_deref(),
            Some("Mo")
        );
        assert_eq!(
            one(&call(Func::Left, std::slice::from_ref(&w), 1)).as_deref(),
            Some("M")
        );
        assert_eq!(
            one(&call(Func::Right, &[w.clone(), num(9.0)], 1)).as_deref(),
            Some("Monte")
        );
        assert_eq!(
            one(&call(Func::Mid, &[w.clone(), num(2.0), num(3.0)], 1)).as_deref(),
            Some("ont")
        );
        assert_eq!(
            one(&call(Func::Mid, &[w.clone(), num(0.0), num(3.0)], 1)),
            None
        );
        assert_eq!(
            call(Func::Len, std::slice::from_ref(&w), 1),
            Val::Const(5.0)
        );
        assert_eq!(call(Func::Value, &[text(" 12.5% ")], 1), Val::Const(0.125));
        assert!(call(Func::Value, &[text("1,000")], 1).at(0).is_nan());
        assert_eq!(
            one(&call(Func::Left, &[num(123.0), num(2.0)], 1)).as_deref(),
            Some("12")
        );
        assert_eq!(
            compare(&text("ABC"), &text("abc"), true, 1),
            Val::Const(1.0)
        );
    }

    #[test]
    fn per_trial_text_is_interned_once_per_value() {
        let k = Val::Trials(vec![1.0, 2.0, 1.0, 2.0]);
        let v = call(Func::Left, &[text("xyz"), k], 4);
        let Val::Text { cats, ids } = v else { panic!() };
        assert_eq!(cats.as_slice(), ["x", "xy"]);
        assert_eq!(ids, vec![0, 1, 0, 1]);
    }
}
