//! 8ball's typed expression IR, lowered from IronCalc's parse tree.

use std::collections::HashMap;

use ironcalc_base::expressions::parser::{Node as IcNode, new_parser_english};
use ironcalc_base::expressions::token::{OpCompare, OpProduct, OpSum, OpUnary};
use ironcalc_base::expressions::types::CellReferenceRC;

use crate::func::Func;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Pct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
    /// Reference to a node by index in the program.
    Node(usize),
    Unary(UnOp, Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    Call(Func, Vec<Expr>),
}

impl Expr {
    /// Node indices referenced by this expression.
    pub fn refs(&self, out: &mut Vec<usize>) {
        match self {
            Expr::Num(_) => {}
            Expr::Node(i) => out.push(*i),
            Expr::Unary(_, a) => a.refs(out),
            Expr::Bin(_, a, b) => {
                a.refs(out);
                b.refs(out);
            }
            Expr::Call(_, args) => args.iter().for_each(|a| a.refs(out)),
        }
    }
}

/// A lowering error with a human-readable message.
#[derive(Debug, Clone, PartialEq)]
pub struct LowerError {
    pub code: &'static str,
    pub message: String,
}

fn err(code: &'static str, message: impl Into<String>) -> LowerError {
    LowerError {
        code,
        message: message.into(),
    }
}

/// Resolves identifiers and A1 cell references to node indices.
pub struct Resolver<'a> {
    /// lowercase name → node index
    pub names: &'a HashMap<String, usize>,
    /// A1 cell → node name (from the model's grid mapping)
    pub cells: &'a HashMap<String, String>,
}

pub fn parse(src: &str, r: &Resolver) -> Result<Expr, LowerError> {
    let src = src.trim();
    let src = src.strip_prefix('=').unwrap_or(src);
    if src.is_empty() {
        return Err(err("E020", "empty expression"));
    }
    let mut parser = new_parser_english(vec!["Model".into()], vec![], HashMap::new());
    let ctx = CellReferenceRC {
        sheet: "Model".into(),
        column: 1,
        row: 1,
    };
    lower(&parser.parse(src, &ctx), r)
}

fn col_name(mut c: i32) -> String {
    let mut s = Vec::new();
    while c > 0 {
        let m = ((c - 1) % 26) as u8;
        s.push(b'A' + m);
        c = (c - 1) / 26;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

fn lower(n: &IcNode, r: &Resolver) -> Result<Expr, LowerError> {
    use IcNode as N;
    let b = |n: &IcNode| lower(n, r).map(Box::new);
    Ok(match n {
        N::NumberKind(v) => Expr::Num(*v),
        N::BooleanKind(v) => Expr::Num(f64::from(u8::from(*v))),
        N::NamedVariableKind { name, .. } => match r.names.get(&name.to_ascii_lowercase()) {
            Some(&i) => Expr::Node(i),
            None => return Err(err("E021", format!("unknown name '{name}'"))),
        },
        N::DefinedNameKind((name, ..)) => match r.names.get(&name.to_ascii_lowercase()) {
            Some(&i) => Expr::Node(i),
            None => return Err(err("E021", format!("unknown name '{name}'"))),
        },
        N::ReferenceKind {
            sheet_name: None,
            absolute_row,
            absolute_column,
            row,
            column,
            ..
        } => {
            // Relative references are offsets from the parse context A1.
            let row = if *absolute_row { *row } else { row + 1 };
            let col = if *absolute_column {
                *column
            } else {
                column + 1
            };
            let cell = format!("{}{row}", col_name(col));
            let name = r.cells.get(&cell).ok_or_else(|| {
                err(
                    "E021",
                    format!("cell {cell} is not mapped to a model node (see grid.cells)"),
                )
            })?;
            match r.names.get(&name.to_ascii_lowercase()) {
                Some(&i) => Expr::Node(i),
                None => {
                    return Err(err(
                        "E021",
                        format!("cell {cell} maps to unknown name '{name}'"),
                    ));
                }
            }
        }
        N::UnaryKind { kind, right } => Expr::Unary(
            match kind {
                OpUnary::Minus => UnOp::Neg,
                OpUnary::Percentage => UnOp::Pct,
            },
            b(right)?,
        ),
        N::OpSumKind { kind, left, right } => Expr::Bin(
            match kind {
                OpSum::Add => BinOp::Add,
                OpSum::Minus => BinOp::Sub,
            },
            b(left)?,
            b(right)?,
        ),
        N::OpProductKind { kind, left, right } => Expr::Bin(
            match kind {
                OpProduct::Times => BinOp::Mul,
                OpProduct::Divide => BinOp::Div,
            },
            b(left)?,
            b(right)?,
        ),
        N::OpPowerKind { left, right } => Expr::Bin(BinOp::Pow, b(left)?, b(right)?),
        N::CompareKind { kind, left, right } => Expr::Bin(
            match kind {
                OpCompare::LessThan => BinOp::Lt,
                OpCompare::LessOrEqualThan => BinOp::Le,
                OpCompare::GreaterThan => BinOp::Gt,
                OpCompare::GreaterOrEqualThan => BinOp::Ge,
                OpCompare::Equal => BinOp::Eq,
                OpCompare::NonEqual => BinOp::Ne,
            },
            b(left)?,
            b(right)?,
        ),
        N::FunctionKind { kind, args } => {
            let name = format!("{kind:?}").to_ascii_uppercase();
            let f = Func::from_name(&name)
                .ok_or_else(|| err("E023", format!("function {name} is not supported yet")))?;
            let args = args
                .iter()
                .map(|a| lower(a, r))
                .collect::<Result<Vec<_>, _>>()?;
            f.check_arity(args.len()).map_err(|m| err("E023", m))?;
            Expr::Call(f, args)
        }
        N::NamedFunctionKind { name, .. } => {
            return Err(err(
                "E023",
                format!("function {} is not supported", name.to_ascii_uppercase()),
            ));
        }
        N::ParseErrorKind { message, .. } => {
            return Err(err("E020", format!("syntax error: {message}")));
        }
        N::StringKind(_) => return Err(err("E024", "text values are not supported in formulas")),
        N::ErrorKind(e) => return Err(err("E020", format!("error literal {e}"))),
        N::ImplicitIntersection { child, .. } => lower(child, r)?,
        other => {
            return Err(err(
                "E023",
                format!("unsupported construct: {}", construct_name(other)),
            ));
        }
    })
}

fn construct_name(n: &IcNode) -> &'static str {
    use IcNode as N;
    match n {
        N::RangeKind { .. } | N::OpRangeKind { .. } => "cell range",
        N::ReferenceKind { .. } | N::WrongReferenceKind { .. } | N::WrongRangeKind { .. } => {
            "reference to another sheet"
        }
        N::OpConcatenateKind { .. } => "text concatenation (&)",
        N::ArrayKind(_) => "array literal",
        N::LambdaDefKind { .. } | N::LambdaCallKind { .. } => "LAMBDA",
        N::TableNameKind(_) => "table reference",
        N::SpillRangeOperator { .. } => "spill operator",
        N::EmptyArgKind => "empty argument",
        _ => "expression",
    }
}
