//! # eightball-formula
//!
//! Excel-compatible formulas over named model nodes. Parsing uses IronCalc (ADR-0004); the
//! parse tree is lowered to a small typed IR evaluated over blocks of trials at once.

pub mod ast;
pub mod func;
pub mod program;
pub mod text;

pub use ast::{BinOp, Expr, LowerError, UnOp};
pub use func::Func;
pub use program::{Ctx, Def, Node, Phase, Program, Shape, Val};
