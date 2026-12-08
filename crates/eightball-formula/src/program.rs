//! Model → dependency-ordered program of nodes, and vectorized evaluation.

use std::collections::HashMap;
use std::sync::Arc;

use eightball_model::{
    Diagnostic, InputValue, Iteration, Model, NodeKind, Param, Severity, TableCell,
};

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
    /// A table with node references (`InputValue::RefTable`): `cols` columns, cells row-major,
    /// each `Const` or `Trials`; only valid as the table argument of VLOOKUP/HLOOKUP.
    RefTable { cols: usize, cells: Arc<Vec<Val>> },
    /// One row of `periods` values per trial (row-major): a per-period node after the period loop.
    Matrix { periods: usize, data: Arc<Vec<f64>> },
    /// Text: per trial an index into `cats` (one id: the same in every trial), or
    /// [`crate::text::TEXT_ERROR`]. Never read as a number ([`Val::at`] is NaN).
    Text {
        cats: Arc<Vec<String>>,
        ids: Vec<u32>,
    },
}

impl Val {
    #[inline]
    pub fn at(&self, t: usize) -> f64 {
        match self {
            Val::Const(c) => *c,
            Val::Trials(v) => v[t],
            Val::List(_)
            | Val::Table(_)
            | Val::RefTable { .. }
            | Val::Matrix { .. }
            | Val::Text { .. } => f64::NAN,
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
    /// Circular references solved by iteration (`settings.iteration`): each cycle's members,
    /// sorted by name, which is also their (contiguous) place in `order`. Evaluate a cycle with
    /// [`Program::iterate_cycle`] at its first member and skip the others.
    pub cycles: Vec<Vec<usize>>,
    /// The cycle each node is on, if any.
    pub cycle_of: Vec<Option<usize>>,
    /// Iteration settings (Excel's defaults when the model has none).
    pub iteration: Iteration,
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
                // Compiled below, once every node has an index.
                InputValue::RefTable(_) => (Shape::Table, Val::Const(f64::NAN)),
                InputValue::Text(t) => (
                    Shape::Text,
                    Val::Text {
                        cats: Arc::new(vec![t.clone()]),
                        ids: vec![0],
                    },
                ),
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
            cycles: vec![],
            cycle_of: vec![],
            iteration: model.settings.iteration.clone().unwrap_or_default(),
        };
        let mut errors = Vec::new();

        // Tables with node references: TABLE(columns, cells…) over the named nodes.
        for (name, v) in &model.inputs {
            let InputValue::RefTable(rows) = v else {
                continue;
            };
            let cols = rows.first().map_or(0, Vec::len);
            let mut args = vec![Expr::Num(cols as f64)];
            for (r, row) in rows.iter().enumerate() {
                for (c, cell) in row.iter().enumerate() {
                    let path = format!("inputs.{name}.{r}.{c}");
                    args.push(match cell {
                        TableCell::Number(x) => Expr::Num(*x),
                        TableCell::Text { text } => Expr::Text(text.clone()),
                        TableCell::Node(n) => match program.index_of(n) {
                            Some(i) if program.nodes[i].shape == Shape::Scalar => Expr::Node(i),
                            Some(_) => {
                                errors.push(diag(
                                    "E024",
                                    path,
                                    format!("'{n}' is not a number; a table cell can name a formula, input, assumption or decision"),
                                ));
                                continue;
                            }
                            None => {
                                errors.push(diag("E021", path, format!("unknown name '{n}'")));
                                continue;
                            }
                        },
                    });
                }
            }
            let i = program.names[&name.to_ascii_lowercase()];
            program.nodes[i].def = Def::Formula(Expr::Call(Func::Table, args));
        }

        // Compile formulas: parse all, infer which are text, then check each.
        let mut formula_errors: Vec<Option<LowerError>> = Vec::new();
        for (name, src) in &model.formulas {
            let i = program.names[&name.to_ascii_lowercase()];
            formula_errors.push(match program.parse_expr(src) {
                Ok(e) => {
                    program.nodes[i].def = Def::Formula(e);
                    None
                }
                Err(e) => Some(e),
            });
        }
        program.infer_text();
        for (name, slot) in model.formulas.keys().zip(&mut formula_errors) {
            let i = program.names[&name.to_ascii_lowercase()];
            if slot.is_none()
                && let Def::Formula(e) = &program.nodes[i].def
            {
                *slot = program
                    .check_shapes(e, false)
                    .and_then(|()| program.ty(e).map(drop))
                    .err();
            }
            if let Some(e) = slot.take() {
                errors.push(diag(e.code, format!("formulas.{name}"), e.message));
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
        for (path, src) in model
            .decision_tree
            .iter()
            .flat_map(eightball_model::DecisionTree::expressions)
        {
            if let Err(e) = program.compile_expr(src) {
                errors.push(diag(e.code, path, e.message));
            }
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
        program.cycle_of = vec![None; n];
        if program.order.len() < n && model.settings.iteration.is_some() {
            program.order_with_cycles(&mut errors);
            if !errors.is_empty() {
                return Err(errors);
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
        for node in &program.nodes {
            if node.shape == Shape::Text && node.phase != Phase::Pre {
                errors.push(diag(
                    "E028",
                    format!("{}.{}", section(node.kind), node.name),
                    "text cannot be per period: a text value is computed once per trial, outside the period loop".into(),
                ));
            }
            if node.shape == Shape::Table && node.phase != Phase::Pre {
                errors.push(diag(
                    "E025",
                    format!("inputs.{}", node.name),
                    "a table cell cannot name a per-period value".into(),
                ));
            }
        }
        for members in &program.cycles {
            if let Some(&i) = members
                .iter()
                .find(|&&i| program.nodes[i].phase != Phase::Pre)
            {
                errors.push(diag(
                    "E022",
                    format!("formulas.{}", program.nodes[i].name),
                    format!(
                        "circular reference among: {} is evaluated per period; iteration solves circular references only outside the period loop",
                        program.cycle_names(members)
                    ),
                ));
            }
        }
        if errors.is_empty() {
            Ok(program)
        } else {
            Err(errors)
        }
    }

    /// Topological order of the strongly connected components (iteration on): a cycle's
    /// members go together, sorted by name; components are taken in declaration order of their
    /// first node when several are ready, as in the plain order.
    fn order_with_cycles(&mut self, errors: &mut Vec<Diagnostic>) {
        let n = self.nodes.len();
        let comps = sccs(&self.deps);
        let mut comp_of = vec![0; n];
        for (c, members) in comps.iter().enumerate() {
            for &i in members {
                comp_of[i] = c;
            }
        }
        let mut indegree = vec![0usize; comps.len()];
        let mut dependents = vec![Vec::new(); comps.len()];
        for (i, ds) in self.deps.iter().enumerate() {
            for &d in ds {
                if comp_of[d] != comp_of[i] {
                    indegree[comp_of[i]] += 1;
                    dependents[comp_of[d]].push(comp_of[i]);
                }
            }
        }
        let first = |c: usize| comps[c].iter().copied().min().expect("non-empty component");
        let mut ready: std::collections::BTreeMap<usize, usize> = (0..comps.len())
            .filter(|&c| indegree[c] == 0)
            .map(|c| (first(c), c))
            .collect();
        self.order.clear();
        while let Some((_, c)) = ready.pop_first() {
            let mut members = comps[c].clone();
            if members.len() > 1 || self.deps[members[0]].contains(&members[0]) {
                members.sort_by(|&a, &b| self.nodes[a].name.cmp(&self.nodes[b].name));
                for &i in &members {
                    // Formulas, and tables with node references (compiled to a formula).
                    if !matches!(self.nodes[i].def, Def::Formula(_)) {
                        errors.push(diag(
                            "E022",
                            format!("{}.{}", section(self.nodes[i].kind), self.nodes[i].name),
                            format!(
                                "circular reference among: {} goes through {}; only formulas can be iterated",
                                self.cycle_names(&members),
                                self.nodes[i].name
                            ),
                        ));
                    }
                    self.cycle_of[i] = Some(self.cycles.len());
                }
                self.cycles.push(members.clone());
            }
            self.order.extend(&members);
            for &d in &dependents[c] {
                indegree[d] -= 1;
                if indegree[d] == 0 {
                    ready.insert(first(d), d);
                }
            }
        }
    }

    /// Member names of a cycle, comma-separated.
    pub fn cycle_names(&self, members: &[usize]) -> String {
        members
            .iter()
            .map(|&i| self.nodes[i].name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Solve cycle `c` over a block of `n` trials by Gauss–Seidel iteration, writing its members'
    /// values into `env` (their precedents must already be there). Like Excel: members start at
    /// their `initial` value (else 0); each sweep evaluates them in order, each reading the newest values; a trial has
    /// converged when no member changed by more than `max_change` in a sweep, and keeps those
    /// values while other trials go on; at most `max_iterations` sweeps. Each trial's result
    /// depends only on that trial. Returns the number of trials that did not converge.
    pub fn iterate_cycle(&self, c: usize, env: &mut [Val], n: usize) -> usize {
        let members = &self.cycles[c];
        for &i in members {
            let start = self.iteration.initial.get(&self.nodes[i].name);
            env[i] = Val::Const(start.copied().unwrap_or(0.0));
        }
        // A table starts as a table of its cells' start values.
        for &i in members {
            if let Def::Formula(e @ Expr::Call(Func::Table, _)) = &self.nodes[i].def {
                env[i] = self.eval(e, env, n);
            }
        }
        let mut done = vec![false; n];
        let mut open = n;
        for _ in 0..self.iteration.max_iterations {
            let mut change = vec![0.0f64; n];
            for &i in members {
                let Def::Formula(e) = &self.nodes[i].def else {
                    unreachable!("compile: cycles hold formulas only")
                };
                let new = self.eval(e, env, n);
                let old = std::mem::replace(&mut env[i], Val::Const(0.0));
                for (t, ch) in change.iter_mut().enumerate() {
                    if !done[t] {
                        let (a, b) = (old.at(t), new.at(t));
                        // Equal (incl. the same infinity) or both NaN is no change.
                        let d = if a == b || (a.is_nan() && b.is_nan()) {
                            0.0
                        } else {
                            (a - b).abs()
                        };
                        *ch = if d.is_nan() { f64::INFINITY } else { ch.max(d) };
                    }
                }
                // A table's cells are its members' values, already held where trials converged.
                env[i] = if open == n || matches!(new, Val::RefTable { .. }) {
                    new
                } else {
                    Val::Trials(
                        (0..n)
                            .map(|t| if done[t] { old.at(t) } else { new.at(t) })
                            .collect(),
                    )
                };
            }
            for t in 0..n {
                if !done[t] && change[t] <= self.iteration.max_change {
                    done[t] = true;
                    open -= 1;
                }
            }
            if open == 0 {
                break;
            }
        }
        open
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
            Expr::Num(_) | Expr::Text(_) => {}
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

    /// Compile a numeric expression against this program's names (constraints, parameters).
    pub fn compile_expr(&self, src: &str) -> Result<Expr, LowerError> {
        let e = self.parse_expr(src)?;
        self.check_shapes(&e, false)?;
        self.number(&e)?;
        Ok(e)
    }

    fn parse_expr(&self, src: &str) -> Result<Expr, LowerError> {
        ast::parse(
            src,
            &Resolver {
                names: &self.names,
                cells: &self.cells,
            },
        )
    }

    /// Mark the formulas whose value is text ([`Shape::Text`]), each after the formulas it reads
    /// (iterative depth-first; a formula read while its own type is being inferred, on a cycle,
    /// counts as a number). Mixed types are reported later by [`Program::ty`].
    fn infer_text(&mut self) {
        let n = self.nodes.len();
        let typed = |p: &Program, i: usize| {
            p.nodes[i].kind == NodeKind::Formula && p.nodes[i].shape == Shape::Scalar
        };
        let mut state = vec![0u8; n];
        for root in 0..n {
            if state[root] != 0 || !typed(self, root) {
                continue;
            }
            let mut stack: Vec<(usize, Vec<usize>)> = Vec::new();
            state[root] = 1;
            stack.push((root, self.formula_refs(root)));
            while let Some((i, refs)) = stack.last_mut() {
                if let Some(j) = refs.pop() {
                    if state[j] == 0 && typed(self, j) {
                        state[j] = 1;
                        let r = self.formula_refs(j);
                        stack.push((j, r));
                    }
                    continue;
                }
                let i = *i;
                stack.pop();
                state[i] = 2;
                if let Def::Formula(e) = &self.nodes[i].def
                    && self.yields_text(e)
                {
                    self.nodes[i].shape = Shape::Text;
                }
            }
        }
    }

    fn formula_refs(&self, i: usize) -> Vec<usize> {
        let mut r = Vec::new();
        if let Def::Formula(e) = &self.nodes[i].def {
            e.refs(&mut r);
        }
        r
    }

    /// Whether `e`'s value is text, given the nodes' shapes (lenient: no type errors).
    fn yields_text(&self, e: &Expr) -> bool {
        match e {
            Expr::Text(_) | Expr::Bin(BinOp::Concat, ..) => true,
            Expr::Node(i) => self.nodes[*i].shape == Shape::Text,
            Expr::Call(f, _) if crate::text::is_text_func(*f) => crate::text::returns_text(*f),
            Expr::Call(f @ (Func::Index | Func::Vlookup | Func::Hlookup), args) => self
                .returned_cells(*f, args)
                .is_some_and(|cells| cells.iter().any(|c| self.yields_text(c))),
            Expr::Call(f, args) => branches(*f, args).any(|a| self.yields_text(a)),
            _ => false,
        }
    }

    /// `e`'s type: text (`true`) or number; E028 where text and numbers mix.
    fn ty(&self, e: &Expr) -> Result<bool, LowerError> {
        let mixed = |message: String| LowerError {
            code: "E028",
            message,
        };
        Ok(match e {
            Expr::Num(_) | Expr::Period => false,
            Expr::Text(_) => true,
            Expr::Node(i) => self.nodes[*i].shape == Shape::Text,
            Expr::Prev(i, init) => {
                if self.nodes[*i].shape == Shape::Text {
                    return Err(mixed(format!(
                        "mixed types: PREV of text '{}'; text cannot be per period",
                        self.nodes[*i].name
                    )));
                }
                self.number(init)?;
                false
            }
            Expr::Unary(_, a) => {
                self.number(a)?;
                false
            }
            Expr::Bin(BinOp::Concat, a, b) => {
                self.ty(a)?;
                self.ty(b)?;
                true
            }
            Expr::Bin(op @ (BinOp::Eq | BinOp::Ne), a, b) => {
                let (ta, tb) = (self.ty(a)?, self.ty(b)?);
                if ta != tb {
                    let sym = if *op == BinOp::Eq { "=" } else { "<>" };
                    return Err(mixed(format!(
                        "mixed types: {sym} compares text with a number (always unequal in Excel); convert one side with VALUE or TEXT"
                    )));
                }
                false
            }
            Expr::Bin(_, a, b) => {
                self.number(a)?;
                self.number(b)?;
                false
            }
            Expr::Call(Func::Text, args) => {
                self.number(&args[0])?;
                match &args[1] {
                    Expr::Text(f) if crate::text::TextFormat::parse(f).is_some() => {}
                    Expr::Text(f) => {
                        return Err(LowerError {
                            code: "E023",
                            message: format!(
                                "TEXT format \"{f}\" is not supported; supported: 0, 0.00, #,##0, #,##0.00, 0%, 0.0%, General, @"
                            ),
                        });
                    }
                    _ => {
                        return Err(LowerError {
                            code: "E023",
                            message: "TEXT's format must be a text literal such as \"0.00\"".into(),
                        });
                    }
                }
                true
            }
            Expr::Call(f @ (Func::Index | Func::Match | Func::Vlookup | Func::Hlookup), args) => {
                self.lookup_ty(*f, args)?
            }
            Expr::Call(f, args) if crate::text::is_text_func(*f) => {
                for (k, a) in args.iter().enumerate() {
                    if k == 0 || *f == Func::Concatenate {
                        self.ty(a)?;
                    } else {
                        self.number(a)?;
                    }
                }
                crate::text::returns_text(*f)
            }
            Expr::Call(f, args) => {
                let mut kinds = Vec::new();
                for (k, a) in args.iter().enumerate() {
                    if is_branch(*f, k) {
                        kinds.push(self.ty(a)?);
                    } else {
                        self.number(a)?;
                    }
                }
                // IF without a value if false gives FALSE, a number.
                if *f == Func::If && args.len() == 2 {
                    kinds.push(false);
                }
                let text = kinds.first().copied().unwrap_or(false);
                if kinds.iter().any(|&k| k != text) {
                    return Err(mixed(format!(
                        "mixed types: {} returns text in one branch and a number in another; a value is text or a number in every trial",
                        f.name()
                    )));
                }
                text
            }
        })
    }

    /// The cells INDEX, VLOOKUP or HLOOKUP can return from a table with node references or text
    /// cells (`TABLE(columns, cells…)`): the column (VLOOKUP, INDEX) or row (HLOOKUP) a literal
    /// index picks, else every cell. `None` for other tables.
    fn returned_cells<'e>(&'e self, f: Func, args: &'e [Expr]) -> Option<Vec<&'e Expr>> {
        let table = if f == Func::Index { 0 } else { 1 };
        let Some(Expr::Node(k)) = args.get(table) else {
            return None;
        };
        let Def::Formula(Expr::Call(Func::Table, cells)) = &self.nodes[*k].def else {
            return None;
        };
        let cols = (cells[0].num().unwrap_or(1.0) as usize).max(1);
        let body = &cells[1..];
        let index = args.get(2).and_then(Expr::num);
        let returned = crate::text::returned(f, args.len(), body.len() / cols, cols, index);
        Some(
            body.iter()
                .enumerate()
                .filter(|(i, _)| returned(*i))
                .map(|(_, c)| c)
                .collect(),
        )
    }

    /// INDEX, MATCH, VLOOKUP and HLOOKUP: the key of MATCH/VLOOKUP/HLOOKUP may be text (exact
    /// match only), the other arguments are numbers; the result is text when every cell the
    /// lookup can return is text, a number when none is (else E028).
    fn lookup_ty(&self, f: Func, args: &[Expr]) -> Result<bool, LowerError> {
        let mixed = |message: String| LowerError {
            code: "E028",
            message,
        };
        let table = if f == Func::Index { 0 } else { 1 };
        for (k, a) in args.iter().enumerate() {
            if k == table {
                continue;
            }
            if k == 0 && f != Func::Index {
                let exact = if f == Func::Match { 2 } else { 3 };
                if self.ty(a)? && args.get(exact).and_then(Expr::num) != Some(0.0) {
                    return Err(mixed(format!(
                        "mixed types: {} with a text key needs exact match (0 or FALSE)",
                        f.name()
                    )));
                }
            } else {
                self.number(a)?;
            }
        }
        if f == Func::Match {
            return Ok(false);
        }
        let Some(cells) = self.returned_cells(f, args) else {
            return Ok(false);
        };
        let text = cells.iter().filter(|c| self.yields_text(c)).count();
        if text > 0 && text < cells.len() {
            return Err(mixed(format!(
                "mixed types: {} can return a text cell or a number from its table; a value is text or a number in every trial",
                f.name()
            )));
        }
        Ok(text > 0)
    }

    /// E028 unless `e` is a number.
    fn number(&self, e: &Expr) -> Result<(), LowerError> {
        if self.ty(e)? {
            let what = match e {
                Expr::Node(i) => format!("'{}' is text", self.nodes[*i].name),
                _ => "text".into(),
            };
            return Err(LowerError {
                code: "E028",
                message: format!(
                    "mixed types: {what} where a number is needed (arithmetic, ordered comparison or a numeric function); convert it with VALUE"
                ),
            });
        }
        Ok(())
    }

    fn check_shapes(&self, e: &Expr, list_ok: bool) -> Result<(), LowerError> {
        match e {
            Expr::Num(_) | Expr::Text(_) | Expr::Period => Ok(()),
            Expr::Prev(_, init) => self.check_shapes(init, false),
            Expr::Node(i) => {
                let n = &self.nodes[*i];
                match n.shape {
                    // Text: where text may stand is checked by `ty`.
                    Shape::Scalar => Ok(()),
                    Shape::Text if !list_ok => Ok(()),
                    // A table is a range: its cells row-major, wherever a list is accepted.
                    Shape::List | Shape::Table if list_ok => Ok(()),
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
                            "'{}' is a table; use it inside SUM, AVERAGE, NPV, …, as the table of VLOOKUP, HLOOKUP, INDEX or MATCH or as a range of SUMIFS, COUNTIFS, …",
                            n.name
                        ),
                    }),
                    Shape::Text => Err(LowerError {
                        code: "E028",
                        message: format!(
                            "mixed types: '{}' is text where numbers are needed; convert it with VALUE",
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
            Expr::Call(f, args) if f.is_range(0) => self.check_ranges(*f, args),
            Expr::Call(f @ (Func::Index | Func::Match), args) => self.check_index(*f, args),
            Expr::Call(f, args) => {
                for (i, a) in args.iter().enumerate() {
                    self.check_shapes(a, f.accepts_list(i) && matches!(a, Expr::Node(_)))?;
                }
                Ok(())
            }
        }
    }

    /// INDEX and MATCH: the range names a list or table (MATCH: one row or column; INDEX with one
    /// index on a table: one row or column); a constant range searched by approximate MATCH is
    /// sorted (ascending for type 1, descending for -1).
    fn check_index(&self, f: Func, args: &[Expr]) -> Result<(), LowerError> {
        let e = |message: String| LowerError {
            code: "E024",
            message,
        };
        let r = if f == Func::Index { 0 } else { 1 };
        for (i, a) in args.iter().enumerate() {
            if i != r {
                self.check_shapes(a, false)?;
            }
        }
        let Expr::Node(k) = &args[r] else {
            return self.check_shapes(&args[r], false);
        };
        let node = &self.nodes[*k];
        let (rows, cols, values): (usize, usize, Option<Vec<f64>>) = match (&node.shape, &node.def)
        {
            (Shape::Table, Def::Const(Val::Table(t))) => (
                t.len(),
                t.first().map_or(0, Vec::len),
                Some(t.iter().flatten().copied().collect()),
            ),
            (Shape::Table, Def::Formula(Expr::Call(Func::Table, cells))) => {
                let cols = cells[0].num().unwrap_or(1.0) as usize;
                ((cells.len() - 1) / cols.max(1), cols, None)
            }
            (Shape::List, Def::Const(Val::List(l))) => (l.len(), 1, Some(l.to_vec())),
            _ => return self.check_shapes(&args[r], f == Func::Index),
        };
        let name = &node.name;
        let one_line = rows == 1 || cols == 1;
        if f == Func::Match && !one_line {
            return Err(e(format!(
                "MATCH searches one row or column; '{name}' is {rows} × {cols}"
            )));
        }
        if f == Func::Index && args.len() == 2 && !one_line {
            return Err(e(format!(
                "INDEX on table '{name}' ({rows} × {cols}) needs a row and a column"
            )));
        }
        let kind = match args.get(2) {
            None => Some(1.0),
            Some(Expr::Num(t)) => Some(t.trunc()),
            Some(Expr::Unary(UnOp::Neg, a)) => a.num().map(|t| -t.trunc()),
            Some(_) => None,
        };
        if let (Func::Match, Some(kind), Some(v)) = (f, kind, values)
            && kind != 0.0
            && let Some(w) = v
                .windows(2)
                .position(|w| if kind > 0.0 { w[1] < w[0] } else { w[1] > w[0] })
        {
            let order = if kind > 0.0 {
                "ascending"
            } else {
                "descending"
            };
            return Err(e(format!(
                "MATCH type {kind} needs '{name}' sorted {order} ({} comes after {}); sort it or use type 0",
                v[w + 1],
                v[w]
            )));
        }
        Ok(())
    }

    /// A conditional aggregate's ranges name a list, table or scalar (a per-period value is one
    /// row per trial), and lists and tables in one call have the same number of cells.
    fn check_ranges(&self, f: Func, args: &[Expr]) -> Result<(), LowerError> {
        let e = |message: String| LowerError {
            code: "E024",
            message,
        };
        let mut size: Option<(usize, &str)> = None;
        for (i, a) in args.iter().enumerate() {
            if !f.is_range(i) {
                self.check_shapes(a, false)?;
                continue;
            }
            let Expr::Node(k) = a else {
                return Err(e(format!(
                    "the ranges of {} must name a list, a table or a value",
                    f.name()
                )));
            };
            let node = &self.nodes[*k];
            let cells = match (&node.shape, &node.def) {
                (Shape::List, Def::Const(Val::List(l))) => Some(l.len()),
                (Shape::Table, Def::Const(Val::Table(rows))) => {
                    Some(rows.len() * rows.first().map_or(0, Vec::len))
                }
                (Shape::Table, Def::Formula(Expr::Call(Func::Table, cells))) => {
                    Some(cells.len() - 1)
                }
                (Shape::Text, _) => {
                    return Err(LowerError {
                        code: "E028",
                        message: format!(
                            "mixed types: '{}' is text where numbers are needed; convert it with VALUE",
                            node.name
                        ),
                    });
                }
                _ => None,
            };
            if let (Some(n), Some((m, other))) = (cells, size)
                && n != m
            {
                return Err(e(format!(
                    "{}: '{}' has {n} cells and '{other}' {m}; the ranges must have the same size",
                    f.name(),
                    node.name
                )));
            }
            if let Some(n) = cells {
                size = Some((n, node.name.as_str()));
            }
        }
        Ok(())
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
                Def::Const(Val::Table(t)) => Some((self.nodes[*i].name.as_str(), Ok(t))),
                Def::Formula(Expr::Call(Func::Table, cells)) => {
                    Some((self.nodes[*i].name.as_str(), Err(cells)))
                }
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
        let rows = match rows {
            Ok(rows) => rows,
            // Node references: the index must fit; keys are only known per trial.
            Err(cells) => {
                let Expr::Num(cols) = cells[0] else {
                    unreachable!("TABLE starts with its column count")
                };
                let cols = cols as usize;
                let across = if horizontal {
                    (cells.len() - 1) / cols.max(1)
                } else {
                    cols
                };
                if let Expr::Num(k) = args[2]
                    && !(k.trunc() >= 1.0 && k.trunc() <= across as f64)
                {
                    let what = if horizontal { "row" } else { "column" };
                    return Err(e(format!(
                        "{name}: {what} {k} is outside table '{table_name}' (1 to {across})"
                    )));
                }
                return Ok(());
            }
        };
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
            Expr::Text(s) => Val::Text {
                cats: Arc::new(vec![s.clone()]),
                ids: vec![0],
            },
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
                if *op == BinOp::Concat {
                    return crate::text::concat(&a, &b, n);
                }
                if let Val::Text { .. } = a {
                    return crate::text::compare(&a, &b, *op == BinOp::Eq, n);
                }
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
                    BinOp::Concat => unreachable!("handled above"),
                }
            }
            Expr::Call(f, args) => {
                let vals: Vec<Val> = args.iter().map(|a| self.eval_at(a, env, n, ctx)).collect();
                if crate::text::is_text_func(*f) {
                    return crate::text::call(*f, &vals, n);
                }
                if matches!(f, Func::Index | Func::Match | Func::Vlookup | Func::Hlookup)
                    && vals.iter().any(has_text)
                {
                    return crate::text::lookup(*f, &vals, n);
                }
                if *f != Func::Table && vals.iter().any(|v| matches!(v, Val::Text { .. })) {
                    return crate::text::select(*f, &vals, n);
                }
                call(*f, &vals, n)
            }
        }
    }
}

/// Tarjan's strongly connected components of the graph `i → deps[i]`, iterative.
fn sccs(deps: &[Vec<usize>]) -> Vec<Vec<usize>> {
    const UNSEEN: usize = usize::MAX;
    let n = deps.len();
    let (mut index, mut low) = (vec![UNSEEN; n], vec![0; n]);
    let mut on_stack = vec![false; n];
    let (mut stack, mut out, mut next) = (Vec::new(), Vec::new(), 0);
    for root in 0..n {
        if index[root] != UNSEEN {
            continue;
        }
        let mut calls = vec![(root, 0)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on_stack[root] = true;
        while let Some(&(v, k)) = calls.last() {
            if let Some(&w) = deps[v].get(k) {
                calls.last_mut().expect("non-empty").1 += 1;
                if index[w] == UNSEEN {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on_stack[w] = true;
                    calls.push((w, 0));
                } else if on_stack[w] {
                    low[v] = low[v].min(index[w]);
                }
                continue;
            }
            calls.pop();
            if let Some(&(u, _)) = calls.last() {
                low[u] = low[u].min(low[v]);
            }
            if low[v] == index[v] {
                let mut comp = Vec::new();
                loop {
                    let w = stack.pop().expect("v is on the stack");
                    on_stack[w] = false;
                    comp.push(w);
                    if w == v {
                        break;
                    }
                }
                out.push(comp);
            }
        }
    }
    out
}

fn section(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Input => "inputs",
        NodeKind::Assumption => "assumptions",
        NodeKind::Formula => "formulas",
        NodeKind::Decision => "decisions",
    }
}

/// Whether argument `k` of `f` is a value it may return (IF, IFS, CHOOSE, IFERROR, IFNA).
fn is_branch(f: Func, k: usize) -> bool {
    match f {
        Func::If | Func::Choose => k >= 1,
        Func::Ifs => k % 2 == 1,
        Func::Iferror | Func::Ifna => true,
        _ => false,
    }
}

fn branches(f: Func, args: &[Expr]) -> impl Iterator<Item = &Expr> {
    args.iter()
        .enumerate()
        .filter(move |(k, _)| is_branch(f, *k))
        .map(|(_, a)| a)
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
        Val::List(_) | Val::Table(_) | Val::RefTable { .. } | Val::Text { .. } => {
            Val::Trials(vec![f64::NAN; n])
        }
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

/// Number of cells of a range argument.
fn range_len(v: &Val) -> usize {
    match v {
        Val::Const(_) | Val::Trials(_) | Val::Text { .. } => 1,
        Val::List(l) => l.len(),
        Val::Table(rows) => rows.len() * rows.first().map_or(0, Vec::len),
        Val::RefTable { cells, .. } => cells.len(),
        Val::Matrix { periods, .. } => *periods,
    }
}

/// Cell `i` (row-major) of a range argument in trial `t`.
#[inline]
pub(crate) fn range_at(v: &Val, i: usize, t: usize) -> f64 {
    match v {
        Val::Const(_) | Val::Trials(_) | Val::Text { .. } => v.at(t),
        Val::List(l) => l[i],
        Val::Table(rows) => {
            let cols = rows[0].len();
            rows[i / cols][i % cols]
        }
        Val::RefTable { cells, .. } => cells[i].at(t),
        Val::Matrix { periods, data } => data[t * periods + i],
    }
}

/// Whether a value is text or a table with a text cell.
fn has_text(v: &Val) -> bool {
    match v {
        Val::Text { .. } => true,
        Val::RefTable { cells, .. } => cells.iter().any(|c| matches!(c, Val::Text { .. })),
        _ => false,
    }
}

fn is_table(v: &Val) -> bool {
    matches!(v, Val::Table(_) | Val::RefTable { .. })
}

/// (rows, columns) of a range: a list or per-period row is one column.
pub(crate) fn range_dims(v: &Val) -> (usize, usize) {
    match v {
        Val::Table(rows) => (rows.len(), rows.first().map_or(0, Vec::len)),
        Val::RefTable { cols, cells } => (cells.len() / (*cols).max(1), *cols),
        v => (range_len(v), 1),
    }
}

/// MATCH(key, range, [type]) and INDEX(range, row, [column]) on tables (INDEX of a list with one
/// index is [`Func::apply`]'s).
fn lookup_range(f: Func, vals: &[Val], n: usize, varying: bool) -> Val {
    let varying = varying
        || vals.iter().any(|v| match v {
            Val::RefTable { cells, .. } => cells.iter().any(|c| matches!(c, Val::Trials(_))),
            _ => false,
        });
    let at = |t: usize| {
        if f == Func::Match {
            let range = &vals[1];
            let kind = vals.get(2).map_or(1.0, |v| v.at(t));
            crate::func::find(
                range_len(range),
                |i| range_at(range, i, t),
                vals[0].at(t),
                kind,
            )
        } else {
            let range = &vals[0];
            let (rows, cols) = range_dims(range);
            crate::func::index(
                rows,
                cols,
                |r, c| range_at(range, r * cols + c, t),
                vals[1].at(t),
                vals.get(2).map(|v| v.at(t)),
            )
        }
    };
    if varying {
        Val::Trials((0..n).map(at).collect())
    } else {
        Val::Const(at(0))
    }
}

/// SUMIF(S), COUNTIF(S), AVERAGEIFS, MINIFS, MAXIFS over ranges of one size (else NaN).
fn conditional(f: Func, vals: &[Val], n: usize, varying: bool) -> Val {
    use crate::func::{Criterion, round15};
    // Value range (none for COUNTIF(S)) and (range, criterion code, criterion value) triples.
    let (value, crits): (Option<&Val>, Vec<&[Val]>) = match f {
        Func::Sumif => (Some(vals.get(3).unwrap_or(&vals[0])), vec![&vals[..3]]),
        Func::Countif | Func::Countifs => (None, vals.chunks(3).collect()),
        _ => (Some(&vals[0]), vals[1..].chunks(3).collect()),
    };
    let len = range_len(&crits[0][0]);
    let same =
        crits.iter().all(|c| range_len(&c[0]) == len) && value.is_none_or(|v| range_len(v) == len);
    let varying = varying
        || vals.iter().any(|v| match v {
            Val::RefTable { cells, .. } => cells.iter().any(|c| matches!(c, Val::Trials(_))),
            _ => false,
        });
    let at = |t: usize| {
        if !same {
            return f64::NAN;
        }
        let mut tests = Vec::with_capacity(crits.len());
        for c in &crits {
            let (op, rounded) = Criterion::from_code(c[1].at(t));
            let x = c[2].at(t);
            if x.is_nan() {
                return f64::NAN;
            }
            tests.push((&c[0], op, if rounded { round15(x) } else { x }));
        }
        let selected = (0..len)
            .filter(|&i| {
                tests
                    .iter()
                    .all(|(r, op, x)| op.matches(range_at(r, i, t), *x))
            })
            .map(|i| value.map_or(0.0, |v| range_at(v, i, t)));
        crate::func::conditional(f, selected)
    };
    if varying {
        Val::Trials((0..n).map(at).collect())
    } else {
        Val::Const(at(0))
    }
}

fn call(f: Func, vals: &[Val], n: usize) -> Val {
    let varying = vals
        .iter()
        .any(|v| matches!(v, Val::Trials(_) | Val::Matrix { .. }));
    if f == Func::Table {
        return Val::RefTable {
            cols: vals[0].at(0) as usize,
            cells: Arc::new(vals[1..].to_vec()),
        };
    }
    if f.is_range(0) {
        return conditional(f, vals, n, varying);
    }
    if f == Func::Match || (f == Func::Index && (vals.len() == 3 || is_table(&vals[0]))) {
        return lookup_range(f, vals, n, varying);
    }
    if let (Func::Vlookup | Func::Hlookup, Some(Val::RefTable { cols, cells })) = (f, vals.get(1)) {
        let rows = cells.len() / (*cols).max(1);
        let at = |t: usize| {
            let approximate = vals.get(3).map_or(1.0, |v| v.at(t));
            crate::func::lookup_cells(
                rows,
                *cols,
                |r, c| cells[r * cols + c].at(t),
                f == Func::Hlookup,
                vals[0].at(t),
                vals[2].at(t),
                approximate,
            )
        };
        return if varying || cells.iter().any(|v| matches!(v, Val::Trials(_))) {
            Val::Trials((0..n).map(at).collect())
        } else {
            Val::Const(at(0))
        };
    }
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
    // A table argument is a range: its cells row-major, as a list (the same values, in the same
    // order, as naming each cell).
    let varying = varying
        || vals.iter().any(|v| match v {
            Val::RefTable { cells, .. } => cells.iter().any(|c| matches!(c, Val::Trials(_))),
            _ => false,
        });
    let mut ranges: Vec<Vec<f64>> = vals
        .iter()
        .map(|v| vec![0.0; if is_table(v) { range_len(v) } else { 0 }])
        .collect();
    let mut single = vec![0.0; vals.len()];
    let mut at = |t: usize| {
        for (k, v) in vals.iter().enumerate() {
            single[k] = v.at(t);
            if is_table(v) {
                for (i, c) in ranges[k].iter_mut().enumerate() {
                    *c = range_at(v, i, t);
                }
            }
        }
        let slices: Vec<&[f64]> = vals
            .iter()
            .enumerate()
            .map(|(k, v)| match v {
                Val::List(l) => l.as_slice(),
                Val::Table(_) | Val::RefTable { .. } => ranges[k].as_slice(),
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
