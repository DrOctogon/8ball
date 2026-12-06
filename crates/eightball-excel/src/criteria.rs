//! Excel's criteria (`SUMIFS(…, range, ">=5")`, `COUNTIF(range, "Yes")`) on cells the import
//! knows: which constant cells a constant criterion selects. Only rules on which Excel's
//! documentation and LibreOffice agree are used; anything else is [`Reason::UncertainCriteria`].

use eightball_formula::func::{Criterion, plain_number};

use crate::Reason;

/// A constant criterion.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Crit {
    /// Compares numbers (`5`, `">=5"`, `"<>" & 3`).
    Num(Criterion, f64),
    /// Equals (or, `eq` false, differs from) a text, case-insensitively, `pattern` lowercase;
    /// with `wild`, `*` and `?` are wildcards and `~` escapes them. An empty pattern is a blank.
    Text {
        eq: bool,
        pattern: String,
        wild: bool,
    },
}

/// What a range cell holds, as the import reads it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Cell<'a> {
    Number(f64),
    Blank,
    Text(&'a str),
    Logical,
    /// A formula cell with a number (its value varies per trial); `quotes` when its formula has
    /// a text literal (it may show text in Excel).
    Formula {
        quotes: bool,
    },
}

/// A criterion written as text (a literal, a constant cell, constant text joined with `&`).
pub(crate) fn parse(text: &str) -> Result<Crit, Reason> {
    let (op, rest) = Criterion::split(text);
    if let Some(x) = plain_number(rest) {
        return Ok(Crit::Num(op, x));
    }
    if may_be_number(rest) || !matches!(op, Criterion::Eq | Criterion::Ne) {
        // Excel reads dates, percentages, currency as numbers; text order is not certain.
        return Err(Reason::UncertainCriteria);
    }
    let pattern = rest.to_lowercase();
    let wild = pattern.contains(['*', '?', '~']);
    if wild && glob(&pattern, "").is_none() {
        return Err(Reason::UncertainCriteria);
    }
    Ok(Crit::Text {
        eq: op == Criterion::Eq,
        pattern,
        wild,
    })
}

/// Whether Excel may read `text` as a number, date or time: it has a digit and its only words
/// are month names, `am`/`pm` or an exponent `e` (`"5%"`, `"1/2/2020"`, `"Jan 2020"`, `"9:30 am"`).
/// Labels with other words (`"Region 1"`, `"Q1"`) are text.
pub(crate) fn may_be_number(text: &str) -> bool {
    const WORDS: [&str; 30] = [
        "jan",
        "feb",
        "mar",
        "apr",
        "may",
        "jun",
        "jul",
        "aug",
        "sep",
        "sept",
        "oct",
        "nov",
        "dec",
        "january",
        "february",
        "march",
        "april",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
        "am",
        "pm",
        "a",
        "p",
        "e",
        "",
    ];
    text.chars().any(|c| c.is_ascii_digit())
        && text
            .split(|c: char| !c.is_alphabetic())
            .all(|w| WORDS.contains(&w.to_lowercase().as_str()))
}

/// Whether `text` (lowercase) matches `pattern` (lowercase) with Excel's wildcards: `*` any run,
/// `?` one character, `~*`, `~?`, `~~` the character itself. `None` for a `~` before anything
/// else (not certain).
pub(crate) fn glob(pattern: &str, text: &str) -> Option<bool> {
    enum Tok {
        Any,
        One,
        Char(char),
    }
    let mut toks = Vec::new();
    let mut it = pattern.chars();
    while let Some(c) = it.next() {
        toks.push(match c {
            '*' => Tok::Any,
            '?' => Tok::One,
            '~' => match it.next() {
                Some(e @ ('*' | '?' | '~')) => Tok::Char(e),
                _ => return None,
            },
            c => Tok::Char(c),
        });
    }
    let text: Vec<char> = text.chars().collect();
    // ok[j]: the tokens so far match text[..j].
    let mut ok = vec![false; text.len() + 1];
    ok[0] = true;
    for t in &toks {
        let mut next = vec![false; text.len() + 1];
        for j in 0..=text.len() {
            next[j] = match t {
                Tok::Any => ok[j] || (j > 0 && next[j - 1]),
                Tok::One => j > 0 && ok[j - 1],
                Tok::Char(c) => j > 0 && ok[j - 1] && text[j - 1] == *c,
            };
        }
        ok = next;
    }
    Some(ok[text.len()])
}

/// A number as Excel writes it into text (`"<=" & B5`, General format) where that is certain:
/// integers below 10¹⁵, and other numbers from 0.001 on with at most 15 significant digits.
pub(crate) fn general_text(v: f64) -> Option<String> {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        return Some(format!("{v}"));
    }
    if !(v.abs() >= 1e-3 && v.abs() < 1e15) {
        return None;
    }
    let short = format!("{v}");
    let digits: String = short.chars().filter(char::is_ascii_digit).collect();
    (digits.trim_start_matches('0').len() <= 15).then_some(short)
}

/// Whether criterion `c` selects `cell`; `None` when it depends on the trial (a formula cell
/// under a numeric criterion).
pub(crate) fn selects(c: &Crit, cell: &Cell) -> Result<Option<bool>, Reason> {
    let uncertain = Err(Reason::UncertainCriteria);
    Ok(Some(match (c, cell) {
        (Crit::Num(op, x), Cell::Number(v)) => op.matches(*v, *x),
        (Crit::Num(op, _), Cell::Blank) => *op == Criterion::Ne,
        (Crit::Num(op, _), Cell::Text(t)) if !may_be_number(t) => *op == Criterion::Ne,
        (Crit::Num(..), Cell::Formula { .. }) => return Ok(None),
        (Crit::Text { eq, pattern, wild }, Cell::Text(t)) => {
            let t = t.to_lowercase();
            let m = if *wild {
                glob(pattern, &t).ok_or(Reason::UncertainCriteria)?
            } else {
                t == *pattern
            };
            *eq == m
        }
        (Crit::Text { eq, pattern, .. }, Cell::Blank) => *eq == pattern.is_empty(),
        // A number never equals text; a wildcard might match its text in LibreOffice (Excel
        // matches text cells only).
        (Crit::Text { eq, pattern, wild }, Cell::Number(v)) => match (wild, general_text(*v)) {
            (false, _) => !eq,
            (true, Some(t)) if glob(pattern, &t) == Some(false) => !eq,
            _ => return uncertain,
        },
        (
            Crit::Text {
                eq, wild: false, ..
            },
            Cell::Formula { quotes: false },
        ) => !eq,
        _ => return uncertain,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn criteria_text_parses_like_excel_or_is_refused() {
        use Criterion::*;
        assert_eq!(parse(">=5"), Ok(Crit::Num(Ge, 5.0)));
        assert_eq!(parse("7"), Ok(Crit::Num(Eq, 7.0)));
        assert_eq!(parse("<>-0.5"), Ok(Crit::Num(Ne, -0.5)));
        let text = |eq, p: &str, wild| Crit::Text {
            eq,
            pattern: p.into(),
            wild,
        };
        assert_eq!(parse("Yes"), Ok(text(true, "yes", false)));
        assert_eq!(parse("<>North West"), Ok(text(false, "north west", false)));
        assert_eq!(parse(""), Ok(text(true, "", false)));
        assert_eq!(parse("="), Ok(text(true, "", false)));
        assert_eq!(parse("<>"), Ok(text(false, "", false)));
        assert_eq!(parse("*_EA_*"), Ok(text(true, "*_ea_*", true)));
        assert_eq!(parse("Region 1"), Ok(text(true, "region 1", false)));
        for refused in [">abc", "5%", "1/1/2020", "Jan 2020", "$5", "9:30 am", "a~b"] {
            assert_eq!(parse(refused), Err(Reason::UncertainCriteria), "{refused}");
        }
    }

    #[test]
    fn wildcards_follow_excel() {
        assert_eq!(glob("a*c", "abbc"), Some(true));
        assert_eq!(glob("a*c", "ac"), Some(true));
        assert_eq!(glob("a?c", "ac"), Some(false));
        assert_eq!(glob("*_ea_*", "lv_ea_2"), Some(true));
        assert_eq!(glob("~*a", "*a"), Some(true));
        assert_eq!(glob("~*a", "ba"), Some(false));
        assert_eq!(glob("~~", "~"), Some(true));
        assert_eq!(glob("*", ""), Some(true));
        assert_eq!(glob("~x", "x"), None);
    }

    #[test]
    fn numbers_write_as_general_text_only_where_certain() {
        assert_eq!(general_text(45000.0).as_deref(), Some("45000"));
        assert_eq!(general_text(-3.0).as_deref(), Some("-3"));
        assert_eq!(general_text(0.25).as_deref(), Some("0.25"));
        assert_eq!(general_text(1.0 / 3.0), None);
        assert_eq!(general_text(1e-5), None);
        assert_eq!(general_text(1e16), None);
    }

    #[test]
    fn selection_of_known_cells() {
        let num = Crit::Num(Criterion::Ne, 2.0);
        assert_eq!(selects(&num, &Cell::Blank), Ok(Some(true)));
        assert_eq!(selects(&num, &Cell::Text("x")), Ok(Some(true)));
        assert_eq!(
            selects(&num, &Cell::Text("2")),
            Err(Reason::UncertainCriteria)
        );
        assert_eq!(selects(&num, &Cell::Number(2.0)), Ok(Some(false)));
        assert_eq!(selects(&num, &Cell::Formula { quotes: false }), Ok(None));
        assert_eq!(
            selects(&num, &Cell::Logical),
            Err(Reason::UncertainCriteria)
        );
        let yes = parse("YES").unwrap();
        assert_eq!(selects(&yes, &Cell::Text("yes")), Ok(Some(true)));
        assert_eq!(selects(&yes, &Cell::Number(1.0)), Ok(Some(false)));
        assert_eq!(selects(&yes, &Cell::Blank), Ok(Some(false)));
        assert_eq!(
            selects(&yes, &Cell::Formula { quotes: false }),
            Ok(Some(false))
        );
        assert_eq!(
            selects(&yes, &Cell::Formula { quotes: true }),
            Err(Reason::UncertainCriteria)
        );
        let blank = parse("").unwrap();
        assert_eq!(selects(&blank, &Cell::Blank), Ok(Some(true)));
        assert_eq!(selects(&blank, &Cell::Text("x")), Ok(Some(false)));
        let any = parse("<>*").unwrap();
        assert_eq!(selects(&any, &Cell::Blank), Ok(Some(true)));
        assert_eq!(selects(&any, &Cell::Text("x")), Ok(Some(false)));
        assert_eq!(
            selects(&any, &Cell::Number(5.0)),
            Err(Reason::UncertainCriteria)
        );
        let ea = parse("*_ea_*").unwrap();
        assert_eq!(selects(&ea, &Cell::Number(5.0)), Ok(Some(false)));
    }
}
