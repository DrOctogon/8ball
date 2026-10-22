//! Model → dependency-ordered program of nodes, and vectorized evaluation.

use std::collections::HashMap;
use std::sync::Arc;

use eightball_model::{Diagnostic, InputValue, Model, NodeKind, Param, Severity};

use crate::ast::{self, BinOp, Expr, LowerError, Resolver, UnOp};
use crate::func::Func;

/// Value of a node over a block of trials.
#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    /// Same value in every trial.
    Const(f64),
    /// One value per trial in the block.
    Trials(Vec<f64>),
    /// A constant list (vector input); only valid as an aggregate argument.
    List(Arc<Vec<f64>>),
}

impl Val {
    #[inline]
    pub fn at(&self, t: usize) -> f64 {
        match self {
            Val::Const(c) => *c,
            Val::Trials(v) => v[t],
            Val::List(_) => f64::NAN,
        }
    }

    /// Materialize as `n` per-trial values.
    pub fn to_trials(&self, n: usize) -> Vec<f64> {
        match self {
            Val::Trials(v) => v.clone(),
            other => (0..n).map(|t| other.at(t)).collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Scalar,
    List,
    Text,
}

#[derive(Debug, Clone)]
pub enum Def {
    /// Deterministic input.
    Const(Val),
    /// Uncertain input. `params[i]` is the compiled expression for the distribution's i-th
    /// parameter when it is an expression (literal parameters are `None`).
    Assumption {
        params: Vec<Option<Expr>>,
    },
    /// Assumption fed by a forecast (`from_forecast`), sampled by the forecasting engine.
    ForecastAssumption,
    Formula(Expr),
    /// Optimization decision variable; its value is supplied per evaluation.
    Decision,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub name: String,
    pub kind: NodeKind,
    pub shape: Shape,
    pub def: Def,
}

#[derive(Debug, Clone)]
pub struct Program {
    pub nodes: Vec<Node>,
    /// Topological evaluation order (dependencies first).
    pub order: Vec<usize>,
    names: HashMap<String, usize>,
    cells: HashMap<String, String>,
    /// Direct dependencies of each node.
    pub deps: Vec<Vec<usize>>,
}

fn diag(code: &'static str, path: String, message: String) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code,
        path,
        message,
    }
}

impl Program {
    /// Compile a model. Returns every formula/graph problem at once on failure.
    /// Assumes the model passed `eightball_model::validate` (names unique and well-formed).
    pub fn compile(model: &Model) -> Result<Program, Vec<Diagnostic>> {
        let mut nodes = Vec::new();
        for (name, v) in &model.inputs {
            let (shape, val) = match v {
                InputValue::Number(x) => (Shape::Scalar, Val::Const(*x)),
                InputValue::Bool(b) => (Shape::Scalar, Val::Const(f64::from(u8::from(*b)))),
                InputValue::Vector(xs) => (Shape::List, Val::List(Arc::new(xs.clone()))),
                InputValue::Text(_) => (Shape::Text, Val::Const(f64::NAN)),
            };
            nodes.push(Node {
                name: name.clone(),
                kind: NodeKind::Input,
                shape,
                def: Def::Const(val),
            });
        }
        for (name, a) in &model.assumptions {
            let def = if a.from_forecast.is_some() {
                Def::ForecastAssumption
            } else {
                Def::Assumption { params: vec![] }
            };
            nodes.push(Node {
                name: name.clone(),
                kind: NodeKind::Assumption,
                shape: Shape::Scalar,
                def,
            });
        }
        for name in model.formulas.keys() {
            nodes.push(Node {
                name: name.clone(),
                kind: NodeKind::Formula,
                shape: Shape::Scalar,
                def: Def::Formula(Expr::Num(0.0)),
            });
        }
        for name in model.decisions.keys() {
            nodes.push(Node {
                name: name.clone(),
                kind: NodeKind::Decision,
                shape: Shape::Scalar,
                def: Def::Decision,
            });
        }
        let names: HashMap<String, usize> = nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.name.to_ascii_lowercase(), i))
            .collect();
        let cells: HashMap<String, String> = model
            .grid
            .as_ref()
            .map(|g| {
                g.cells
                    .iter()
                    .map(|(c, n)| (c.clone(), n.clone()))
                    .collect()
            })
            .unwrap_or_default();

        let mut program = Program {
            nodes,
            order: vec![],
            names,
            cells,
            deps: vec![],
        };
        let mut errors = Vec::new();

        // Compile formulas and expression parameters.
        for (name, src) in &model.formulas {
            let i = program.names[&name.to_ascii_lowercase()];
            match program.compile_expr(src) {
                Ok(e) => program.nodes[i].def = Def::Formula(e),
                Err(e) => errors.push(diag(e.code, format!("formulas.{name}"), e.message)),
            }
        }
        for (name, a) in &model.assumptions {
            let Some(d) = &a.dist else { continue };
            let i = program.names[&name.to_ascii_lowercase()];
            let mut params = Vec::new();
            for (field, p) in d.params() {
                match p {
                    Param::Number(_) => params.push(None),
                    Param::Expr(src) => match program.compile_expr(src) {
                        Ok(e) => params.push(Some(e)),
                        Err(e) => {
                            errors.push(diag(
                                e.code,
                                format!("assumptions.{name}.dist.{field}"),
                                e.message,
                            ));
                            params.push(None);
                        }
                    },
                }
            }
            program.nodes[i].def = Def::Assumption { params };
        }
        if !errors.is_empty() {
            return Err(errors);
        }

        program.deps = program
            .nodes
            .iter()
            .map(|n| {
                let mut r = Vec::new();
                match &n.def {
                    Def::Formula(e) => e.refs(&mut r),
                    Def::Assumption { params } => {
                        params.iter().flatten().for_each(|e| e.refs(&mut r))
                    }
                    _ => {}
                }
                r.sort_unstable();
                r.dedup();
                r
            })
            .collect();

        // Topological order (Kahn), stable in declaration order.
        let n = program.nodes.len();
        let mut indegree: Vec<usize> = program.deps.iter().map(Vec::len).collect();
        let mut dependents = vec![Vec::new(); n];
        for (i, ds) in program.deps.iter().enumerate() {
            for &d in ds {
                dependents[d].push(i);
            }
        }
        let mut ready: std::collections::BTreeSet<usize> =
            (0..n).filter(|&i| indegree[i] == 0).collect();
        while let Some(i) = ready.pop_first() {
            program.order.push(i);
            for &j in &dependents[i] {
                indegree[j] -= 1;
                if indegree[j] == 0 {
                    ready.insert(j);
                }
            }
        }
        if program.order.len() < n {
            let stuck: Vec<&str> = (0..n)
                .filter(|&i| indegree[i] > 0)
                .map(|i| program.nodes[i].name.as_str())
                .collect();
            for &name in &stuck {
                let i = program.names[&name.to_ascii_lowercase()];
                let section = match program.nodes[i].kind {
                    NodeKind::Assumption => "assumptions",
                    _ => "formulas",
                };
                errors.push(diag(
                    "E022",
                    format!("{section}.{name}"),
                    format!("circular reference among: {}", stuck.join(", ")),
                ));
            }
            return Err(errors);
        }
        Ok(program)
    }

    /// Compile an expression against this program's names (formulas, constraints, parameters).
    pub fn compile_expr(&self, src: &str) -> Result<Expr, LowerError> {
        let e = ast::parse(
            src,
            &Resolver {
                names: &self.names,
                cells: &self.cells,
            },
        )?;
        self.check_shapes(&e, false)?;
        Ok(e)
    }

    fn check_shapes(&self, e: &Expr, list_ok: bool) -> Result<(), LowerError> {
        match e {
            Expr::Num(_) => Ok(()),
            Expr::Node(i) => {
                let n = &self.nodes[*i];
                match n.shape {
                    Shape::Scalar => Ok(()),
                    Shape::List if list_ok => Ok(()),
                    Shape::List => Err(LowerError {
                        code: "E024",
                        message: format!(
                            "'{}' is a list; use it inside SUM, AVERAGE, NPV, INDEX, …",
                            n.name
                        ),
                    }),
                    Shape::Text => Err(LowerError {
                        code: "E024",
                        message: format!(
                            "'{}' is text and cannot be used in a calculation",
                            n.name
                        ),
                    }),
                }
            }
            Expr::Unary(_, a) => self.check_shapes(a, false),
            Expr::Bin(_, a, b) => {
                self.check_shapes(a, false)?;
                self.check_shapes(b, false)
            }
            Expr::Call(f, args) => {
                for (i, a) in args.iter().enumerate() {
                    self.check_shapes(a, f.accepts_list(i) && matches!(a, Expr::Node(_)))?;
                }
                Ok(())
            }
        }
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.names.get(&name.to_ascii_lowercase()).copied()
    }

    /// Evaluate `e` over a block of `n` trials given the values of all nodes it references.
    pub fn eval(&self, e: &Expr, env: &[Val], n: usize) -> Val {
        match e {
            Expr::Num(v) => Val::Const(*v),
            Expr::Node(i) => env[*i].clone(),
            Expr::Unary(op, a) => {
                let a = self.eval(a, env, n);
                match op {
                    UnOp::Neg => map1(&a, n, |x| -x),
                    UnOp::Pct => map1(&a, n, |x| x / 100.0),
                }
            }
            Expr::Bin(op, a, b) => {
                let (a, b) = (self.eval(a, env, n), self.eval(b, env, n));
                let t = |c: bool| f64::from(u8::from(c));
                match op {
                    BinOp::Add => map2(&a, &b, n, |x, y| x + y),
                    BinOp::Sub => map2(&a, &b, n, |x, y| x - y),
                    BinOp::Mul => map2(&a, &b, n, |x, y| x * y),
                    BinOp::Div => map2(&a, &b, n, |x, y| x / y),
                    BinOp::Pow => map2(&a, &b, n, f64::powf),
                    BinOp::Lt => map2(&a, &b, n, |x, y| t(x < y)),
                    BinOp::Le => map2(&a, &b, n, |x, y| t(x <= y)),
                    BinOp::Gt => map2(&a, &b, n, |x, y| t(x > y)),
                    BinOp::Ge => map2(&a, &b, n, |x, y| t(x >= y)),
                    BinOp::Eq => map2(&a, &b, n, |x, y| t(x == y)),
                    BinOp::Ne => map2(&a, &b, n, |x, y| t(x != y)),
                }
            }
            Expr::Call(f, args) => {
                let vals: Vec<Val> = args.iter().map(|a| self.eval(a, env, n)).collect();
                call(*f, &vals, n)
            }
        }
    }
}

fn map1(a: &Val, n: usize, f: impl Fn(f64) -> f64) -> Val {
    match a {
        Val::Const(x) => Val::Const(f(*x)),
        Val::Trials(v) => Val::Trials(v.iter().map(|&x| f(x)).collect()),
        Val::List(_) => Val::Trials(vec![f64::NAN; n]),
    }
}

fn map2(a: &Val, b: &Val, n: usize, f: impl Fn(f64, f64) -> f64) -> Val {
    match (a, b) {
        (Val::Const(x), Val::Const(y)) => Val::Const(f(*x, *y)),
        (Val::Trials(v), Val::Const(y)) => Val::Trials(v.iter().map(|&x| f(x, *y)).collect()),
        (Val::Const(x), Val::Trials(w)) => Val::Trials(w.iter().map(|&y| f(*x, y)).collect()),
        (Val::Trials(v), Val::Trials(w)) => {
            Val::Trials(v.iter().zip(w).map(|(&x, &y)| f(x, y)).collect())
        }
        _ => Val::Trials(vec![f64::NAN; n]),
    }
}

fn call(f: Func, vals: &[Val], n: usize) -> Val {
    let varying = vals.iter().any(|v| matches!(v, Val::Trials(_)));
    let mut single = vec![0.0; vals.len()];
    let mut at = |t: usize| {
        for (k, v) in vals.iter().enumerate() {
            single[k] = v.at(t);
        }
        let slices: Vec<&[f64]> = vals
            .iter()
            .enumerate()
            .map(|(k, v)| match v {
                Val::List(l) => l.as_slice(),
                _ => std::slice::from_ref(&single[k]),
            })
            .collect();
        f.apply(&slices)
    };
    if varying {
        Val::Trials((0..n).map(&mut at).collect())
    } else {
        Val::Const(at(0))
    }
}
