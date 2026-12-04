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
    /// A constant table (rows); only valid as the table argument of VLOOKUP/HLOOKUP.
    Table(Arc<Vec<Vec<f64>>>),
    /// One row of `periods` values per trial (row-major): a per-period node after the period loop.
    Matrix { periods: usize, data: Arc<Vec<f64>> },
}

impl Val {
    #[inline]
    pub fn at(&self, t: usize) -> f64 {
        match self {
            Val::Const(c) => *c,
            Val::Trials(v) => v[t],
            Val::List(_) | Val::Table(_) | Val::Matrix { .. } => f64::NAN,
        }
    }

    /// Materialize as `n` per-trial values. For a matrix, the last period.
    pub fn to_trials(&self, n: usize) -> Vec<f64> {
        match self {
            Val::Trials(v) => v.clone(),
            Val::Matrix { periods, data } => {
                (0..n).map(|t| data[t * periods + periods - 1]).collect()
            }
            other => (0..n).map(|t| other.at(t)).collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Scalar,
    List,
    Table,
    Text,
}

/// When a node is evaluated relative to the period loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Independent of per-period values: evaluated once, before the loop.
    Pre,
    /// Evaluated once per period inside the loop.
    Periodic,
    /// Aggregates whole per-period rows (NPV, SUM, …): evaluated after the loop.
    Post,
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
    pub phase: Phase,
    pub def: Def,
}

#[derive(Debug, Clone)]
pub struct Program {
    pub nodes: Vec<Node>,
    /// Topological evaluation order (same-period dependencies first).
    pub order: Vec<usize>,
    names: HashMap<String, usize>,
    cells: HashMap<String, String>,
    /// Direct same-period dependencies of each node.
    pub deps: Vec<Vec<usize>>,
    /// Number of periods (1 without a timeline).
    pub periods: usize,
}

/// Evaluation context inside the period loop.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ctx<'a> {
    /// 0-based period being evaluated.
    pub period: usize,
    /// Node values in the previous period (for `PREV`); `None` in the first period.
    pub prev: Option<&'a [Val]>,
}

fn diag(code: &'static str, path: String, message: String) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code,
        path,
        message,
    }
}

/// How an expression uses per-period values.
#[derive(Default, Clone, Copy)]
struct Usage {
    /// Uses a per-period value element-wise (or PREV / PERIOD): the result is per-period.
    elementwise: bool,
    /// Uses a whole per-period row inside an aggregate.
    aggregated: bool,
    /// References a post-loop node.
    post: bool,
    prev_or_period: bool,
}

impl Program {
    /// Compile a model. Returns every formula/graph problem at once on failure.
    /// Assumes the model passed `eightball_model::validate` (names unique and well-formed).
    pub fn compile(model: &Model) -> Result<Program, Vec<Diagnostic>> {
        let periods = model
            .timeline
            .as_ref()
            .map_or(1, |t| t.periods.max(1) as usize);
        let mut nodes = Vec::new();
        let mut push = |name: &str, kind, shape, def| {
            nodes.push(Node {
                name: name.to_string(),
                kind,
                shape,
                phase: Phase::Pre,
                def,
            });
        };
        for (name, v) in &model.inputs {
            let (shape, val) = match v {
                InputValue::Number(x) => (Shape::Scalar, Val::Const(*x)),
                InputValue::Bool(b) => (Shape::Scalar, Val::Const(f64::from(u8::from(*b)))),
                InputValue::Vector(xs) => (Shape::List, Val::List(Arc::new(xs.clone()))),
                InputValue::Table(rows) => (Shape::Table, Val::Table(Arc::new(rows.clone()))),
                InputValue::Text(_) => (Shape::Text, Val::Const(f64::NAN)),
            };
            push(name, NodeKind::Input, shape, Def::Const(val));
        }
        for (name, a) in &model.assumptions {
            let def = if a.from_forecast.is_some() {
                Def::ForecastAssumption
            } else {
                Def::Assumption { params: vec![] }
            };
            push(name, NodeKind::Assumption, Shape::Scalar, def);
        }
        for name in model.formulas.keys() {
            push(
                name,
                NodeKind::Formula,
                Shape::Scalar,
                Def::Formula(Expr::Num(0.0)),
            );
        }
        for name in model.decisions.keys() {
            push(name, NodeKind::Decision, Shape::Scalar, Def::Decision);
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
            periods,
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
            let (section, fields) = match (&a.dist, &a.process) {
                (Some(d), _) => ("dist", d.params()),
                (None, Some(p)) => ("process", p.params()),
                _ => continue,
            };
            let i = program.names[&name.to_ascii_lowercase()];
            let mut params = Vec::new();
            for (field, p) in fields {
                match p {
                    Param::Number(_) => params.push(None),
                    Param::Expr(src) => match program.compile_expr(src) {
                        Ok(e) => params.push(Some(e)),
                        Err(e) => {
                            errors.push(diag(
                                e.code,
                                format!("assumptions.{name}.{section}.{field}"),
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
                for e in node_exprs(&n.def) {
                    e.refs(&mut r);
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
                errors.push(diag(
                    "E022",
                    format!("{}.{name}", section(program.nodes[i].kind)),
                    format!("circular reference among: {}", stuck.join(", ")),
                ));
            }
            return Err(errors);
        }

        program.assign_phases(model, &mut errors);
        if errors.is_empty() {
            Ok(program)
        } else {
            Err(errors)
        }
    }

    /// Classify each node as before / inside / after the period loop.
    fn assign_phases(&mut self, model: &Model, errors: &mut Vec<Diagnostic>) {
        let timeline = model.timeline.is_some();
        for k in 0..self.order.len() {
            let i = self.order[k];
            let node = &self.nodes[i];
            let path = format!("{}.{}", section(node.kind), node.name);
            let mut u = Usage::default();
            for e in node_exprs(&node.def) {
                self.usage(e, false, &mut u);
            }
            if !timeline && u.prev_or_period {
                errors.push(diag("E025", path, "PREV and PERIOD need a timeline".into()));
                continue;
            }
            let per_period_assumption = node.kind == NodeKind::Assumption
                && model
                    .assumptions
                    .get(&node.name)
                    .is_some_and(|a| a.is_per_period())
                && timeline;
            let phase = if per_period_assumption || u.elementwise {
                if u.aggregated || u.post {
                    errors.push(diag(
                        "E025",
                        path,
                        "a per-period formula cannot aggregate whole per-period rows (e.g. SUM or NPV of a per-period value); move the aggregate into its own formula".into(),
                    ));
                    continue;
                }
                Phase::Periodic
            } else if u.aggregated || u.post {
                if node.kind == NodeKind::Assumption {
                    errors.push(diag(
                        "E025",
                        path,
                        "distribution parameters cannot aggregate per-period rows".into(),
                    ));
                    continue;
                }
                Phase::Post
            } else {
                Phase::Pre
            };
            self.nodes[i].phase = phase;
        }
    }

    fn usage(&self, e: &Expr, in_agg: bool, u: &mut Usage) {
        match e {
            Expr::Num(_) => {}
            Expr::Period => {
                u.elementwise = true;
                u.prev_or_period = true;
            }
            Expr::Prev(_, init) => {
                u.elementwise = true;
                u.prev_or_period = true;
                self.usage(init, in_agg, u);
            }
            Expr::Node(i) => match self.nodes[*i].phase {
                Phase::Periodic if in_agg => u.aggregated = true,
                Phase::Periodic => u.elementwise = true,
                Phase::Post => u.post = true,
                Phase::Pre => {}
            },
            Expr::Unary(_, a) => self.usage(a, in_agg, u),
            Expr::Bin(_, a, b) => {
                self.usage(a, in_agg, u);
                self.usage(b, in_agg, u);
            }
            Expr::Call(f, args) => {
                for (j, a) in args.iter().enumerate() {
                    self.usage(a, in_agg || f.accepts_list(j), u);
                }
            }
        }
    }

    /// Whether any node is evaluated per period.
    pub fn has_periodic(&self) -> bool {
        self.nodes.iter().any(|n| n.phase == Phase::Periodic)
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
            Expr::Num(_) | Expr::Period => Ok(()),
            Expr::Prev(_, init) => self.check_shapes(init, false),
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
                    Shape::Table => Err(LowerError {
                        code: "E024",
                        message: format!(
                            "'{}' is a table; use it as the table of VLOOKUP or HLOOKUP",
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
            Expr::Call(f @ (Func::Vlookup | Func::Hlookup), args) => {
                self.check_lookup(*f, args)?;
                for (i, a) in args.iter().enumerate() {
                    if i != 1 {
                        self.check_shapes(a, false)?;
                    }
                }
                Ok(())
            }
            Expr::Call(f, args) => {
                for (i, a) in args.iter().enumerate() {
                    self.check_shapes(a, f.accepts_list(i) && matches!(a, Expr::Node(_)))?;
                }
                Ok(())
            }
        }
    }

    /// The table argument names a table input; a constant column/row index is in range; the
    /// key column/row is sorted ascending unless the match is a literal exact match.
    fn check_lookup(&self, f: Func, args: &[Expr]) -> Result<(), LowerError> {
        let e = |message: String| LowerError {
            code: "E024",
            message,
        };
        let name = f.name();
        let table = match &args[1] {
            Expr::Node(i) => match &self.nodes[*i].def {
                Def::Const(Val::Table(t)) => Some((self.nodes[*i].name.as_str(), t)),
                _ => None,
            },
            _ => None,
        };
        let Some((table_name, rows)) = table else {
            return Err(e(format!(
                "the 2nd argument of {name} must name a table input"
            )));
        };
        let horizontal = f == Func::Hlookup;
        let (keys, across): (Vec<f64>, usize) = if horizontal {
            (rows.first().cloned().unwrap_or_default(), rows.len())
        } else {
            (
                rows.iter().filter_map(|r| r.first().copied()).collect(),
                rows.first().map_or(0, Vec::len),
            )
        };
        if let Expr::Num(k) = args[2]
            && !(k.trunc() >= 1.0 && k.trunc() <= across as f64)
        {
            let what = if horizontal { "row" } else { "column" };
            return Err(e(format!(
                "{name}: {what} {k} is outside table '{table_name}' (1 to {across})"
            )));
        }
        let exact = matches!(args.get(3), Some(Expr::Num(v)) if *v == 0.0);
        if !exact && let Some(w) = keys.windows(2).position(|w| w[1] < w[0]) {
            let what = if horizontal {
                "first row"
            } else {
                "first column"
            };
            return Err(e(format!(
                "{name} with approximate match needs the {what} of table '{table_name}' sorted ascending ({} comes after {}); sort it or use exact match (FALSE)",
                keys[w + 1],
                keys[w]
            )));
        }
        Ok(())
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.names.get(&name.to_ascii_lowercase()).copied()
    }

    /// Evaluate `e` over a block of `n` trials (outside the period loop).
    pub fn eval(&self, e: &Expr, env: &[Val], n: usize) -> Val {
        self.eval_at(e, env, n, Ctx::default())
    }

    /// Evaluate `e` over a block of `n` trials in a given period context.
    pub fn eval_at(&self, e: &Expr, env: &[Val], n: usize, ctx: Ctx) -> Val {
        match e {
            Expr::Num(v) => Val::Const(*v),
            Expr::Period => Val::Const((ctx.period + 1) as f64),
            Expr::Prev(i, init) => match ctx.prev {
                Some(prev) if ctx.period > 0 => prev[*i].clone(),
                _ => self.eval_at(init, env, n, ctx),
            },
            Expr::Node(i) => env[*i].clone(),
            Expr::Unary(op, a) => {
                let a = self.eval_at(a, env, n, ctx);
                match op {
                    UnOp::Neg => map1(&a, n, |x| -x),
                    UnOp::Pct => map1(&a, n, |x| x / 100.0),
                }
            }
            Expr::Bin(op, a, b) => {
                let (a, b) = (self.eval_at(a, env, n, ctx), self.eval_at(b, env, n, ctx));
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
                let vals: Vec<Val> = args.iter().map(|a| self.eval_at(a, env, n, ctx)).collect();
                call(*f, &vals, n)
            }
        }
    }
}

fn section(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Input => "inputs",
        NodeKind::Assumption => "assumptions",
        NodeKind::Formula => "formulas",
        NodeKind::Decision => "decisions",
    }
}

fn node_exprs(def: &Def) -> Vec<&Expr> {
    match def {
        Def::Formula(e) => vec![e],
        Def::Assumption { params } => params.iter().flatten().collect(),
        _ => vec![],
    }
}

/// Value at (trial, period) for broadcasting a scalar-or-matrix operand over periods.
#[inline]
fn at2(v: &Val, t: usize, p: usize) -> f64 {
    match v {
        Val::Matrix { periods, data } => data[t * periods + p],
        other => other.at(t),
    }
}

fn map1(a: &Val, n: usize, f: impl Fn(f64) -> f64) -> Val {
    match a {
        Val::Const(x) => Val::Const(f(*x)),
        Val::Trials(v) => Val::Trials(v.iter().map(|&x| f(x)).collect()),
        Val::Matrix { periods, data } => Val::Matrix {
            periods: *periods,
            data: Arc::new(data.iter().map(|&x| f(x)).collect()),
        },
        Val::List(_) | Val::Table(_) => Val::Trials(vec![f64::NAN; n]),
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
        (Val::Matrix { periods, .. }, Val::Const(_) | Val::Trials(_) | Val::Matrix { .. })
        | (Val::Const(_) | Val::Trials(_), Val::Matrix { periods, .. }) => {
            let p = *periods;
            let data = (0..n * p)
                .map(|k| f(at2(a, k / p, k % p), at2(b, k / p, k % p)))
                .collect();
            Val::Matrix {
                periods: p,
                data: Arc::new(data),
            }
        }
        _ => Val::Trials(vec![f64::NAN; n]),
    }
}

fn call(f: Func, vals: &[Val], n: usize) -> Val {
    let varying = vals
        .iter()
        .any(|v| matches!(v, Val::Trials(_) | Val::Matrix { .. }));
    if let (Func::Vlookup | Func::Hlookup, Some(Val::Table(table))) = (f, vals.get(1)) {
        let at = |t: usize| {
            let approximate = vals.get(3).map_or(1.0, |v| v.at(t));
            crate::func::lookup(
                table,
                f == Func::Hlookup,
                vals[0].at(t),
                vals[2].at(t),
                approximate,
            )
        };
        return if varying {
            Val::Trials((0..n).map(at).collect())
        } else {
            Val::Const(at(0))
        };
    }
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
                Val::Matrix { periods, data } => &data[t * periods..(t + 1) * periods],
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
