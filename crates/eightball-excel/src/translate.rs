//! One formula (IronCalc parse tree) → an 8ball expression template whose cell references are
//! filled in with node names once every node is named.

use std::borrow::Cow;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;

use calamine::Data;
use eightball_formula::Func;
use ironcalc_base::expressions::parser::{Node, Parser};
use ironcalc_base::expressions::token::{Error as IcError, OpCompare, OpProduct, OpSum, OpUnary};
use ironcalc_base::expressions::types::CellReferenceRC;
use ironcalc_base::language::get_default_language;

use crate::Reason;
use crate::criteria::{self, Cell, Crit, general_text};
use crate::workbook::{Book, Classes, Pos, Selection};
use eightball_formula::func::{Criterion, plain_number, round15};
use eightball_formula::text;

/// A cell anywhere in the workbook: (sheet index, position).
pub(crate) type Key = (usize, Pos);

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Piece {
    /// Expression text; borrowed for the fixed parts (`, `, `(`, operators).
    Text(Cow<'static, str>),
    Cell(Key),
    /// An aggregate's cells (its range's numeric cells, or a folded conditional aggregate's
    /// selected cells) in the range `Rect`: one table input shared by every formula listing the
    /// same cells, or the cells separated by `, ` (see the import).
    Cells(Rect, Vec<Key>),
    /// A VLOOKUP/HLOOKUP table: one table input, with node references to the formula cells
    /// the lookup can read (its key line and returned column/row).
    Table(Rect, Vec<Key>),
    /// A constant cell compared with a literal: one boolean input.
    Switch(Switch),
    /// A range a criterion or key is compared with: one table input whose blank and text cells
    /// are missing values (node references to `non_numeric_cell`, `NA()`) and whose formula cells
    /// (listed) are node references.
    Keys(Rect, Vec<Key>),
    /// Which cells of a conditional aggregate's ranges the import already knows are selected
    /// (row-major): one 0/1 list input, named after the range.
    Mask(Rect, Vec<bool>),
}

/// `cell = literal` where the cell is a constant and the cell or the literal is text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Switch {
    pub cell: Key,
    /// The literal (text lowercase, a number as written).
    pub literal: String,
    /// Whether the cell equals the literal (Excel compares text case-insensitively, a blank
    /// cell equals "", and text never equals a number).
    pub on: bool,
}

/// Why a translation is not exact; the import turns these into report entries.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Note {
    /// `#N/A` imported as NaN.
    NotAvailable,
    /// `#REF!` imported as NaN ([`crate::ImportOptions::ref_as_missing`]).
    RefAsMissing,
    /// A text literal IF branch imported as 0.
    DisplayText,
    /// Approximate match on an unsorted table imported as exact match.
    UnsortedAsExact,
    /// A text switch, see [`Piece::Switch`].
    Switch(Switch),
    /// A constant text key lookup folded to the cell it finds.
    TextLookup { key: String, found: Key },
    /// A conditional aggregate's text criterion evaluated at import.
    TextCriterion(String),
    /// A constant cell whose number is written as text; refused if the cell is marked uncertain.
    NumberAsText(Key),
    /// An IF folded to its only reachable branch: the constant text cell its condition reads
    /// (refused if the cell is marked uncertain) and that cell's text.
    UnreachableBranch { cell: Key, text: String },
    /// A lookup table ([`Piece::Table`]) whose constant text cells are text cells: a lookup
    /// returns or matches text from it. Not reported.
    TextTable(Rect),
}

#[derive(Debug, Clone)]
pub(crate) struct Translation {
    pub pieces: Vec<Piece>,
    pub notes: Vec<Note>,
}

impl Translation {
    /// The cells this formula reads (formula cells of its lookup tables included).
    pub fn cells(&self) -> impl Iterator<Item = Key> + '_ {
        self.pieces
            .iter()
            .flat_map(|p| match p {
                Piece::Cell(k) => std::slice::from_ref(k),
                Piece::Cells(_, refs) | Piece::Table(_, refs) | Piece::Keys(_, refs) => {
                    refs.as_slice()
                }
                _ => &[],
            })
            .copied()
    }
}

/// A rectangular block of cells, inclusive, 0-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Rect {
    pub sheet: usize,
    pub from: Pos,
    pub to: Pos,
}

impl Rect {
    fn rows(&self) -> u32 {
        self.to.0 - self.from.0 + 1
    }
    fn cols(&self) -> u32 {
        self.to.1 - self.from.1 + 1
    }
}

/// Defined names (lowercase) → the cells they refer to; `None` when a name is not a plain
/// reference (a constant, a formula, a reference to another workbook).
pub(crate) type Names = HashMap<String, Option<Rect>>;

pub(crate) fn defined_names(book: &Book, parser: &mut Parser) -> Names {
    let first = book
        .sheets
        .first()
        .map(|s| s.name.clone())
        .unwrap_or_default();
    book.names
        .iter()
        .map(|(name, text)| {
            let ctx = CellReferenceRC {
                sheet: first.clone(),
                column: 1,
                row: 1,
            };
            let rect = if external_link(text) {
                None
            } else {
                match parser.parse(text, &ctx) {
                    n @ (Node::ReferenceKind { .. } | Node::RangeKind { .. }) => {
                        reference(&n, (0, 0)).and_then(Result::ok)
                    }
                    _ => None,
                }
            };
            (name.to_lowercase(), rect)
        })
        .collect()
}

/// Whether formula text refers to another workbook (`[1]Sheet!A1`, `'C:\dir\[book.xlsx]Sheet'!A1`).
/// A `[` right after a name is a structured table reference instead (`Table1[Col]`).
pub(crate) fn external_link(formula: &str) -> bool {
    let mut in_string = false;
    let mut prev = ' ';
    for c in formula.chars() {
        if c == '"' {
            in_string = !in_string;
        } else if c == '[' && !in_string && !(prev.is_alphanumeric() || prev == '_' || prev == ']')
        {
            return true;
        }
        prev = c;
    }
    false
}

/// The cells a reference node covers, made absolute from the formula's own cell `at`.
fn reference(n: &Node, at: Pos) -> Option<Result<Rect, Reason>> {
    let abs = |v: i32, absolute: bool, base: u32| -> Result<u32, Reason> {
        let v = if absolute { v } else { v + base as i32 + 1 };
        if v >= 1 {
            Ok(v as u32 - 1)
        } else {
            Err(Reason::UnsupportedConstruct)
        }
    };
    Some(match n {
        Node::ReferenceKind {
            sheet_index,
            absolute_row,
            absolute_column,
            row,
            column,
            ..
        } => (|| {
            let p = (
                abs(*row, *absolute_row, at.0)?,
                abs(*column, *absolute_column, at.1)?,
            );
            Ok(Rect {
                sheet: *sheet_index as usize,
                from: p,
                to: p,
            })
        })(),
        Node::RangeKind {
            sheet_index,
            absolute_row1,
            absolute_column1,
            row1,
            column1,
            absolute_row2,
            absolute_column2,
            row2,
            column2,
            ..
        } => (|| {
            let a = (
                abs(*row1, *absolute_row1, at.0)?,
                abs(*column1, *absolute_column1, at.1)?,
            );
            let b = (
                abs(*row2, *absolute_row2, at.0)?,
                abs(*column2, *absolute_column2, at.1)?,
            );
            Ok(Rect {
                sheet: *sheet_index as usize,
                from: (a.0.min(b.0), a.1.min(b.1)),
                to: (a.0.max(b.0), a.1.max(b.1)),
            })
        })(),
        Node::WrongReferenceKind { .. } | Node::WrongRangeKind { .. } => Err(Reason::MissingSheet),
        _ => return None,
    })
}

/// Translate the formula of cell `at` on sheet `sheet`.
pub(crate) fn translate(
    book: &Book,
    names: &Names,
    parser: &mut Parser,
    sheet: usize,
    at: Pos,
    formula: &str,
    ref_as_missing: bool,
) -> Result<Translation, Reason> {
    let tree = parse_cell(book, parser, sheet, at, formula)?;
    let mut e = Emitter {
        book,
        names,
        sheet,
        at,
        out: Vec::new(),
        notes: Vec::new(),
        folded: RefCell::new(Vec::new()),
        top: true,
        ref_as_missing,
        parser: RefCell::new(parser),
        guard: None,
    };
    e.expr(&tree)?;
    let mut notes = e.notes;
    notes.extend(e.folded.into_inner());
    Ok(Translation {
        pieces: e.out,
        notes,
    })
}

/// The parse tree of cell `at`'s `formula`. A shared-formula child is parsed as its master's
/// formula at the master cell; its relative references then resolve from `at`, without
/// rewriting the text.
fn parse_cell(
    book: &Book,
    parser: &mut Parser,
    sheet: usize,
    at: Pos,
    formula: &str,
) -> Result<Node, Reason> {
    let s = &book.sheets[sheet];
    let (formula, written_at) = match s
        .shared
        .get(&at)
        .and_then(|m| Some((s.formulas.get(m)?, m)))
    {
        Some((f, &m)) => (f.as_str(), m),
        None => (formula, at),
    };
    if external_link(formula) {
        return Err(Reason::ExternalLink);
    }
    let ctx = CellReferenceRC {
        sheet: s.name.clone(),
        column: written_at.1 as i32 + 1,
        row: written_at.0 as i32 + 1,
    };
    Ok(parser.parse(formula, &ctx))
}

/// Text Excel and the engine read as the same number in every locale: an optional `-`, digits
/// and at most one `.`, nothing else (no sign `+`, separators, currency, `%`, exponent or space).
fn plain_decimal(s: &str) -> bool {
    let b = s.strip_prefix('-').unwrap_or(s);
    let (int, frac) = b.split_once('.').unwrap_or((b, ""));
    !(int.is_empty() && frac.is_empty())
        && int.bytes().chain(frac.bytes()).all(|c| c.is_ascii_digit())
}

/// The most distinct texts [`Emitter::possible`] enumerates before giving up.
const MAX_POSSIBLE: usize = 256;
/// How many formula cells deep [`Emitter::possible`] follows references.
const POSSIBLE_DEPTH: usize = 4;

struct Emitter<'a, 'p> {
    book: &'a Book,
    names: &'a Names,
    sheet: usize,
    at: Pos,
    out: Vec<Piece>,
    notes: Vec<Note>,
    /// Notes of constants folded while looking at arguments ([`Emitter::konst`]).
    folded: RefCell<Vec<Note>>,
    /// The node being emitted is the whole formula.
    top: bool,
    /// `#REF!` imports as NaN instead of refusing the cell.
    ref_as_missing: bool,
    /// Parses the formula cells [`Emitter::possible`] reads.
    parser: RefCell<&'a mut Parser<'p>>,
    /// Inside a branch of `IF(X = "lit", …)`: cell X and the texts of X that reach the branch
    /// (see [`Emitter::if_guard`]).
    guard: Option<(Key, Vec<String>)>,
}

pub(crate) fn is_text(v: &Data) -> bool {
    matches!(
        v,
        Data::String(_) | Data::DateTimeIso(_) | Data::DurationIso(_)
    )
}

/// A cell's value as a number, the way a table input or lookup key holds it (blank → 0).
pub(crate) fn number_of(v: &Data) -> Option<f64> {
    match v {
        Data::Int(v) => Some(*v as f64),
        Data::Float(v) => Some(*v),
        Data::DateTime(d) => Some(d.as_f64()),
        Data::Bool(b) => Some(f64::from(u8::from(*b))),
        Data::Empty => Some(0.0),
        _ => None,
    }
}

/// A lookup table's values by row, the range clamped to the sheet's used area.
pub(crate) fn table_values(book: &Book, r: Rect) -> Vec<Vec<&Data>> {
    let s = &book.sheets[r.sheet];
    (r.from.0..=r.to.0)
        .map(|row| (r.from.1..=r.to.1).map(|col| s.value((row, col))).collect())
        .collect()
}

/// The table as a table input: text and error cells (which no imported lookup returns) are 0;
/// formula cells hold their cached values.
pub(crate) fn table_input(book: &Book, r: Rect) -> Vec<Vec<f64>> {
    table_values(book, r)
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|v| number_of(v).unwrap_or(0.0))
                .collect()
        })
        .collect()
}

/// A constant value of a formula's argument.
#[derive(Clone)]
enum Konst {
    Num(f64),
    Text(String),
    Bool(bool),
    Blank,
    /// `#N/A` (a MATCH that finds nothing).
    Na,
}

/// A constant as text, as `&` writes it.
fn text_of(k: Konst) -> Result<String, Reason> {
    match k {
        Konst::Num(v) => general_text(v).ok_or(Reason::UncertainCriteria),
        Konst::Text(t) => Ok(t),
        Konst::Bool(b) => Ok(if b { "TRUE" } else { "FALSE" }.to_string()),
        Konst::Blank => Ok(String::new()),
        Konst::Na => Err(Reason::ErrorValue),
    }
}

/// A conditional aggregate's criterion as the import sees it.
enum Condition<'n> {
    Known(Crit),
    /// Compared per trial: `value` (an expression of formula cells), through text when `rounded`.
    PerTrial {
        op: Criterion,
        rounded: bool,
        value: &'n Node,
    },
}

/// What a cell inside a range contributes, by its (cached) value type: aggregates skip blank,
/// text and logical cells, SUMPRODUCT reads them as 0, INDEX returns them.
enum Member {
    Node(Key),
    Logical(Key),
    Blank,
    Text,
}

impl Emitter<'_, '_> {
    fn text(&mut self, s: impl Into<Cow<'static, str>>) {
        self.out.push(Piece::Text(s.into()));
    }

    /// A child of an operator: compound expressions are parenthesised so precedence never
    /// depends on the target parser.
    fn operand(&mut self, n: &Node) -> Result<(), Reason> {
        let compound = matches!(
            n,
            Node::OpSumKind { .. }
                | Node::OpProductKind { .. }
                | Node::OpPowerKind { .. }
                | Node::CompareKind { .. }
                | Node::UnaryKind { .. }
                | Node::OpConcatenateKind { .. }
        );
        if compound {
            self.text("(");
            self.expr(n)?;
            self.text(")");
            Ok(())
        } else {
            self.expr(n)
        }
    }

    /// A value written as text (`&`, a text function's text argument). A number must be one
    /// Excel and the engine write alike: a literal or constant cell in the General range; a
    /// blank cell is `""` (the engine reads it as 0).
    // shortcut: a formula cell's number is refused even when it never leaves the range; prove
    // ranges of formula results if this refusal is common.
    fn text_operand(&mut self, n: &Node) -> Result<(), Reason> {
        if self.yields_text(n) {
            return self.operand(n);
        }
        match self.konst(n) {
            Some(Ok(Konst::Blank)) => {
                self.text("\"\"");
                Ok(())
            }
            Some(Ok(Konst::Num(v))) if text::general_text(v).is_some() => {
                if let Some(Ok(r)) = self.rect(n) {
                    self.notes.push(Note::NumberAsText((r.sheet, r.from)));
                }
                self.operand(n)
            }
            Some(Err(e)) => Err(e),
            _ => Err(Reason::NumberAsTextRange),
        }
    }

    /// Whether `n` is text in the engine: a literal, `&`, a text function, IF/CHOOSE/… with a
    /// text branch, or a cell showing text.
    fn yields_text(&self, n: &Node) -> bool {
        match n {
            Node::StringKind(_) | Node::OpConcatenateKind { .. } => true,
            Node::FunctionKind { kind, args } => {
                match Func::from_name(&kind.to_localized_name(get_default_language())) {
                    Some(f) if text::returns_text(f) => true,
                    Some(Func::If | Func::Ifs | Func::Choose | Func::Iferror | Func::Ifna) => {
                        args.iter().any(|a| self.yields_text(a))
                    }
                    _ => false,
                }
            }
            n => matches!(self.rect(n), Some(Ok(r)) if r.from == r.to
                && is_text(self.book.sheets[r.sheet].value(r.from))),
        }
    }

    fn binary(&mut self, op: &str, l: &Node, r: &Node) -> Result<(), Reason> {
        self.operand(l)?;
        self.text(format!(" {op} "));
        self.operand(r)
    }

    /// Arithmetic `op`: text operands as in [`Emitter::number_operand`].
    fn arithmetic(&mut self, op: &str, l: &Node, r: &Node) -> Result<(), Reason> {
        self.number_operand(l)?;
        self.text(format!(" {op} "));
        self.number_operand(r)
    }

    /// The cells a node refers to, if it is a reference (or a defined name for one).
    fn rect(&self, n: &Node) -> Option<Result<Rect, Reason>> {
        match n {
            Node::NamedVariableKind { name, .. } | Node::DefinedNameKind((name, ..)) => {
                Some(match self.names.get(&name.to_lowercase()) {
                    Some(Some(r)) => Ok(*r),
                    Some(None) | None => Err(Reason::UnknownName),
                })
            }
            Node::ImplicitIntersection { child, .. } => self.rect(child),
            _ => reference(n, self.at),
        }
    }

    fn member(&self, k: Key) -> Member {
        let sheet = &self.book.sheets[k.0];
        let formula = sheet.formulas.contains_key(&k.1);
        match sheet.value(k.1) {
            Data::Bool(_) => Member::Logical(k),
            Data::String(_) | Data::DateTimeIso(_) | Data::DurationIso(_) => Member::Text,
            Data::Empty if !formula => Member::Blank,
            _ => Member::Node(k),
        }
    }

    /// Every cell of a range in row-major order, clamped to the sheet's used area (cells past
    /// it are blank).
    fn members(&self, r: Rect) -> Vec<Member> {
        let max = self.book.sheets[r.sheet].max;
        let mut v = Vec::new();
        for row in r.from.0..=r.to.0.min(max.0) {
            for col in r.from.1..=r.to.1.min(max.1) {
                v.push(self.member((r.sheet, (row, col))));
            }
        }
        v
    }

    fn has_text(&self, r: Rect) -> bool {
        if let Some(&t) = self.book.text_in.borrow().get(&r) {
            return t;
        }
        let t = self.members(r).iter().any(|m| matches!(m, Member::Text));
        self.book.text_in.borrow_mut().insert(r, t);
        t
    }

    /// An aggregate argument: a range expands to its numeric cells (blank, text and logical
    /// cells are skipped, as Excel skips them); anything else is one argument.
    fn list(&mut self, n: &Node, first: &mut bool) -> Result<(), Reason> {
        let sep = |e: &mut Self, first: &mut bool| {
            if !std::mem::take(first) {
                e.text(", ");
            }
        };
        match self.rect(n) {
            Some(r) => {
                let r = r?;
                let cells: Vec<Key> = self
                    .members(r)
                    .into_iter()
                    .filter_map(|m| match m {
                        Member::Node(k) => Some(k),
                        _ => None,
                    })
                    .collect();
                if !cells.is_empty() {
                    sep(self, first);
                    self.out.push(Piece::Cells(r, cells));
                }
                Ok(())
            }
            None => {
                sep(self, first);
                self.expr(n)
            }
        }
    }

    fn expr(&mut self, n: &Node) -> Result<(), Reason> {
        let top = std::mem::take(&mut self.top);
        match n {
            Node::NumberKind(v) => self.text(number(*v)),
            Node::BooleanKind(b) => self.text(if *b { "TRUE" } else { "FALSE" }),
            Node::StringKind(t) => self.text(format!("\"{}\"", t.replace('"', "\"\""))),
            Node::OpConcatenateKind { left, right } => {
                self.text_operand(left)?;
                self.text(" & ");
                self.text_operand(right)?;
            }
            Node::ErrorKind(IcError::NA) => {
                self.notes.push(Note::NotAvailable);
                self.text("(0/0)");
            }
            Node::ErrorKind(IcError::REF) if self.ref_as_missing => {
                self.notes.push(Note::RefAsMissing);
                self.text("(0/0)");
            }
            Node::ErrorKind(IcError::REF) => return Err(Reason::BrokenReference),
            Node::ErrorKind(_) => return Err(Reason::ErrorValue),
            Node::ReferenceKind { .. }
            | Node::RangeKind { .. }
            | Node::WrongReferenceKind { .. }
            | Node::WrongRangeKind { .. }
            | Node::NamedVariableKind { .. }
            | Node::DefinedNameKind(_)
            | Node::ImplicitIntersection { .. } => {
                let Some(r) = self.rect(n) else {
                    return Err(Reason::UnsupportedConstruct);
                };
                let r = r?;
                if r.from != r.to {
                    return Err(Reason::RangeOutsideAggregate);
                }
                self.out.push(Piece::Cell((r.sheet, r.from)));
            }
            Node::OpSumKind { kind, left, right } => {
                let op = match kind {
                    OpSum::Add => "+",
                    OpSum::Minus => "-",
                };
                self.arithmetic(op, left, right)?;
            }
            Node::OpProductKind { kind, left, right } => {
                let op = match kind {
                    OpProduct::Times => "*",
                    OpProduct::Divide => "/",
                };
                self.arithmetic(op, left, right)?;
            }
            Node::OpPowerKind { left, right } => self.arithmetic("^", left, right)?,
            Node::CompareKind { kind, left, right } => {
                if let Some(switch) = self.switch(kind, left, right) {
                    return switch;
                }
                let op = match kind {
                    OpCompare::LessThan => "<",
                    OpCompare::GreaterThan => ">",
                    OpCompare::Equal => "=",
                    OpCompare::LessOrEqualThan => "<=",
                    OpCompare::GreaterOrEqualThan => ">=",
                    OpCompare::NonEqual => "<>",
                };
                self.binary(op, left, right)?;
            }
            Node::UnaryKind { kind, right } => match kind {
                OpUnary::Minus => {
                    self.text("-");
                    self.number_operand(right)?;
                }
                OpUnary::Percentage => {
                    self.number_operand(right)?;
                    self.text("%");
                }
            },
            Node::FunctionKind { kind, args } => {
                let name = kind.to_xlsx_string();
                let name = name
                    .trim_start_matches("_xlfn.")
                    .trim_start_matches("_xlws.");
                self.call(
                    Func::from_name(&kind.to_localized_name(get_default_language())),
                    name,
                    args,
                    top,
                )?;
            }
            Node::NamedFunctionKind { name, .. } => {
                let upper = name.to_ascii_uppercase();
                return Err(match upper.as_str() {
                    "TABLE" | "MULTIPLE.OPERATIONS" => Reason::DataTable,
                    _ => Reason::UnsupportedFunction(upper),
                });
            }
            Node::EmptyArgKind => self.text("0"),
            Node::SpillRangeOperator { .. } => return Err(Reason::ArrayFormula),
            Node::ParseErrorKind { .. } => return Err(Reason::Unparseable),
            Node::OpRangeKind { .. }
            | Node::ArrayKind(_)
            | Node::LambdaDefKind { .. }
            | Node::LambdaCallKind { .. }
            | Node::TableNameKind(_) => return Err(Reason::UnsupportedConstruct),
        }
        Ok(())
    }

    /// A function call; `f` is 8ball's function for Excel's `name`, if supported; `top` when the
    /// call is the whole formula.
    fn call(
        &mut self,
        f: Option<Func>,
        name: &str,
        args: &[Node],
        top: bool,
    ) -> Result<(), Reason> {
        if name == "INDIRECT" || name == "OFFSET" {
            return Err(Reason::IndirectOrOffset);
        }
        if name == "XLOOKUP" {
            return self.xlookup(args);
        }
        let Some(f) = f else {
            return Err(Reason::UnsupportedFunction(name.to_string()));
        };
        let date = matches!(
            f,
            Func::Year
                | Func::Month
                | Func::Day
                | Func::Date
                | Func::Edate
                | Func::Eomonth
                | Func::Days
                | Func::Weekday
                | Func::Networkdays
        );
        if date && self.book.date1904 {
            return Err(Reason::Date1904);
        }
        // Excel's NETWORKDAYS refuses text holidays (#VALUE!), which a list would skip.
        if f == Func::Networkdays {
            for a in &args[2.min(args.len())..] {
                if let Some(r) = self.rect(a)
                    && self.has_text(r?)
                {
                    return Err(Reason::TextValue);
                }
            }
        }
        match f {
            Func::Sumif
            | Func::Sumifs
            | Func::Countif
            | Func::Countifs
            | Func::Averageifs
            | Func::Minifs
            | Func::Maxifs => return self.conditional(f, args),
            Func::Sumproduct => return self.sumproduct(args),
            Func::Index => return self.index(args),
            Func::Match => return self.matching(args),
            Func::Vlookup | Func::Hlookup => return self.lookup(f, args, top),
            _ => {}
        }
        // The IRR guess only seeds the solver; with the cash flows expanded it would read as one.
        let args = if f == Func::Irr && args.len() == 2 {
            &args[..1]
        } else {
            args
        };
        // IF(X = "-", 0, X) with X text: the texts reaching X's branch read as numbers.
        let guard = (f == Func::If)
            .then(|| self.if_guard(args))
            .flatten()
            .filter(|g| self.guard_proves(args, g));
        if let Some(g) = guard {
            return self.guarded_if(args, g);
        }
        // IF(X = "-", "-", X * 2) with X the constant text "-": only one branch is reachable.
        if f == Func::If
            && let Some((k, sent)) = self.if_guard(args)
            && self.yields_text(&args[1]) != self.yields_text(&args[2])
            && let Some(live) = [1, 2].into_iter().find(|&i| sent[2 - i].is_empty())
            && let Some((cell, text)) = self.constant_source(k, POSSIBLE_DEPTH)
        {
            self.notes.push(Note::UnreachableBranch { cell, text });
            let outer = self.guard.replace((k, sent[live - 1].clone()));
            let done = self.expr(&args[live]);
            self.guard = outer;
            return done;
        }
        if f == Func::If
            && let Some(k) = self.display_guard(args)
        {
            self.notes.push(Note::DisplayText);
            self.out.push(Piece::Cell(k));
            return Ok(());
        }
        if f == Func::Na {
            self.notes.push(Note::NotAvailable);
        }
        if f == Func::Value && args.first().is_some_and(|a| self.yields_text(a)) {
            match self.konst(&args[0]) {
                Some(Ok(Konst::Text(t))) if plain_number(&t).is_some() => {}
                Some(Err(e)) => return Err(e),
                _ if self.plain_decimals(&args[0]) => {}
                _ => return Err(Reason::LocaleValue),
            }
        }
        // The arguments written as text: a number among them must be written exactly.
        let text_arg = |i: usize| match f {
            Func::Left
            | Func::Right
            | Func::Mid
            | Func::Upper
            | Func::Lower
            | Func::Trim
            | Func::Len => i == 0,
            Func::Concatenate => true,
            Func::Text => {
                i == 0
                    && matches!(args.get(1), Some(Node::StringKind(t))
                        if t.eq_ignore_ascii_case("general") || t == "@")
            }
            _ => false,
        };
        self.text(format!("{}(", f.name()));
        let mut first = true;
        for (i, a) in args.iter().enumerate() {
            let display = match f {
                Func::If => i > 0,
                Func::Iferror | Func::Ifna => i == 1,
                _ => false,
            };
            if display && matches!(a, Node::StringKind(_)) {
                // A text branch is display text (" ", "", "NA") beside a number; both branches
                // text is a text value.
                if f == Func::If && args[1..].iter().all(|b| matches!(b, Node::StringKind(_))) {
                    if !std::mem::take(&mut first) {
                        self.text(", ");
                    }
                    self.expr(a)?;
                    continue;
                }
                self.notes.push(Note::DisplayText);
                self.text(", 0");
            } else if f.accepts_list(i) || matches!(f, Func::And | Func::Or | Func::Xor) {
                self.list(a, &mut first)?;
            } else {
                if !std::mem::take(&mut first) {
                    self.text(", ");
                }
                if text_arg(i) {
                    self.text_operand(a)?;
                } else {
                    self.expr(a)?;
                }
            }
        }
        if first && !args.is_empty() && matches!(f, Func::Sum | Func::Count | Func::Min | Func::Max)
        {
            // Every cell of the ranges is blank, text or logical: Excel gives 0.
            self.out.pop();
            self.text("0");
            return Ok(());
        }
        self.text(")");
        Ok(())
    }

    /// `IF(c="-", 0, c)` or `IF(c<>"-", c, 0)` with `c` one formula cell: the cell itself. A
    /// formula cell that imports shows text only as display text, which 8ball reads as 0, so
    /// both branches give 8ball's value of `c`; the result differs from Excel's only where `c`
    /// shows another text (approximated, as display text).
    fn display_guard(&self, args: &[Node]) -> Option<Key> {
        let [Node::CompareKind { kind, left, right }, yes, no] = args else {
            return None;
        };
        let (cell, value) = match (kind, yes, no) {
            (OpCompare::Equal, Node::NumberKind(z), v)
            | (OpCompare::NonEqual, v, Node::NumberKind(z))
                if *z == 0.0 =>
            {
                let c = match (left.as_ref(), right.as_ref()) {
                    (c, Node::StringKind(_)) | (Node::StringKind(_), c) => c,
                    _ => return None,
                };
                (c, v)
            }
            _ => return None,
        };
        let single = |n: &Node| match self.rect(n) {
            Some(Ok(r)) if r.from == r.to => Some((r.sheet, r.from)),
            _ => None,
        };
        let k = single(cell)?;
        (single(value) == Some(k) && self.book.sheets[k.0].formulas.contains_key(&k.1)).then_some(k)
    }

    /// `B5="Yes"`, `"Yes"=B5`, `B5<>"Yes"`, `B5=0` with B5 a constant cell and B5 or the literal
    /// text → the switch's boolean input (negated for `<>`). `None` when the comparison is not of
    /// that shape or compares a formula cell.
    fn switch(&mut self, kind: &OpCompare, l: &Node, r: &Node) -> Option<Result<(), Reason>> {
        if !matches!(kind, OpCompare::Equal | OpCompare::NonEqual) {
            return None;
        }
        let (cell, literal) = match (l, r) {
            (Node::StringKind(_) | Node::NumberKind(_), c)
                if !matches!(c, Node::StringKind(_) | Node::NumberKind(_)) =>
            {
                (c, l)
            }
            (c, Node::StringKind(_) | Node::NumberKind(_)) => (c, r),
            _ => return None,
        };
        let k = match self.rect(cell)? {
            Ok(r) if r.from == r.to => (r.sheet, r.from),
            _ => return None,
        };
        let sheet = &self.book.sheets[k.0];
        let value = sheet.value(k.1);
        if !(is_text(value) || matches!(literal, Node::StringKind(_))) {
            return None;
        }
        if sheet.formulas.contains_key(&k.1) {
            // Compared per trial; the engine refuses (E028) a comparison of text with a number.
            return None;
        }
        let (literal, on) = match literal {
            Node::StringKind(t) => {
                let t = t.to_lowercase();
                let on = match value {
                    Data::String(s) => s.to_lowercase() == t,
                    Data::Empty => t.is_empty(),
                    _ => false,
                };
                (t, on)
            }
            Node::NumberKind(v) => (number(*v), false),
            _ => unreachable!("matched above"),
        };
        let switch = Switch {
            cell: k,
            literal,
            on,
        };
        self.notes.push(Note::Switch(switch.clone()));
        let not = *kind == OpCompare::NonEqual;
        if not {
            self.text("NOT(");
        }
        self.out.push(Piece::Switch(switch));
        if not {
            self.text(")");
        }
        Some(Ok(()))
    }

    /// VLOOKUP/HLOOKUP. A constant text key folds to the cell it finds; a numeric key looks up a
    /// table input made of the range, whose formula cells in the key line and the returned
    /// columns/rows become node references, with the key column/row sorted ascending (by cached
    /// value) for approximate match (else see [`Note::UnsortedAsExact`]).
    fn lookup(&mut self, f: Func, args: &[Node], top: bool) -> Result<(), Reason> {
        if !(3..=4).contains(&args.len()) {
            return Err(Reason::UnsupportedConstruct);
        }
        let horizontal = f == Func::Hlookup;
        let Some(r) = self.rect(&args[1]) else {
            // A lookup in a deleted table is #REF! itself.
            if matches!(args[1], Node::ErrorKind(IcError::REF)) && self.ref_as_missing {
                return self.expr(&args[1]);
            }
            return Err(match &args[1] {
                Node::ErrorKind(IcError::REF) => Reason::BrokenReference,
                Node::ErrorKind(_) => Reason::ErrorValue,
                _ => Reason::UnsupportedConstruct,
            });
        };
        let mut r = r?;
        let index = match &args[2] {
            Node::NumberKind(v) => Some(v.trunc()),
            _ => None,
        };
        let max = self.book.sheets[r.sheet].max;
        let whole = r.to;
        r.to = (r.to.0.min(max.0), r.to.1.min(max.1));
        // Blank columns (rows) past the used range up to a constant index stay: Excel reads 0.
        if let Some(i) = index.filter(|i| *i >= 1.0) {
            let last = |from: u32, to: u32| (from as f64 + i - 1.0).min(to as f64) as u32;
            if horizontal {
                r.to.0 = r.to.0.max(last(r.from.0, whole.0));
            } else {
                r.to.1 = r.to.1.max(last(r.from.1, whole.1));
            }
        }
        if r.from.0 > r.to.0 || r.from.1 > r.to.1 {
            return Err(Reason::UnsupportedConstruct); // the range is entirely blank
        }
        let cells = table_values(self.book, r);
        // Cell `j` of key line `i` (row `i` for VLOOKUP, column `i` for HLOOKUP), as a position.
        let at = |i: usize, j: usize| -> Pos {
            let (dr, dc) = if horizontal { (j, i) } else { (i, j) };
            (r.from.0 + dr as u32, r.from.1 + dc as u32)
        };
        let (lines, across) = if horizontal {
            (cells[0].len(), cells.len())
        } else {
            (cells.len(), cells[0].len())
        };
        let value = |i: usize, j: usize| self.book.sheets[r.sheet].value(at(i, j));
        let exact = match args.get(3) {
            None => false,
            Some(Node::EmptyArgKind) => true,
            Some(Node::NumberKind(v)) => *v == 0.0,
            Some(n) => logical(n) == Some(false),
        };

        // Constant text key: a literal or a constant cell holding text.
        let key = match &args[0] {
            Node::StringKind(s) => Some(Ok(s.clone())),
            k => match self.rect(k) {
                Some(Ok(kr)) if kr.from == kr.to => {
                    let ks = &self.book.sheets[kr.sheet];
                    match ks.value(kr.from) {
                        Data::String(s) if !ks.formulas.contains_key(&kr.from) => {
                            Some(Ok(s.clone()))
                        }
                        v if is_text(v) => Some(Err(Reason::TextLookupKey)),
                        _ => None,
                    }
                }
                _ => None,
            },
        };
        if let Some(key) = key {
            let key = key?;
            let want = key.to_lowercase();
            let Some(index) = index.filter(|i| *i >= 1.0 && *i <= across as f64) else {
                return Err(Reason::TextLookupKey);
            };
            let texts: Vec<Option<String>> = (0..lines)
                .map(|i| match value(i, 0) {
                    Data::String(s) => Some(s.to_lowercase()),
                    _ => None,
                })
                .collect();
            let found = if exact {
                if want.contains(['*', '?', '~']) {
                    return Err(Reason::TextLookupKey); // Excel's wildcards
                }
                texts.iter().position(|t| t.as_ref() == Some(&want))
            } else {
                let sorted: Vec<&String> = texts.iter().flatten().collect();
                if sorted
                    .windows(2)
                    .any(|w| collate(w[0], w[1]) == Some(Ordering::Greater))
                {
                    return Err(Reason::LookupNotSorted);
                }
                match texts.iter().rposition(|t| t.as_ref() == Some(&want)) {
                    Some(i) => Some(i),
                    None => last_at_most(&texts, &want)?,
                }
            };
            let Some(i) = found else {
                // Approximate match below the first key: Excel's #N/A.
                if exact {
                    return Err(Reason::TextLookupKey);
                }
                self.notes.push(Note::NotAvailable);
                self.text("(0/0)");
                return Ok(());
            };
            let found = (r.sheet, at(i, index as usize - 1));
            self.notes.push(Note::TextLookup { key, found });
            self.out.push(Piece::Cell(found));
            return Ok(());
        }

        // A constant number or blank key on a table keyed by text: Excel's #N/A.
        let constant_key = match &args[0] {
            Node::NumberKind(_) => true,
            k => matches!(self.rect(k), Some(Ok(kr)) if kr.from == kr.to
                && !self.book.sheets[kr.sheet].formulas.contains_key(&kr.from)),
        };
        if constant_key
            && (0..lines).any(|i| is_text(value(i, 0)))
            && (0..lines).all(|i| number_of(value(i, 0)).is_none() || value(i, 0) == &Data::Empty)
        {
            self.notes.push(Note::NotAvailable);
            self.text("(0/0)");
            return Ok(());
        }

        // Numeric key. The key line and every column/row a lookup can return must be numbers;
        // their formula cells are read per trial.
        let mut read: Vec<usize> = match index {
            Some(i) if i >= 1.0 && i <= across as f64 => vec![0, i as usize - 1],
            Some(_) => vec![0], // the engine refuses the index
            None => (0..across).collect(),
        };
        read.dedup();
        let refs: Vec<Key> = (0..lines)
            .flat_map(|i| read.iter().map(move |&j| at(i, j)))
            .filter(|p| self.book.sheets[r.sheet].formulas.contains_key(p))
            .map(|p| (r.sheet, p))
            .collect();
        // A returned column (row) of constant text cells: the lookup returns text.
        let constant = |i: usize, j: usize| {
            !self.book.sheets[r.sheet].formulas.contains_key(&at(i, j))
                && matches!(value(i, j), Data::String(_))
        };
        let text = index.is_some() && read.len() == 2 && (0..lines).all(|i| constant(i, read[1]));
        for i in 0..lines {
            for &j in &read {
                match value(i, j) {
                    _ if text && j == read[1] => {}
                    v if is_text(v) => return Err(Reason::TextValue),
                    Data::Error(calamine::CellErrorType::Ref) => {
                        return Err(Reason::BrokenReference);
                    }
                    Data::Error(_) => return Err(Reason::ErrorValue),
                    _ => {}
                }
            }
        }
        let keys: Vec<f64> = (0..lines)
            .map(|i| number_of(value(i, 0)).unwrap_or(0.0))
            .collect();
        let mut exact = exact;
        if !exact && keys.windows(2).any(|w| w[1] < w[0]) {
            // Excel's binary search returns an arbitrary row on unsorted keys. Accept exact match
            // only when the lookup is the whole formula and gives the workbook's own value.
            let key = match &args[0] {
                Node::NumberKind(v) => Some(*v),
                k => match self.rect(k) {
                    Some(Ok(kr)) if kr.from == kr.to => {
                        number_of(self.book.sheets[kr.sheet].value(kr.from))
                    }
                    _ => None,
                },
            };
            let cached = number_of(self.book.sheets[self.sheet].value(self.at));
            let agrees = match (top, key, index, cached) {
                (true, Some(key), Some(index), Some(cached)) => {
                    let table = table_input(self.book, r);
                    eightball_formula::func::lookup(&table, horizontal, key, index, 0.0) == cached
                }
                _ => false,
            };
            if !agrees {
                return Err(Reason::LookupNotSorted);
            }
            self.notes.push(Note::UnsortedAsExact);
            exact = true;
        }
        if text {
            self.notes.push(Note::TextTable(r));
        }
        self.text(format!("{}(", f.name()));
        self.expr(&args[0])?;
        self.text(", ");
        self.out.push(Piece::Table(r, refs));
        self.text(", ");
        self.expr(&args[2])?;
        match args.get(3) {
            Some(Node::EmptyArgKind) => self.text(", FALSE"),
            _ if exact => self.text(", FALSE"),
            Some(a) => {
                self.text(", ");
                self.expr(a)?;
            }
            None => {}
        }
        self.text(")");
        Ok(())
    }

    /// A constant: a literal, a constant cell (blank is [`Konst::Blank`]), a negated number, or
    /// constants joined with `&`. `None` when the node depends on a formula cell or is not a
    /// constant expression.
    fn konst(&self, n: &Node) -> Option<Result<Konst, Reason>> {
        Some(Ok(match n {
            Node::NumberKind(v) => Konst::Num(*v),
            Node::StringKind(t) => Konst::Text(t.clone()),
            Node::BooleanKind(b) => Konst::Bool(*b),
            Node::UnaryKind {
                kind: OpUnary::Minus,
                right,
            } => match self.konst(right)? {
                Ok(Konst::Num(v)) => Konst::Num(-v),
                Ok(_) => return Some(Err(Reason::TextValue)),
                Err(e) => return Some(Err(e)),
            },
            Node::OpConcatenateKind { left, right } => {
                let (l, r) = (self.konst(left)?, self.konst(right)?);
                return Some((|| Ok(Konst::Text(text_of(l?)? + &text_of(r?)?)))());
            }
            Node::FunctionKind { kind, args } => {
                return match kind.to_localized_name(get_default_language()).as_str() {
                    "MATCH" => self.match_known(args),
                    f @ ("LEFT" | "RIGHT" | "MID") => self.substring(f, args),
                    _ => None,
                };
            }
            n => {
                let r = match self.rect(n)? {
                    Ok(r) if r.from == r.to => r,
                    Ok(_) => return Some(Err(Reason::RangeOutsideAggregate)),
                    Err(e) => return Some(Err(e)),
                };
                let sheet = &self.book.sheets[r.sheet];
                if sheet.formulas.contains_key(&r.from) {
                    return None;
                }
                match sheet.value(r.from) {
                    Data::Empty => Konst::Blank,
                    Data::String(t) => Konst::Text(t.clone()),
                    Data::Bool(b) => Konst::Bool(*b),
                    Data::Error(calamine::CellErrorType::Ref) => {
                        return Some(Err(Reason::BrokenReference));
                    }
                    Data::Error(_) => return Some(Err(Reason::ErrorValue)),
                    v => match number_of(v) {
                        Some(x) => Konst::Num(x),
                        None => return Some(Err(Reason::TextValue)),
                    },
                }
            }
        }))
    }

    /// Every text `n` (read from cell `at`) can show, when the import can list them: literals,
    /// constant cells (a number as `&` writes it, blank as ""), `&`, LEFT/RIGHT/MID with literal
    /// counts, the branches of IF/IFS/CHOOSE/IFERROR/IFNA, every cell of an INDEX range of
    /// constants, and formula cells showing text through their own formulas (up to
    /// [`POSSIBLE_DEPTH`] cells deep). Errors are left out: Excel and the engine both propagate
    /// them. `None` when a value is unknown or there are more than [`MAX_POSSIBLE`].
    fn possible(&self, n: &Node, at: Key, depth: usize) -> Option<Vec<String>> {
        let literal = |n: &Node| match n {
            Node::NumberKind(v) if *v >= 0.0 => Some(v.trunc() as usize),
            _ => None,
        };
        let mut out: Vec<String> = match n {
            Node::StringKind(t) => vec![t.clone()],
            Node::NumberKind(v) => vec![general_text(*v)?],
            Node::OpConcatenateKind { left, right } => {
                let (l, r) = (
                    self.possible(left, at, depth)?,
                    self.possible(right, at, depth)?,
                );
                if l.len() * r.len() > MAX_POSSIBLE {
                    return None;
                }
                l.iter()
                    .flat_map(|a| r.iter().map(move |b| format!("{a}{b}")))
                    .collect()
            }
            Node::FunctionKind { kind, args } => {
                let f = kind.to_localized_name(get_default_language());
                match (f.as_str(), args.as_slice()) {
                    ("LEFT" | "RIGHT", [t, rest @ ..]) if rest.len() <= 1 => {
                        let k = rest.first().map_or(Some(1), literal)?;
                        self.possible(t, at, depth)?
                            .into_iter()
                            .map(|s| {
                                let len = s.chars().count();
                                let skip = if f == "LEFT" {
                                    0
                                } else {
                                    len.saturating_sub(k)
                                };
                                s.chars().skip(skip).take(k).collect()
                            })
                            .collect()
                    }
                    ("MID", [t, start, k]) => {
                        let (start, k) = (literal(start).filter(|s| *s >= 1)?, literal(k)?);
                        self.possible(t, at, depth)?
                            .into_iter()
                            .map(|s| s.chars().skip(start - 1).take(k).collect())
                            .collect()
                    }
                    ("IF" | "CHOOSE" | "IFS" | "IFERROR" | "IFNA", _) => {
                        let mut all = Vec::new();
                        for (i, a) in args.iter().enumerate() {
                            let branch = match f.as_str() {
                                "IF" | "CHOOSE" => i >= 1,
                                "IFS" => i % 2 == 1,
                                _ => true,
                            };
                            if branch {
                                all.extend(self.possible(a, at, depth)?);
                            }
                        }
                        if f == "IF" && args.len() < 3 {
                            return None; // FALSE, a logical
                        }
                        all
                    }
                    ("INDEX", [range, ..]) => {
                        let r = self.rect_at(range, at.1)?.ok()?;
                        let sheet = &self.book.sheets[r.sheet];
                        let mut all = Vec::new();
                        for row in r.from.0..=r.to.0.min(sheet.max.0) {
                            for col in r.from.1..=r.to.1.min(sheet.max.1) {
                                match sheet.value((row, col)) {
                                    Data::String(t)
                                        if !sheet.formulas.contains_key(&(row, col)) =>
                                    {
                                        all.push(t.clone());
                                    }
                                    _ => return None,
                                }
                            }
                        }
                        all
                    }
                    _ => return None,
                }
            }
            n => {
                let r = self.rect_at(n, at.1)?.ok()?;
                if r.from != r.to {
                    return None;
                }
                if let Some((k, texts)) = &self.guard
                    && *k == (r.sheet, r.from)
                {
                    return Some(texts.clone());
                }
                let sheet = &self.book.sheets[r.sheet];
                match (sheet.formulas.get(&r.from), sheet.value(r.from)) {
                    (Some(f), v) if is_text(v) && depth > 0 => {
                        let tree = parse_cell(
                            self.book,
                            &mut self.parser.borrow_mut(),
                            r.sheet,
                            r.from,
                            f,
                        )
                        .ok()?;
                        self.possible(&tree, (r.sheet, r.from), depth - 1)?
                    }
                    (Some(_), _) => return None,
                    (None, Data::String(t)) => vec![t.clone()],
                    (None, Data::Empty) => vec![String::new()],
                    (None, v) => vec![general_text(number_of(v)?)?],
                }
            }
        };
        out.sort_unstable();
        out.dedup();
        (out.len() <= MAX_POSSIBLE).then_some(out)
    }

    /// Whether every text `n` can show is a [`plain_decimal`], so Excel's reading of it as a
    /// number is the engine's `VALUE` in every locale.
    fn plain_decimals(&self, n: &Node) -> bool {
        self.possible(n, (self.sheet, self.at), POSSIBLE_DEPTH)
            .is_some_and(|all| all.iter().all(|s| plain_decimal(s)))
    }

    /// `IF(X = "lit", a, b)`, `IF(X <> "lit", a, b)` or with `"lit" = X`, where X is one cell
    /// showing text whose possible texts are known: X and, for `a` and `b`, the texts of X
    /// that reach it (compared as Excel does, ignoring case).
    fn if_guard(&self, args: &[Node]) -> Option<(Key, [Vec<String>; 2])> {
        let [Node::CompareKind { kind, left, right }, _, _] = args else {
            return None;
        };
        let equal = match kind {
            OpCompare::Equal => true,
            OpCompare::NonEqual => false,
            _ => return None,
        };
        let (x, lit) = match (left.as_ref(), right.as_ref()) {
            (x, Node::StringKind(lit)) | (Node::StringKind(lit), x) => (x, lit),
            _ => return None,
        };
        let r = self.rect(x)?.ok()?;
        if r.from != r.to || !self.yields_text(x) {
            return None;
        }
        let texts = self.possible(x, (self.sheet, self.at), POSSIBLE_DEPTH)?;
        let lit = lit.to_lowercase();
        let (same, other): (Vec<String>, Vec<String>) =
            texts.into_iter().partition(|t| t.to_lowercase() == lit);
        Some((
            (r.sheet, r.from),
            if equal { [same, other] } else { [other, same] },
        ))
    }

    /// For an `IF` with an [`Emitter::if_guard`]: whether every branch showing text beside a
    /// number branch reads as a number with `VALUE` given the texts that reach it.
    fn guard_proves(&mut self, args: &[Node], guard: &(Key, [Vec<String>; 2])) -> bool {
        let mut needed = false;
        for i in 1..=2 {
            if self.yields_text(&args[i]) && !self.yields_text(&args[3 - i]) {
                let outer = self.guard.replace((guard.0, guard.1[i - 1].clone()));
                let ok = self.plain_decimals(&args[i]);
                self.guard = outer;
                if !ok {
                    return false;
                }
                needed = true;
            }
        }
        needed
    }

    /// `IF(X = "lit", a, b)` with an [`Emitter::if_guard`] that [`Emitter::guard_proves`]: the
    /// branch reading X as a number with `VALUE`, the texts of X that reach each branch known.
    /// That branch is written last (`IF(X = "lit", other, VALUE(X)…)` or with `<>`): the
    /// engine's `IF` takes an error condition as false, so an error in X reaches `VALUE(X)` and
    /// stays an error, as in Excel.
    fn guarded_if(
        &mut self,
        args: &[Node],
        (k, sent): (Key, [Vec<String>; 2]),
    ) -> Result<(), Reason> {
        let Node::CompareKind { kind, left, right } = &args[0] else {
            unreachable!("if_guard: a comparison")
        };
        let number = if self.yields_text(&args[1]) && !self.yields_text(&args[2]) {
            1
        } else {
            2
        };
        let equal = matches!(kind, OpCompare::Equal) == (number == 2);
        self.text("IF(");
        self.operand(left)?;
        self.text(if equal { " = " } else { " <> " });
        self.operand(right)?;
        for i in [3 - number, number] {
            self.text(", ");
            let outer = self.guard.replace((k, sent[i - 1].clone()));
            let done = if i == number {
                self.number_operand(&args[i])
            } else {
                self.expr(&args[i])
            };
            self.guard = outer;
            done?;
        }
        self.text(")");
        Ok(())
    }

    /// The constant text cell that cell `k` is, or shows through formulas that are one
    /// reference (`=Sheet!A1`), up to `depth` of them; with its text.
    fn constant_source(&self, k: Key, depth: usize) -> Option<(Key, String)> {
        let sheet = &self.book.sheets[k.0];
        let Some(f) = sheet.formulas.get(&k.1) else {
            return match sheet.value(k.1) {
                Data::String(t) => Some((k, t.clone())),
                _ => None,
            };
        };
        if depth == 0 || sheet.special.contains_key(&k.1) {
            return None;
        }
        let tree = parse_cell(self.book, &mut self.parser.borrow_mut(), k.0, k.1, f).ok()?;
        let r = match &tree {
            Node::ReferenceKind { .. } => reference(&tree, k.1)?.ok()?,
            _ => return None,
        };
        self.constant_source((r.sheet, r.from), depth - 1)
    }

    /// [`Emitter::rect`] of a node read from cell `at`.
    fn rect_at(&self, n: &Node, at: Pos) -> Option<Result<Rect, Reason>> {
        match n {
            Node::NamedVariableKind { .. } | Node::DefinedNameKind(_) => self.rect(n),
            Node::ImplicitIntersection { child, .. } => self.rect_at(child, at),
            _ => reference(n, at),
        }
    }

    /// An operand of arithmetic: text that is a plain decimal in every case (see
    /// [`Emitter::possible`]) is read as a number with `VALUE`, as Excel converts it; other text
    /// is left to the engine, which refuses it (`E028`).
    fn number_operand(&mut self, n: &Node) -> Result<(), Reason> {
        if self.yields_text(n) && self.plain_decimals(n) {
            self.text("VALUE(");
            self.expr(n)?;
            self.text(")");
            return Ok(());
        }
        self.operand(n)
    }

    /// A conditional aggregate's criterion: constant ([`Crit`]) or compared per trial (an
    /// expression, or `"<op>" & expression`).
    fn criterion<'n>(&self, n: &'n Node) -> Result<Condition<'n>, Reason> {
        if let Node::OpConcatenateKind { left, right } = n
            && let Node::StringKind(op) = left.as_ref()
            && Criterion::split(op).1.is_empty()
        {
            let op = Criterion::split(op).0;
            match self.konst(right) {
                // Excel writes the number as text: 15 significant digits.
                Some(Ok(Konst::Num(x))) => return Ok(Condition::Known(Crit::Num(op, round15(x)))),
                None => {
                    return Ok(Condition::PerTrial {
                        op,
                        rounded: true,
                        value: right,
                    });
                }
                Some(_) => {}
            }
        }
        match self.konst(n) {
            Some(Ok(Konst::Num(x))) => Ok(Condition::Known(Crit::Num(Criterion::Eq, x))),
            // Excel reads a blank criterion cell as 0.
            Some(Ok(Konst::Blank)) => Ok(Condition::Known(Crit::Num(Criterion::Eq, 0.0))),
            Some(Ok(Konst::Text(t))) => Ok(Condition::Known(criteria::parse(&t)?)),
            Some(Ok(Konst::Bool(_))) => Err(Reason::UncertainCriteria),
            Some(Ok(Konst::Na)) => Err(Reason::ErrorValue),
            Some(Err(e)) => Err(e),
            None if matches!(n, Node::OpConcatenateKind { .. }) => Err(Reason::TextValue),
            None => Ok(Condition::PerTrial {
                op: Criterion::Eq,
                rounded: false,
                value: n,
            }),
        }
    }

    /// What a range cell holds; a formula cell with a text value is refused (text value).
    fn range_cell(&self, k: Key) -> Result<Cell<'_>, Reason> {
        let sheet = &self.book.sheets[k.0];
        if let Some(f) = sheet.formulas.get(&k.1) {
            return match sheet.value(k.1) {
                v if is_text(v) => Err(Reason::TextValue),
                Data::Bool(_) => Err(Reason::UncertainCriteria),
                _ => Ok(Cell::Formula {
                    quotes: f.contains('"'),
                }),
            };
        }
        Ok(match sheet.value(k.1) {
            Data::Empty => Cell::Blank,
            Data::String(t) => Cell::Text(t),
            Data::Bool(_) => Cell::Logical,
            Data::Error(calamine::CellErrorType::Ref) => return Err(Reason::BrokenReference),
            Data::Error(_) => return Err(Reason::ErrorValue),
            v => match number_of(v) {
                Some(x) => Cell::Number(x),
                None => return Err(Reason::UncertainCriteria), // ISO date or duration text
            },
        })
    }

    /// SUMIF(S), COUNTIF(S), AVERAGEIFS, MINIFS, MAXIFS. The ranges (one shape; SUMIF's sum range
    /// resized to its range's from the top-left, as Excel does) are clipped to the sheets' used
    /// area. Criteria whose outcome is known for every cell are evaluated here; when all are, the
    /// call folds to SUM/AVERAGE/MIN/MAX of the selected cells or a count. Otherwise it is the
    /// engine's function over table inputs: criteria ranges as [`Piece::Keys`], the value range
    /// as [`Piece::Table`], and a [`Piece::Mask`] for what is known here.
    fn conditional(&mut self, f: Func, args: &[Node]) -> Result<(), Reason> {
        fn pairs<'n>(e: &Emitter, a: &'n [Node]) -> Result<Vec<(Rect, &'n Node)>, Reason> {
            a.chunks(2)
                .map(|p| match p {
                    [r, c] => Ok((e.range_rect(r)?, c)),
                    _ => Err(Reason::UnsupportedConstruct),
                })
                .collect()
        }
        let (value, crits) = match f {
            Func::Sumif if (2..=3).contains(&args.len()) => {
                let crits = pairs(self, &args[..2])?;
                let r = crits[0].0;
                let value = match args.get(2) {
                    Some(v) => {
                        let v = self.range_rect(v)?;
                        Rect {
                            sheet: v.sheet,
                            from: v.from,
                            to: (v.from.0 + r.rows() - 1, v.from.1 + r.cols() - 1),
                        }
                    }
                    None => r,
                };
                (Some(value), crits)
            }
            Func::Countif | Func::Countifs if !args.is_empty() => (None, pairs(self, args)?),
            _ if args.len() >= 3 => (Some(self.range_rect(&args[0])?), pairs(self, &args[1..])?),
            _ => return Err(Reason::UnsupportedConstruct),
        };
        let (rows, cols) = (crits[0].0.rows(), crits[0].0.cols());
        let all: Vec<Rect> = value.into_iter().chain(crits.iter().map(|c| c.0)).collect();
        if all.iter().any(|r| r.rows() != rows || r.cols() != cols) {
            return Err(Reason::CriteriaShapes);
        }
        // Cells past every range's used area are blank: clip there.
        let used = |r: &Rect, i: usize| {
            let max = self.book.sheets[r.sheet].max;
            let (m, from) = if i == 0 {
                (max.0, r.from.0)
            } else {
                (max.1, r.from.1)
            };
            (m + 1).saturating_sub(from)
        };
        let clip_rows = all.iter().map(|r| used(r, 0)).max().unwrap_or(0).min(rows);
        let clip_cols = all.iter().map(|r| used(r, 1)).max().unwrap_or(0).min(cols);
        let clip = |r: Rect| Rect {
            sheet: r.sheet,
            from: r.from,
            to: (
                r.from.0 + clip_rows.max(1) - 1,
                r.from.1 + clip_cols.max(1) - 1,
            ),
        };
        let cells = (clip_rows * clip_cols) as usize;
        let at = |r: &Rect, i: usize| {
            (
                r.sheet,
                (
                    r.from.0 + i as u32 / clip_cols,
                    r.from.1 + i as u32 % clip_cols,
                ),
            )
        };
        let mut known = vec![true; cells];
        let mut per_trial = Vec::new();
        let mut blank_selected = true;
        let mut text = None;
        let area = |r: &Rect| (r.sheet, r.from, clip_rows, clip_cols);
        for (r, node) in &crits {
            let c = self.criterion(node)?;
            let key = (
                area(r),
                match &c {
                    Condition::Known(k) => Some(format!("{k:?}")),
                    Condition::PerTrial { .. } => None,
                },
            );
            let cached = self.book.selected.borrow().get(&key).cloned();
            let selection = match cached {
                Some(s) => s,
                None => {
                    let s = self.select(&c, cells, |i| at(r, i));
                    self.book.selected.borrow_mut().insert(key, s.clone());
                    s
                }
            };
            let (mask, varies) = selection?;
            blank_selected &= match &c {
                Condition::Known(k) => criteria::selects(k, &Cell::Blank)? == Some(true),
                Condition::PerTrial { op, .. } => *op == Criterion::Ne,
            };
            if let (Condition::Known(Crit::Text { .. }), None) = (&c, &text) {
                text = match self.konst(node) {
                    Some(Ok(Konst::Text(t))) => Some(t),
                    _ => Some(String::new()),
                };
            }
            match c {
                Condition::Known(Crit::Num(op, x)) if varies => {
                    per_trial.push((*r, Err((op, x))));
                }
                Condition::Known(_) => known.iter_mut().zip(mask.iter()).for_each(|(k, m)| *k &= m),
                Condition::PerTrial { op, rounded, value } => {
                    per_trial.push((*r, Ok((op, rounded, value))));
                }
            }
        }
        // Value cells that are not numbers are skipped (SUM: as 0).
        let mut numeric = vec![true; cells];
        if let Some(v) = value {
            let cached = self.book.numeric_in.borrow().get(&area(&v)).cloned();
            let (classes, refused) = match cached {
                Some(c) => c,
                None => {
                    let c = self.classify(cells, |i| at(&v, i));
                    self.book
                        .numeric_in
                        .borrow_mut()
                        .insert(area(&v), c.clone());
                    c
                }
            };
            for (i, &class) in classes.iter().enumerate() {
                // LibreOffice adds TRUE as 1; Excel's handling is not documented.
                if class == 2 && known[i] {
                    return Err(Reason::UncertainCriteria);
                }
                numeric[i] = class == 1;
            }
            if let Some(r) = refused {
                return Err(r);
            }
        }
        if let Some(t) = text {
            self.notes.push(Note::TextCriterion(t));
        }
        // Cells past the used area are blank, so only a count can include them.
        let past = if value.is_none() && blank_selected {
            u64::from(rows) * u64::from(cols) - cells as u64
        } else {
            0
        };

        if per_trial.is_empty() {
            let selected: Vec<usize> = (0..cells).filter(|&i| known[i] && numeric[i]).collect();
            let Some(v) = value else {
                self.text(number(selected.len() as f64 + past as f64));
                return Ok(());
            };
            if selected.is_empty() {
                self.text(if f == Func::Averageifs { "(0/0)" } else { "0" });
                return Ok(());
            }
            let name = match f {
                Func::Averageifs => "AVERAGE",
                Func::Minifs => "MIN",
                Func::Maxifs => "MAX",
                _ => "SUM",
            };
            self.text(format!("{name}("));
            let cells = selected.iter().map(|&i| at(&v, i)).collect();
            self.out.push(Piece::Cells(clip(v), cells));
            self.text(")");
            return Ok(());
        }

        let formulas = |r: Rect| -> Vec<Key> {
            (0..cells)
                .map(|i| at(&r, i))
                .filter(|k| self.book.sheets[k.0].formulas.contains_key(&k.1))
                .collect()
        };
        let name = match f {
            Func::Sumif => "SUMIFS".to_string(),
            Func::Countif => "COUNTIFS".to_string(),
            f => f.name(),
        };
        if past > 0 {
            self.text("(");
        }
        self.text(format!("{name}("));
        if let Some(v) = value {
            let v = clip(v);
            self.out.push(Piece::Table(v, formulas(v)));
            self.text(", ");
            if matches!(f, Func::Averageifs | Func::Minifs | Func::Maxifs) {
                known.iter_mut().zip(&numeric).for_each(|(k, n)| *k &= n);
            }
        }
        for (j, (r, c)) in per_trial.into_iter().enumerate() {
            if j > 0 {
                self.text(", ");
            }
            let r = clip(r);
            self.out.push(Piece::Keys(r, formulas(r)));
            match c {
                Err((op, x)) => self.text(format!(", \"{}{}\"", op.symbol(), number(x))),
                Ok((op, rounded, value)) => {
                    self.text(", ");
                    if rounded {
                        self.text(format!("\"{}\" & ", op.symbol()));
                    }
                    self.operand(value)?;
                }
            }
        }
        if known.contains(&false) {
            self.text(", ");
            self.out.push(Piece::Mask(clip(crits[0].0), known));
            self.text(", 1");
        }
        self.text(")");
        if past > 0 {
            self.text(format!(" + {past})"));
        }
        Ok(())
    }

    /// Which of `cells` cells (`at(i)`) criterion `c` selects (all for a per-trial criterion) and
    /// whether some depend on the trial.
    fn select(&self, c: &Condition, cells: usize, at: impl Fn(usize) -> Key) -> Selection {
        let mut varies = false;
        let mut mask = vec![true; cells];
        for (i, m) in mask.iter_mut().enumerate() {
            let cell = self.range_cell(at(i))?;
            match c {
                Condition::Known(k) => match criteria::selects(k, &cell)? {
                    Some(s) => *m = s,
                    None => varies = true,
                },
                // Blank and text cells are missing values to the engine, which matches them
                // as Excel does (`<>` only); text Excel may read as a number is not certain.
                Condition::PerTrial { .. } => match cell {
                    Cell::Text(t) if criteria::may_be_number(t) => {
                        return Err(Reason::UncertainCriteria);
                    }
                    Cell::Logical => return Err(Reason::UncertainCriteria),
                    _ => {}
                },
            }
        }
        Ok((mask.into(), varies))
    }

    /// A value range's [`Classes`].
    fn classify(&self, cells: usize, at: impl Fn(usize) -> Key) -> Classes {
        let mut classes = Vec::with_capacity(cells);
        for i in 0..cells {
            classes.push(match self.range_cell(at(i)) {
                Ok(Cell::Number(_) | Cell::Formula { .. }) => 1,
                Ok(Cell::Logical) => 2,
                Ok(_) => 0,
                Err(r) => return (classes.into(), Some(r)),
            });
        }
        (classes.into(), None)
    }

    /// A range argument's cells.
    fn range_rect(&self, n: &Node) -> Result<Rect, Reason> {
        match self.rect(n) {
            Some(r) => r,
            None => Err(Reason::UnsupportedConstruct),
        }
    }

    /// SUMPRODUCT(r1, r2, …) → (r1[1]*r2[1] + r1[2]*r2[2] + …); positions where a factor is
    /// blank, text or logical are 0, as in Excel.
    fn sumproduct(&mut self, args: &[Node]) -> Result<(), Reason> {
        let mut rects = Vec::new();
        for a in args {
            match self.rect(a) {
                Some(r) => rects.push(r?),
                None => return Err(Reason::RangeOutsideAggregate),
            }
        }
        let Some(&first) = rects.first() else {
            return Err(Reason::UnsupportedConstruct);
        };
        if rects
            .iter()
            .any(|r| r.rows() != first.rows() || r.cols() != first.cols())
        {
            return Err(Reason::SumproductShapes);
        }
        let mut terms: Vec<Vec<Key>> = Vec::new();
        let max = self.book.sheets[first.sheet].max;
        'pos: for dr in 0..first.rows().min((max.0 + 1).saturating_sub(first.from.0)) {
            for dc in 0..first.cols().min((max.1 + 1).saturating_sub(first.from.1)) {
                let mut term = Vec::new();
                for r in &rects {
                    match self.member((r.sheet, (r.from.0 + dr, r.from.1 + dc))) {
                        Member::Node(k) => term.push(k),
                        Member::Logical(_) | Member::Blank | Member::Text => continue 'pos,
                    }
                }
                terms.push(term);
            }
        }
        if terms.is_empty() {
            self.text("0");
            return Ok(());
        }
        self.text("(");
        for (i, term) in terms.into_iter().enumerate() {
            if i > 0 {
                self.text(" + ");
            }
            for (j, k) in term.into_iter().enumerate() {
                if j > 0 {
                    self.text("*");
                }
                self.out.push(Piece::Cell(k));
            }
        }
        self.text(")");
        Ok(())
    }

    /// LEFT(text, [n]), RIGHT(text, [n]), MID(text, start, n) of constants.
    fn substring(&self, f: &str, args: &[Node]) -> Option<Result<Konst, Reason>> {
        let mut vals = Vec::new();
        for a in args {
            match self.konst(a)? {
                Ok(k) => vals.push(k),
                Err(e) => return Some(Err(e)),
            }
        }
        Some((|| {
            let num = |i: usize, default: f64| match vals.get(i) {
                None => Ok(default),
                Some(Konst::Num(v)) if *v >= 0.0 => Ok(v.trunc()),
                Some(_) => Err(Reason::ErrorValue),
            };
            let text = text_of(vals.first().cloned().ok_or(Reason::UnsupportedConstruct)?)?;
            // Excel counts UTF-16 units: only certain where every character is one.
            if text.chars().any(|c| c.len_utf16() != 1) {
                return Err(Reason::UncertainCriteria);
            }
            let chars: Vec<char> = text.chars().collect();
            let len = chars.len();
            let (from, to) = match (f, args.len()) {
                ("LEFT", 1..=2) => (0, (num(1, 1.0)? as usize).min(len)),
                ("RIGHT", 1..=2) => (len.saturating_sub(num(1, 1.0)? as usize), len),
                ("MID", 3) => {
                    let start = num(1, 0.0)?;
                    if start < 1.0 {
                        return Err(Reason::ErrorValue);
                    }
                    let from = (start as usize - 1).min(len);
                    (from, (from + num(2, 0.0)? as usize).min(len))
                }
                _ => return Err(Reason::UnsupportedConstruct),
            };
            Ok(Konst::Text(chars[from..to].iter().collect()))
        })())
    }

    /// MATCH(key, range, [type]) whose key and compared cells are known at import: the position
    /// or `#N/A` ([`Konst::Na`]); a text key is reported folded. `None` when it depends on the
    /// trial (a key or a compared cell that is a formula).
    fn match_known(&self, args: &[Node]) -> Option<Result<Konst, Reason>> {
        let (r, kind) = match self.match_range(args) {
            Ok(x) => x,
            Err(e) => return Some(Err(e)),
        };
        let key = match self.konst(&args[0])? {
            Ok(k) => k,
            Err(e) => return Some(Err(e)),
        };
        let mut cells = Vec::new();
        for k in self.line(r) {
            match self.range_cell(k) {
                Ok(Cell::Formula { .. }) if matches!(key, Konst::Num(_)) => return None,
                Ok(c) => cells.push((k, c)),
                Err(e) => return Some(Err(e)),
            }
        }
        Some((|| {
            let found = match &key {
                Konst::Na => return Ok(Konst::Na),
                Konst::Num(x) => {
                    if kind != 0.0 && cells.iter().any(|(_, c)| !matches!(c, Cell::Number(_))) {
                        return Err(Reason::UncertainCriteria);
                    }
                    let v = |i: usize| match cells[i].1 {
                        Cell::Number(v) => v,
                        _ => f64::NAN,
                    };
                    let p = eightball_formula::func::find(cells.len(), v, *x, kind);
                    (!p.is_nan()).then(|| p as usize - 1)
                }
                Konst::Text(t) if kind == 0.0 && !t.is_empty() => {
                    // A lookup key is text as written (no operators, never read as a number).
                    let pattern = t.to_lowercase();
                    let wild = pattern.contains(['*', '?', '~']);
                    let want = Crit::Text {
                        eq: true,
                        pattern,
                        wild,
                    };
                    let mut found = None;
                    for (i, (_, c)) in cells.iter().enumerate() {
                        if criteria::selects(&want, c)? == Some(true) && !matches!(c, Cell::Blank) {
                            found = Some(i);
                            break;
                        }
                    }
                    if let Some(i) = found {
                        self.folded.borrow_mut().push(Note::TextLookup {
                            key: t.clone(),
                            found: cells[i].0,
                        });
                    }
                    found
                }
                Konst::Text(_) => return Err(Reason::TextLookupKey),
                Konst::Blank | Konst::Bool(_) => return Err(Reason::UncertainCriteria),
            };
            Ok(found.map_or(Konst::Na, |i| Konst::Num((i + 1) as f64)))
        })())
    }

    /// MATCH's range (one row or column) and type (a literal 1, 0 or -1; omitted 1).
    fn match_range(&self, args: &[Node]) -> Result<(Rect, f64), Reason> {
        if !(2..=3).contains(&args.len()) {
            return Err(Reason::UnsupportedConstruct);
        }
        let kind = match args.get(2) {
            None => 1.0,
            Some(n) => match self.konst(n) {
                Some(Ok(Konst::Num(t))) => {
                    t.trunc().signum() * f64::from(u8::from(t.trunc() != 0.0))
                }
                _ => return Err(Reason::UnsupportedConstruct),
            },
        };
        let r = self.range_rect(&args[1])?;
        if r.rows() > 1 && r.cols() > 1 {
            return Err(Reason::UnsupportedConstruct);
        }
        Ok((r, kind))
    }

    /// The cells of a one-row or one-column range, clipped to the sheet's used area.
    fn line(&self, r: Rect) -> Vec<Key> {
        self.clip(r)
            .map(|c| {
                (c.from.0..=c.to.0)
                    .flat_map(|row| (c.from.1..=c.to.1).map(move |col| (r.sheet, (row, col))))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A range clipped to its sheet's used area; `None` when it lies past it.
    fn clip(&self, r: Rect) -> Option<Rect> {
        let max = self.book.sheets[r.sheet].max;
        let to = (r.to.0.min(max.0), r.to.1.min(max.1));
        (to.0 >= r.from.0 && to.1 >= r.from.1).then_some(Rect { to, ..r })
    }

    /// XLOOKUP(key, lookup, return, [if_not_found]) with exact match, searching first to last:
    /// `INDEX(return, MATCH(key, lookup, 0))`, wrapped in `IFNA(…, if_not_found)`. Other match
    /// and search modes, a 2-D or differently sized return range, and a constant text key with
    /// Excel's wildcard characters (which MATCH would read as wildcards) are refused.
    fn xlookup(&mut self, args: &[Node]) -> Result<(), Reason> {
        let unsupported = || Reason::UnsupportedFunction("XLOOKUP".into());
        let given = |i: usize| args.get(i).filter(|a| !matches!(a, Node::EmptyArgKind));
        if !(3..=6).contains(&args.len())
            || given(4).is_some_and(|a| !matches!(a, Node::NumberKind(v) if *v == 0.0))
            || given(5).is_some_and(|a| !matches!(a, Node::NumberKind(v) if *v == 1.0))
        {
            return Err(unsupported());
        }
        let shape = |n: &Node| -> Result<Option<(u32, u32)>, Reason> {
            Ok(match self.rect(n) {
                Some(r) => {
                    let r = r?;
                    Some((r.to.0 - r.from.0 + 1, r.to.1 - r.from.1 + 1))
                }
                None => None,
            })
        };
        match (shape(&args[1])?, shape(&args[2])?) {
            (Some(l), Some(r)) if l == r && (l.0 == 1 || l.1 == 1) => {}
            _ => return Err(unsupported()),
        }
        if let Some(Ok(Konst::Text(t))) = self.konst(&args[0])
            && t.contains(['*', '?', '~'])
        {
            return Err(Reason::TextLookupKey);
        }
        let position = call_node(
            "MATCH",
            vec![args[0].clone(), args[1].clone(), Node::NumberKind(0.0)],
        );
        let found = call_node("INDEX", vec![args[2].clone(), position]);
        match given(3) {
            Some(fallback) => self.expr(&call_node("IFNA", vec![found, fallback.clone()])),
            None => self.expr(&found),
        }
    }

    /// MATCH: folded when known at import ([`Emitter::match_known`]), else the engine's MATCH on
    /// the range as a [`Piece::Keys`] table (blank and text cells never equal a number).
    fn matching(&mut self, args: &[Node]) -> Result<(), Reason> {
        match self.match_known(args) {
            Some(Ok(Konst::Num(p))) => {
                self.text(number(p));
                return Ok(());
            }
            Some(Ok(_)) => {
                self.notes.push(Note::NotAvailable);
                self.text("(0/0)");
                return Ok(());
            }
            Some(Err(e)) => return Err(e),
            None => {}
        }
        let (r, kind) = self.match_range(args)?;
        let cells = self.line(r);
        if self.yields_text(&args[0]) {
            // A text key: exact match on a line of constant text cells, as a text table.
            let c = self.clip(r).ok_or(Reason::TextLookupKey)?;
            if kind != 0.0
                || c != r
                || !cells
                    .iter()
                    .all(|&k| matches!(self.range_cell(k), Ok(Cell::Text(_))))
            {
                return Err(Reason::TextLookupKey);
            }
            self.notes.push(Note::TextTable(c));
            self.text("MATCH(");
            self.expr(&args[0])?;
            self.text(", ");
            self.out.push(Piece::Table(c, vec![]));
            self.text(", 0)");
            return Ok(());
        }
        for &k in &cells {
            match self.range_cell(k)? {
                Cell::Number(_) | Cell::Formula { quotes: false } => {}
                // Blank and text cells are missing values to the engine; with approximate match
                // Excel's binary search over them is not certain. A formula that may show text
                // (8ball's 0) could equal the key.
                Cell::Blank | Cell::Text(_) if kind == 0.0 => {}
                _ => return Err(Reason::UncertainCriteria),
            }
        }
        let Some(c) = self.clip(r) else {
            // Every cell blank: nothing to find.
            self.notes.push(Note::NotAvailable);
            self.text("(0/0)");
            return Ok(());
        };
        self.text("MATCH(");
        self.expr(&args[0])?;
        self.text(", ");
        let refs = self.formula_cells(c);
        self.out.push(Piece::Keys(c, refs));
        self.text(format!(", {})", number(kind)));
        Ok(())
    }

    fn formula_cells(&self, r: Rect) -> Vec<Key> {
        let s = &self.book.sheets[r.sheet];
        s.formulas
            .range((r.from.0, 0)..=(r.to.0, u32::MAX))
            .map(|(p, _)| *p)
            .filter(|p| p.1 >= r.from.1 && p.1 <= r.to.1)
            .map(|p| (r.sheet, p))
            .collect()
    }

    /// INDEX(range, row, column), or INDEX(2-D range, k) (refused). Constant indexes fold to
    /// the cell; otherwise the engine's INDEX on the range (narrowed to the row or column a
    /// constant index picks) as a table input, whose cells must be numbers or blank (0), and
    /// whose clipped part an index cannot pass: a MATCH over a range starting on the same row
    /// (column) and no longer.
    fn index_2d(&mut self, r: Rect, args: &[Node]) -> Result<(), Reason> {
        let index = |n: &Node| match self.konst(n) {
            Some(Ok(Konst::Num(v))) => Ok(Some(v.trunc())),
            Some(Ok(Konst::Na)) => Ok(Some(f64::NAN)),
            Some(Ok(_)) => Err(Reason::TextValue),
            Some(Err(e)) => Err(e),
            None => Ok(None),
        };
        let (row, col) = (index(&args[1])?, index(&args[2])?);
        if row.is_some_and(f64::is_nan) || col.is_some_and(f64::is_nan) {
            self.notes.push(Note::NotAvailable);
            self.text("(0/0)");
            return Ok(());
        }
        let inside = |v: f64, n: u32| v >= 1.0 && v <= f64::from(n);
        for (v, n) in [(row, r.rows()), (col, r.cols())] {
            match v {
                Some(0.0) => return Err(Reason::UnsupportedConstruct), // a whole row or column
                Some(v) if !inside(v, n) => return Err(Reason::ErrorValue), // #REF!
                _ => {}
            }
        }
        if let (Some(row), Some(col)) = (row, col) {
            let at = (r.from.0 + row as u32 - 1, r.from.1 + col as u32 - 1);
            self.out.push(Piece::Cell((r.sheet, at)));
            return Ok(());
        }
        let mut t = r;
        if let Some(row) = row {
            t.from.0 = r.from.0 + row as u32 - 1;
            t.to.0 = t.from.0;
        }
        if let Some(col) = col {
            t.from.1 = r.from.1 + col as u32 - 1;
            t.to.1 = t.from.1;
        }
        let c = self.clip(t).ok_or(Reason::UnsupportedConstruct)?;
        // An index along a clipped axis must stay inside the clipped table; along an axis indexed
        // by an exact MATCH of a line starting where the table does, only the line's number and
        // formula cells can be picked (blank and text cells never equal a number).
        let mut reach: [Option<Vec<bool>>; 2] = [None, None];
        for (axis, n, fixed) in [(0, &args[1], row.is_some()), (1, &args[2], col.is_some())] {
            if fixed {
                continue;
            }
            let (len, clipped) = if axis == 0 {
                (t.rows(), c.rows())
            } else {
                (t.cols(), c.cols())
            };
            let line = self.match_line(n, axis, t);
            match &line {
                Some((cells, _)) if cells.len() as u32 <= clipped => {}
                _ if clipped < len => return Err(Reason::UnsupportedConstruct),
                _ => {}
            }
            if let Some((cells, 0.0)) = line {
                let mut r = vec![false; clipped as usize];
                for (i, k) in cells.into_iter().enumerate() {
                    r[i] = matches!(self.range_cell(k)?, Cell::Number(_) | Cell::Formula { .. });
                }
                reach[axis] = Some(r);
            }
        }
        let reachable = |axis: usize, i: u32| reach[axis].as_ref().is_none_or(|r| r[i as usize]);
        // Every cell constant text: a table of text cells, and INDEX returns text.
        let text = (c.from.0..=c.to.0).all(|row| {
            (c.from.1..=c.to.1)
                .all(|col| matches!(self.range_cell((r.sheet, (row, col))), Ok(Cell::Text(_))))
        });
        for row in (c.from.0..=c.to.0).filter(|_| !text) {
            for col in c.from.1..=c.to.1 {
                match self.range_cell((r.sheet, (row, col)))? {
                    Cell::Number(_) | Cell::Blank | Cell::Formula { quotes: false } => {}
                    _ if !reachable(0, row - c.from.0) || !reachable(1, col - c.from.1) => {}
                    Cell::Text(_) => return Err(Reason::TextValue),
                    _ => return Err(Reason::UncertainCriteria),
                }
            }
        }
        if text {
            self.notes.push(Note::TextTable(c));
        }
        self.text("INDEX(");
        let refs = self.formula_cells(c);
        self.out.push(Piece::Table(c, refs));
        for (v, n) in [(row, &args[1]), (col, &args[2])] {
            self.text(", ");
            match v {
                Some(_) => self.text("1"),
                None => self.expr(n)?,
            }
        }
        self.text(")");
        Ok(())
    }

    /// When index `n` along `axis` (0 rows, 1 columns) of range `t` is a MATCH over a line
    /// along that axis starting where `t` does: the line's cells (clipped) and the MATCH type.
    fn match_line(&self, n: &Node, axis: usize, t: Rect) -> Option<(Vec<Key>, f64)> {
        let Node::FunctionKind { kind, args } = n else {
            return None;
        };
        if kind.to_localized_name(get_default_language()) != "MATCH" {
            return None;
        }
        let (m, kind) = self.match_range(args).ok()?;
        let (along, start, mstart) = if axis == 0 {
            (m.cols() == 1, t.from.0, m.from.0)
        } else {
            (m.rows() == 1, t.from.1, m.from.1)
        };
        (along && start == mstart).then(|| (self.line(m), kind))
    }

    /// INDEX(1-D range, k) → CHOOSE(k, cells…); blank cells read as 0. With a row and a column,
    /// see [`Emitter::index_2d`].
    fn index(&mut self, args: &[Node]) -> Result<(), Reason> {
        let r = match self.rect(&args[0]) {
            Some(r) => r?,
            None => return Err(Reason::UnsupportedConstruct),
        };
        if args.len() == 3 {
            return self.index_2d(r, args);
        }
        if args.len() != 2 || (r.rows() > 1 && r.cols() > 1) {
            return Err(Reason::Index2D);
        }
        // A line holding text: as INDEX(line, k, 1) (or (1, k) across), where a MATCH index may
        // show that its text cells cannot be picked.
        if self.has_text(r) {
            let one = Node::NumberKind(1.0);
            let args = if r.cols() == 1 {
                [args[0].clone(), args[1].clone(), one]
            } else {
                [args[0].clone(), one, args[1].clone()]
            };
            return self.index_2d(r, &args);
        }
        self.text("CHOOSE(");
        self.expr(&args[1])?;
        for m in self.members(r) {
            self.text(", ");
            match m {
                Member::Node(k) | Member::Logical(k) => self.out.push(Piece::Cell(k)),
                Member::Blank => self.text("0"),
                Member::Text => return Err(Reason::TextValue),
            }
        }
        self.text(")");
        Ok(())
    }
}

/// Approximate match of a text key the table lacks: Excel's binary search on keys sorted
/// ascending finds the last key below it (`None` when every key is above it, Excel's `#N/A`).
/// Every key must be text and compare with the lookup key by [`collate`].
fn last_at_most(texts: &[Option<String>], want: &str) -> Result<Option<usize>, Reason> {
    let mut last = None;
    let mut above = false;
    for (i, t) in texts.iter().enumerate() {
        let t = t.as_ref().ok_or(Reason::TextLookupKey)?;
        match collate(t, want).ok_or(Reason::TextLookupOrder)? {
            Ordering::Greater => above = true,
            _ if above => return Err(Reason::LookupNotSorted),
            _ => last = Some(i),
        }
    }
    Ok(last)
}

/// Excel's case-insensitive text order, where Excel's documented sort order and LibreOffice's
/// (ICU) collation agree: the first differing character decides when both are letters or
/// both digits (A–Z, 0–9), and digits, space and ASCII punctuation sort before letters, space
/// before punctuation; a text sorts after its prefix. `None` where they differ or cannot be
/// verified: hyphen and apostrophe (Excel ignores them), space or punctuation against a digit,
/// punctuation against punctuation, non-ASCII characters.
fn collate(a: &str, b: &str) -> Option<Ordering> {
    #[derive(PartialEq, PartialOrd)]
    enum Class {
        Space,
        Punct,
        Digit,
        Letter,
    }
    let class = |c: char| match c {
        ' ' => Some(Class::Space),
        '-' | '\'' => None,
        c if c.is_ascii_punctuation() => Some(Class::Punct),
        c if c.is_ascii_digit() => Some(Class::Digit),
        c if c.is_ascii_lowercase() => Some(Class::Letter),
        _ => None,
    };
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let at = a.chars().zip(b.chars()).position(|(x, y)| x != y);
    let Some(i) = at else {
        // One is a prefix of the other; Excel ignores a rest of only hyphens and apostrophes.
        let (short, long) = if a.len() <= b.len() {
            (&a, &b)
        } else {
            (&b, &a)
        };
        let rest = &long[short.len()..];
        if rest.chars().all(|c| c == '-' || c == '\'') && !rest.is_empty() {
            return None;
        }
        return Some(a.len().cmp(&b.len()));
    };
    let (x, y) = (a.chars().nth(i)?, b.chars().nth(i)?);
    let (cx, cy) = (class(x)?, class(y)?);
    match (&cx, &cy) {
        (Class::Letter, Class::Letter) | (Class::Digit, Class::Digit) => Some(x.cmp(&y)),
        (Class::Letter, _) | (_, Class::Letter) => cx.partial_cmp(&cy),
        (Class::Space, Class::Punct) | (Class::Punct, Class::Space) => cx.partial_cmp(&cy),
        _ => None,
    }
}

/// A literal logical: `TRUE`, `FALSE`, or `TRUE()`/`FALSE()` as LibreOffice writes them.
/// A call of Excel function `name` on `args`. IronCalc's function enum is private, so the
/// function comes from parsing `name(0)`.
fn call_node(name: &str, args: Vec<Node>) -> Node {
    let mut parser = ironcalc_base::expressions::parser::new_parser_english(
        vec!["Sheet1".into()],
        vec![],
        HashMap::new(),
    );
    let at = CellReferenceRC {
        sheet: "Sheet1".into(),
        column: 1,
        row: 1,
    };
    match parser.parse(&format!("{name}(0)"), &at) {
        Node::FunctionKind { kind, .. } => Node::FunctionKind { kind, args },
        other => unreachable!("{name} parses as a function call, not {other:?}"),
    }
}

fn logical(n: &Node) -> Option<bool> {
    match n {
        Node::BooleanKind(b) => Some(*b),
        Node::FunctionKind { kind, args } if args.is_empty() => {
            match kind.to_xlsx_string().as_str() {
                "TRUE" => Some(true),
                "FALSE" => Some(false),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Shortest text that parses back to the same `f64`.
fn number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{v}")
    } else {
        format!("{v:?}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collate_orders_only_where_excel_and_libreoffice_agree() {
        use Ordering::{Equal, Less};
        let cases = [
            ("France", "germany", Some(Less)),
            ("PERU", "peru", Some(Equal)),
            ("United States", "United States of America", Some(Less)),
            ("New Zealand", "Newark", Some(Less)), // space before letters
            ("Oil/Gas (X)", "Oil/Gas Distribution", Some(Less)), // punctuation before letters
            ("Zone 9", "Zone a", Some(Less)),      // digits before letters
            ("Zone 10", "Zone 9", Some(Less)),     // character by character
            ("a b", "a!", Some(Less)),             // space before punctuation
            ("Guinea", "Guinea-Bissau", Some(Less)),
            ("Guinea-Bissau", "Guinea-Conakry", Some(Less)),
            ("Guinea Bissau", "Guinea-Bissau", None), // Excel ignores hyphens
            ("ab", "ab-", None),
            ("a 1", "a1", None),               // space against a digit
            ("Telecom(x)", "Telecom.x", None), // punctuation against punctuation
            ("Côte", "Cote", None),
        ];
        for (a, b, want) in cases {
            assert_eq!(collate(a, b), want, "{a} vs {b}");
            assert_eq!(collate(b, a), want.map(Ordering::reverse), "{b} vs {a}");
        }
    }
}
