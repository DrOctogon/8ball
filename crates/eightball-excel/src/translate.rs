//! One formula (IronCalc parse tree) → an 8ball expression template whose cell references are
//! filled in with node names once every node is named.

use std::collections::HashMap;

use calamine::Data;
use eightball_formula::Func;
use ironcalc_base::expressions::parser::{Node, Parser};
use ironcalc_base::expressions::token::{Error as IcError, OpCompare, OpProduct, OpSum, OpUnary};
use ironcalc_base::expressions::types::CellReferenceRC;
use ironcalc_base::language::get_default_language;

use crate::Reason;
use crate::workbook::{Book, Pos};

/// A cell anywhere in the workbook: (sheet index, position).
pub(crate) type Key = (usize, Pos);

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Piece {
    Text(String),
    Cell(Key),
}

#[derive(Debug, Clone)]
pub(crate) struct Translation {
    pub pieces: Vec<Piece>,
    /// Contains `#N/A`, imported as NaN.
    pub approximated: bool,
}

impl Translation {
    pub fn cells(&self) -> impl Iterator<Item = Key> + '_ {
        self.pieces.iter().filter_map(|p| match p {
            Piece::Cell(k) => Some(*k),
            Piece::Text(_) => None,
        })
    }
}

/// A rectangular block of cells, inclusive, 0-based.
#[derive(Debug, Clone, Copy)]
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
) -> Result<Translation, Reason> {
    if external_link(formula) {
        return Err(Reason::ExternalLink);
    }
    let ctx = CellReferenceRC {
        sheet: book.sheets[sheet].name.clone(),
        column: at.1 as i32 + 1,
        row: at.0 as i32 + 1,
    };
    let tree = parser.parse(formula, &ctx);
    let mut e = Emitter {
        book,
        names,
        at,
        out: Vec::new(),
        approximated: false,
    };
    e.expr(&tree)?;
    Ok(Translation {
        pieces: e.out,
        approximated: e.approximated,
    })
}

struct Emitter<'a> {
    book: &'a Book,
    names: &'a Names,
    at: Pos,
    out: Vec<Piece>,
    approximated: bool,
}

/// What a cell inside a range contributes, by its (cached) value type: aggregates skip blank,
/// text and logical cells, SUMPRODUCT reads them as 0, INDEX returns them.
enum Member {
    Node(Key),
    Logical(Key),
    Blank,
    Text,
}

impl Emitter<'_> {
    fn text(&mut self, s: impl Into<String>) {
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

    fn binary(&mut self, op: &str, l: &Node, r: &Node) -> Result<(), Reason> {
        self.operand(l)?;
        self.text(format!(" {op} "));
        self.operand(r)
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
                for m in self.members(r) {
                    if let Member::Node(k) = m {
                        sep(self, first);
                        self.out.push(Piece::Cell(k));
                    }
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
        match n {
            Node::NumberKind(v) => self.text(number(*v)),
            Node::BooleanKind(b) => self.text(if *b { "TRUE" } else { "FALSE" }),
            Node::StringKind(_) | Node::OpConcatenateKind { .. } => {
                return Err(Reason::TextNotYetSupported);
            }
            Node::ErrorKind(IcError::NA) => {
                self.approximated = true;
                self.text("(0/0)");
            }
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
                self.binary(op, left, right)?;
            }
            Node::OpProductKind { kind, left, right } => {
                let op = match kind {
                    OpProduct::Times => "*",
                    OpProduct::Divide => "/",
                };
                self.binary(op, left, right)?;
            }
            Node::OpPowerKind { left, right } => self.binary("^", left, right)?,
            Node::CompareKind { kind, left, right } => {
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
                    self.operand(right)?;
                }
                OpUnary::Percentage => {
                    self.operand(right)?;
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

    /// A function call; `f` is 8ball's function for Excel's `name`, if supported.
    fn call(&mut self, f: Option<Func>, name: &str, args: &[Node]) -> Result<(), Reason> {
        if name == "INDIRECT" || name == "OFFSET" {
            return Err(Reason::IndirectOrOffset);
        }
        let Some(f) = f else {
            return Err(Reason::UnsupportedFunction(name.to_string()));
        };
        match f {
            Func::Sumproduct => return self.sumproduct(args),
            Func::Index => return self.index(args),
            _ => {}
        }
        // The IRR guess only seeds the solver; with the cash flows expanded it would read as one.
        let args = if f == Func::Irr && args.len() == 2 {
            &args[..1]
        } else {
            args
        };
        self.text(format!("{}(", f.name()));
        let mut first = true;
        for (i, a) in args.iter().enumerate() {
            if f.accepts_list(i) || matches!(f, Func::And | Func::Or | Func::Xor) {
                self.list(a, &mut first)?;
            } else {
                if !std::mem::take(&mut first) {
                    self.text(", ");
                }
                self.expr(a)?;
            }
        }
        self.text(")");
        Ok(())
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

    /// INDEX(1-D range, k) → CHOOSE(k, cells…); blank cells read as 0.
    fn index(&mut self, args: &[Node]) -> Result<(), Reason> {
        if args.len() != 2 {
            return Err(Reason::Index2D);
        }
        let r = match self.rect(&args[0]) {
            Some(r) => r?,
            None => return Err(Reason::UnsupportedConstruct),
        };
        if r.rows() > 1 && r.cols() > 1 {
            return Err(Reason::Index2D);
        }
        self.text("CHOOSE(");
        self.expr(&args[1])?;
        for m in self.members(r) {
            self.text(", ");
            match m {
                Member::Node(k) | Member::Logical(k) => self.out.push(Piece::Cell(k)),
                Member::Blank => self.text("0"),
                Member::Text => return Err(Reason::TextNotYetSupported),
            }
        }
        self.text(")");
        Ok(())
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
