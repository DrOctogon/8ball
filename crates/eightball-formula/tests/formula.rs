use eightball_formula::{Def, Program, Val};
use eightball_model::io::from_yaml_str;

fn program(yaml: &str) -> Program {
    Program::compile(&from_yaml_str(yaml).unwrap()).unwrap_or_else(|e| panic!("{e:?}"))
}

/// Evaluate a standalone expression with no trial variation.
fn value(expr: &str) -> f64 {
    let p = program("schema: 8ball/v0\nname: t\ninputs: { list: [-10000, 3000, 4200, 6800] }\n");
    let env: Vec<Val> = p
        .nodes
        .iter()
        .map(|n| match &n.def {
            Def::Const(v) => v.clone(),
            _ => Val::Const(f64::NAN),
        })
        .collect();
    match p.eval(
        &p.compile_expr(expr)
            .unwrap_or_else(|e| panic!("{expr}: {e:?}")),
        &env,
        1,
    ) {
        Val::Const(v) => v,
        other => panic!("{other:?}"),
    }
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn excel_documented_results() {
    // Values from Microsoft's Excel function documentation examples.
    let cases = [
        ("PMT(8%/12, 10, 10000)", -1037.03, 0.01),
        ("FV(0.06/12, 10, -200, -500, 1)", 2581.40, 0.01),
        ("PV(0.08/12, 12*20, 500, 0, 0)", -59777.15, 0.01),
        ("NPV(0.1, -10000, 3000, 4200, 6800)", 1188.44, 0.01),
        ("NPV(0.1, list)", 1188.44, 0.01),
        (
            "IRR(-70000, 12000, 15000, 18000, 21000, 26000)",
            0.0866,
            0.0001,
        ),
        ("NPER(0.12/12, -100, -1000, 10000, 1)", 59.6738657, 1e-6),
        ("ROUND(2.15, 1)", 2.2, 1e-12),
        ("ROUND(-1.475, 2)", -1.48, 1e-12),
        ("ROUNDUP(-5.61, 1)", -5.7, 1e-12),
        ("ROUNDDOWN(5.67891, 3)", 5.678, 1e-12),
        ("MOD(-3, 2)", 1.0, 0.0),
        ("INT(-8.9)", -9.0, 0.0),
        ("CEILING(2.5, 1)", 3.0, 0.0),
        ("MROUND(10, 3)", 9.0, 0.0),
        ("-2^2", 4.0, 0.0),
        ("SIN(PI()/2) + COS(0)", 2.0, 1e-12),
        ("ATAN2(1, 1)", std::f64::consts::FRAC_PI_4, 1e-12),
        ("TANH(0)", 0.0, 0.0),
        ("2^3^2", 64.0, 0.0),
        ("50%", 0.5, 0.0),
        ("IF(1 > 2, 10, 20)", 20.0, 0.0),
        ("IFS(FALSE, 1, TRUE, 2)", 2.0, 0.0),
        ("AND(TRUE, 1, 0)", 0.0, 0.0),
        ("IFERROR(1/0, 7)", 7.0, 0.0),
        ("CHOOSE(2, 5, 6, 7)", 6.0, 0.0),
        ("INDEX(list, 3)", 4200.0, 0.0),
        ("SUM(list) + MAX(1, 2)", 4002.0, 0.0),
        ("MEDIAN(5, 1, 3, 2)", 2.5, 0.0),
        (
            "SUMPRODUCT(list, list)",
            1e8 + 9e6 + 17_640_000.0 + 46_240_000.0,
            1e-6,
        ),
    ];
    for (expr, want, tol) in cases {
        let got = value(expr);
        assert!(close(got, want, tol), "{expr} = {got}, want {want}");
    }
}

#[test]
fn vectorized_evaluation_broadcasts_constants() {
    let p = program(
        "schema: 8ball/v0\nname: t\ninputs: { rent: 500 }\nassumptions: { units: { dist: { type: uniform, min: 0, max: 1 } } }\nformulas:\n  revenue: units * rent\n  big: IF(revenue > 600, 1, 0)\n",
    );
    let (rent, units) = (p.index_of("rent").unwrap(), p.index_of("units").unwrap());
    let mut env = vec![Val::Const(f64::NAN); p.nodes.len()];
    env[rent] = Val::Const(500.0);
    env[units] = Val::Trials(vec![1.0, 2.0, 3.0]);
    for &i in &p.order {
        if let Def::Formula(e) = &p.nodes[i].def {
            env[i] = p.eval(e, &env, 3);
        }
    }
    assert_eq!(
        env[p.index_of("revenue").unwrap()],
        Val::Trials(vec![500.0, 1000.0, 1500.0])
    );
    assert_eq!(
        env[p.index_of("BIG").unwrap()],
        Val::Trials(vec![0.0, 1.0, 1.0])
    );
}

#[test]
fn order_respects_dependencies_including_assumption_params() {
    let p = program(
        "schema: 8ball/v0\nname: t\nformulas: { c: b + 1, b: a * 2 }\ninputs: { base: 10 }\nassumptions: { a: { dist: { type: normal, mean: base * 3, sd: 1 } } }\n",
    );
    let pos = |n: &str| {
        p.order
            .iter()
            .position(|&i| i == p.index_of(n).unwrap())
            .unwrap()
    };
    assert!(pos("base") < pos("a") && pos("a") < pos("b") && pos("b") < pos("c"));
}

#[test]
fn grid_cell_references_resolve_through_the_mapping() {
    let p = program(
        "schema: 8ball/v0\nname: t\ninputs: { rent: 500 }\nformulas: { x: C4 * 2, y: $C$4 + 1 }\ngrid: { sheet: Model, cells: { C4: rent } }\n",
    );
    let x = p.index_of("x").unwrap();
    let Def::Formula(e) = &p.nodes[x].def else {
        panic!()
    };
    assert_eq!(
        p.eval(e, &[Val::Const(500.0), Val::Const(0.0), Val::Const(0.0)], 1),
        Val::Const(1000.0)
    );
}

#[test]
fn errors_are_reported_together_with_paths() {
    let m = from_yaml_str(
        "schema: 8ball/v0\nname: t\ninputs: { list: [1, 2], label: hello }\nformulas:\n  a: ghost + 1\n  b: XLOOKUP(1, 2, 3)\n  c: list * 2\n  d: label + 1\n  e: 1 +* 2\n  f: D9\n",
    )
    .unwrap();
    let errs = Program::compile(&m).unwrap_err();
    let got: Vec<(&str, &str)> = errs.iter().map(|d| (d.code, d.path.as_str())).collect();
    for want in [
        ("E021", "formulas.a"),
        ("E023", "formulas.b"),
        ("E024", "formulas.c"),
        ("E028", "formulas.d"),
        ("E020", "formulas.e"),
        ("E021", "formulas.f"),
    ] {
        assert!(got.contains(&want), "missing {want:?} in {got:?}");
    }
    assert!(errs[0].message.contains("ghost"));
}

#[test]
fn cycles_are_reported() {
    let m = from_yaml_str(
        "schema: 8ball/v0\nname: t\nformulas: { a: b + 1, b: c + 1, c: a + 1, ok: 1 }\n",
    )
    .unwrap();
    let errs = Program::compile(&m).unwrap_err();
    assert_eq!(errs.len(), 3);
    assert!(
        errs.iter()
            .all(|d| d.code == "E022" && d.message.contains("a, b, c"))
    );
}

#[test]
fn arity_and_case_insensitive_names() {
    let m = from_yaml_str("schema: 8ball/v0\nname: t\ninputs: { Rate: 2 }\nformulas: { a: rate * RATE, b: ROUND(1) }\n").unwrap();
    let errs = Program::compile(&m).unwrap_err();
    assert_eq!(errs.len(), 1);
    assert!(
        errs[0].message.contains("ROUND takes 2"),
        "{}",
        errs[0].message
    );
}

#[test]
fn templates_and_fixture_compile() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    for f in [
        "templates/futura-apartments.8ball.yaml",
        "crates/eightball-model/tests/fixtures_all_sections.8ball.yaml",
    ] {
        let m = eightball_model::io::load(std::path::Path::new(&format!("{root}/{f}"))).unwrap();
        Program::compile(&m).unwrap_or_else(|e| panic!("{f}: {e:?}"));
    }
}

#[test]
fn decision_tree_expressions_compile_against_model_names() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../eightball-model/tests/fixtures_all_sections.8ball.yaml"
    );
    let text = std::fs::read_to_string(path)
        .unwrap()
        .replace("payoff: npv", "payoff: npv_typo")
        .replace("\"1 - 0.25\"", "\"1 - \"");
    let m = eightball_model::io::from_yaml_str(&text).unwrap();
    let errs: Vec<(&str, String)> = Program::compile(&m)
        .unwrap_err()
        .into_iter()
        .map(|d| (d.code, d.path))
        .collect();
    assert_eq!(
        errs,
        [
            (
                "E020",
                "decision_tree.nodes.market.chance.branches.1.p".into()
            ),
            ("E021", "decision_tree.nodes.boom.end.payoff".into()),
        ]
    );
}

/// Compile with iteration on and solve every cycle over `env` (inputs filled by the caller).
fn solve(p: &Program, env: &mut [Val], n: usize) -> Vec<usize> {
    let mut unconverged = vec![];
    for &i in &p.order {
        match (p.cycle_of[i], &p.nodes[i].def) {
            (Some(c), _) if p.cycles[c][0] == i => unconverged.push(p.iterate_cycle(c, env, n)),
            (Some(_), _) => {}
            (None, Def::Formula(e)) => env[i] = p.eval(e, env, n),
            _ => {}
        }
    }
    unconverged
}

#[test]
fn iterated_cycle_reaches_the_fixed_point() {
    let p = program(
        "schema: 8ball/v0\nname: t\nsettings: { iteration: { max_change: 1.0e-12 } }\ninputs: { a: 1 }\nformulas:\n  y: 0.5 * x + 1\n  x: 0.5 * y + a\n  z: x + y\n",
    );
    let names: Vec<&str> = p.cycles[0]
        .iter()
        .map(|&i| p.nodes[i].name.as_str())
        .collect();
    assert_eq!(names, ["x", "y"], "members sorted by name");
    let pos = |n: &str| {
        p.order
            .iter()
            .position(|&i| i == p.index_of(n).unwrap())
            .unwrap()
    };
    assert!(pos("a") < pos("x") && pos("x") + 1 == pos("y") && pos("y") < pos("z"));

    let mut env = vec![Val::Const(f64::NAN); p.nodes.len()];
    env[p.index_of("a").unwrap()] = Val::Const(1.0);
    assert_eq!(solve(&p, &mut env, 1), [0]);
    let at = |env: &[Val], n: &str, t: usize| env[p.index_of(n).unwrap()].at(t);
    assert!((at(&env, "x", 0) - 2.0).abs() < 1e-11 && (at(&env, "y", 0) - 2.0).abs() < 1e-11);
    assert!((at(&env, "z", 0) - 4.0).abs() < 1e-11);

    // Per trial: x = (0.5 + a) / 0.75. A trial's result does not depend on its block.
    let a = [1.0, 3.0, -7.5, 1.0e6];
    let mut block = vec![Val::Const(f64::NAN); p.nodes.len()];
    block[p.index_of("a").unwrap()] = Val::Trials(a.to_vec());
    assert_eq!(solve(&p, &mut block, a.len()), [0]);
    for (t, &at_t) in a.iter().enumerate() {
        let want = (0.5 + at_t) / 0.75;
        assert!((at(&block, "x", t) - want).abs() < 1e-9 * want.abs().max(1.0));
        let mut single = vec![Val::Const(f64::NAN); p.nodes.len()];
        single[p.index_of("a").unwrap()] = Val::Trials(vec![at_t]);
        solve(&p, &mut single, 1);
        assert_eq!(at(&single, "x", 0).to_bits(), at(&block, "x", t).to_bits());
    }
}

#[test]
fn iteration_stops_at_max_change_like_excel() {
    // A self-reference halving the distance to 2 each sweep: 1, 1.5, 1.75, …
    let p = program(
        "schema: 8ball/v0\nname: t\nsettings: { iteration: {} }\nformulas:\n  x: x / 2 + 1\n",
    );
    assert_eq!(
        (p.iteration.max_iterations, p.iteration.max_change),
        (100, 0.001)
    );
    let mut env = vec![Val::Const(f64::NAN); p.nodes.len()];
    assert_eq!(solve(&p, &mut env, 1), [0]);
    // Stops at the first sweep that changes it by at most 0.001: 2 - 2^-10.
    assert_eq!(env[0].at(0), 2.0 - 2f64.powi(-10));
}

#[test]
fn non_converging_trials_are_counted() {
    let p = program(
        "schema: 8ball/v0\nname: t\nsettings: { iteration: { max_iterations: 50 } }\ninputs: { g: 1 }\nformulas:\n  x: y * g + 1\n  y: x\n",
    );
    let mut env = vec![Val::Const(f64::NAN); p.nodes.len()];
    // g = 0.5 converges, g = 1 grows by 1 per sweep, g = -1 oscillates.
    env[p.index_of("g").unwrap()] = Val::Trials(vec![0.5, 1.0, -1.0]);
    assert_eq!(solve(&p, &mut env, 3), [2]);
    assert!((env[p.index_of("x").unwrap()].at(0) - 2.0).abs() < 0.01);
    assert_eq!(env[p.index_of("x").unwrap()].at(1), 50.0);
}

#[test]
fn cycles_without_iteration_or_through_non_formulas_are_errors() {
    let errs = |yaml: &str| Program::compile(&from_yaml_str(yaml).unwrap()).unwrap_err();
    let e = errs(
        "schema: 8ball/v0\nname: t\nsettings: { iteration: {} }\nformulas: { m: a + 1 }\nassumptions: { a: { dist: { type: normal, mean: m, sd: 1 } } }\n",
    );
    assert!(
        e.iter().any(|d| d.code == "E022"
            && d.path == "assumptions.a"
            && d.message.contains("only formulas")),
        "{e:?}"
    );
    let e = errs(
        "schema: 8ball/v0\nname: t\nsettings: { iteration: {} }\ntimeline: { periods: 3 }\nformulas:\n  x: y + PERIOD()\n  y: x / 2\n",
    );
    assert!(
        e.iter()
            .any(|d| d.code == "E022" && d.message.contains("per period")),
        "{e:?}"
    );
}

#[test]
fn iteration_starts_from_initial_values() {
    // From 0 the logarithm gives -inf, then NaN; from 3 it settles at x = LN(x) + 3 ≈ 4.5052.
    let yaml = |initial: &str| {
        format!(
            "schema: 8ball/v0\nname: t\nsettings: {{ iteration: {{ max_change: 1.0e-12{initial} }} }}\nformulas:\n  x: LN(x) + 3\n"
        )
    };
    let mut env = vec![Val::Const(f64::NAN)];
    solve(&program(&yaml("")), &mut env, 1);
    assert!(env[0].at(0).is_nan());
    let p = program(&yaml(", initial: { x: 3 }"));
    let mut env = vec![Val::Const(f64::NAN)];
    assert_eq!(solve(&p, &mut env, 1), [0]);
    let x = env[0].at(0);
    assert!((x - x.ln() - 3.0).abs() < 1e-11, "{x}");
}

#[test]
fn ref_table_lookups_read_node_values_per_trial() {
    let p = program(
        "schema: 8ball/v0\nname: t\ninputs:\n  base: 1\n  cover: 0\n  spreads:\n    - [0, v1]\n    - [k2, 0.25]\n    - [4, 0.3]\nformulas:\n  k2: base + 1\n  v1: base * 0.1\n  spread: VLOOKUP(cover, spreads, 2)\n  exact: VLOOKUP(2, spreads, 2, FALSE)\n  across: HLOOKUP(0, spreads, 2)\n",
    );
    let mut env: Vec<Val> = p
        .nodes
        .iter()
        .map(|n| match &n.def {
            Def::Const(v) => v.clone(),
            _ => Val::Const(f64::NAN),
        })
        .collect();
    env[p.index_of("base").unwrap()] = Val::Trials(vec![1.0, 2.0]);
    env[p.index_of("cover").unwrap()] = Val::Trials(vec![2.5, 2.5]);
    solve(&p, &mut env, 2);
    let at = |n: &str| env[p.index_of(n).unwrap()].to_trials(2);
    // Keys [0, 2, 4] in trial 0, [0, 3, 4] in trial 1.
    assert_eq!(at("spread"), [0.25, 0.2]);
    let exact = at("exact");
    assert!(exact[0] == 0.25 && exact[1].is_nan());
    assert_eq!(at("across"), [2.0, 3.0]);
}

#[test]
fn list_functions_take_tables_as_ranges_bit_for_bit() {
    // Each function over a table (cells row-major) equals it over the cells named one by one.
    let p = program(
        "schema: 8ball/v0\nname: t\ninputs:\n  base: 0.1\n  c: 0.3\n  consts: [[0.1, 0.2], [0.3, 7]]\n  cells: [[a, b], [c, 7]]\nformulas:\n  a: base\n  b: base * 2\n",
    );
    let mut env: Vec<Val> = p
        .nodes
        .iter()
        .map(|n| match &n.def {
            Def::Const(v) => v.clone(),
            _ => Val::Const(f64::NAN),
        })
        .collect();
    env[p.index_of("base").unwrap()] = Val::Trials(vec![0.1, 1e16]);
    solve(&p, &mut env, 2);
    for f in [
        "SUM", "PRODUCT", "AVERAGE", "MIN", "MAX", "COUNT", "MEDIAN", "STDEV", "STDEV.S",
        "STDEV.P", "IRR", "AND", "OR", "XOR",
    ] {
        let eval = |src: &str| p.eval(&p.compile_expr(src).unwrap(), &env, 2).to_trials(2);
        let listed = eval(&format!("{f}(a, b, c, 7)"));
        let ranged = eval(&format!("{f}(cells)"));
        assert_eq!(
            listed.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
            ranged.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
            "{f}: {listed:?} {ranged:?}"
        );
    }
    let eval = |src: &str| p.eval(&p.compile_expr(src).unwrap(), &env, 2).to_trials(2);
    assert_eq!(eval("NPV(0.1, cells)"), eval("NPV(0.1, a, b, c, 7)"));
    assert_eq!(eval("SUM(consts, 1)"), eval("SUM(0.1, 0.2, 0.3, 7, 1)"));
    assert_eq!(
        eval("SUMPRODUCT(cells, consts)"),
        eval("a * 0.1 + b * 0.2 + c * 0.3 + 7 * 7")
    );
    assert_eq!(eval("SUM(cells)")[1], 1e16 + 2e16 + 0.3 + 7.0);
}

#[test]
fn ref_table_on_an_iterated_cycle() {
    // rate → cover → lookup row 2, whose spread is a formula of rate: rate = rate / 2 + 0.005.
    let p = program(
        "schema: 8ball/v0\nname: t\nsettings: { iteration: { max_change: 1.0e-12 } }\ninputs:\n  spreads: [[0, 0.08], [40, floor]]\nformulas:\n  cover: 3 / rate\n  floor: rate / 2 + 0.005\n  rate: VLOOKUP(cover, spreads, 2)\n",
    );
    assert_eq!(p.cycles.len(), 1);
    let mut env = vec![Val::Const(f64::NAN); p.nodes.len()];
    assert_eq!(solve(&p, &mut env, 1), [0]);
    let rate = env[p.index_of("rate").unwrap()].at(0);
    assert!((rate - 0.01).abs() < 1e-10, "{rate}");
}

#[test]
fn ref_table_misuse_is_a_compile_error() {
    let errs = |cells: &str, formula: &str| {
        Program::compile(&from_yaml_str(&format!("schema: 8ball/v0\nname: t\ninputs:\n  list: [1, 2]\n  t: {cells}\nformulas:\n  f: {formula}\n")).unwrap())
            .unwrap_err()
            .into_iter()
            .map(|d| format!("{} {} {}", d.code, d.path, d.message))
            .collect::<Vec<_>>()
    };
    let e = errs("[[0, ghost]]", "VLOOKUP(0, t, 2)");
    assert!(
        e[0].starts_with("E021 inputs.t.0.1 unknown name 'ghost'"),
        "{e:?}"
    );
    let e = errs("[[0, list]]", "VLOOKUP(0, t, 2)");
    assert!(e[0].starts_with("E024 inputs.t.0.1"), "{e:?}");
    let e = errs("[[0, f]]", "VLOOKUP(0, t, 3)");
    assert!(
        e[0].contains("column 3 is outside table 't' (1 to 2)"),
        "{e:?}"
    );
    let e = errs("[[0, f]]", "t + 1");
    assert!(e[0].contains("'t' is a table"), "{e:?}");
}

#[test]
fn conditional_aggregates_read_node_tables_and_varying_criteria_per_trial() {
    // `amounts` names a formula; `cut` varies per trial.
    let p = program(
        "schema: 8ball/v0\nname: t\ninputs:\n  base: 1\n  cut: 0\n  keys: [1, 2, 3]\n  amounts: [[10], [extra], [30]]\nformulas:\n  extra: base * 20\n  over: SUMIFS(amounts, keys, \">=\" & cut)\n  n: COUNTIF(keys, \">\" & cut)\n  low: MINIFS(amounts, keys, \"<>\" & cut)\n  none: NA()\n",
    );
    let mut env: Vec<Val> = p
        .nodes
        .iter()
        .map(|n| match &n.def {
            Def::Const(v) => v.clone(),
            _ => Val::Const(f64::NAN),
        })
        .collect();
    env[p.index_of("base").unwrap()] = Val::Trials(vec![1.0, 2.0]);
    env[p.index_of("cut").unwrap()] = Val::Trials(vec![2.0, 3.0]);
    solve(&p, &mut env, 2);
    let at = |n: &str| env[p.index_of(n).unwrap()].to_trials(2);
    assert_eq!(at("over"), [50.0, 30.0]);
    assert_eq!(at("n"), [1.0, 0.0]);
    assert_eq!(at("low"), [10.0, 10.0]);
    assert!(at("none").iter().all(|v| v.is_nan()));
}

#[test]
fn conditional_aggregate_misuse_is_a_compile_error() {
    let errs = |formula: &str| {
        Program::compile(
            &from_yaml_str(&format!(
                "schema: 8ball/v0\nname: t\ninputs:\n  a: [1, 2]\n  b: [1, 2, 3]\n  t: [[1, 2], [3, 4]]\n  label: x\nformulas:\n  f: {formula}\n"
            ))
            .unwrap(),
        )
        .unwrap_err()
        .into_iter()
        .map(|d| format!("{} {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join("; ")
    };
    assert!(errs("SUMIFS(a, b, 1)").contains("E024 SUMIFS: 'b' has 3 cells and 'a' 2"));
    assert!(errs("SUMIFS(a, a, \"yes\")").contains("E024 criterion \"yes\""));
    assert!(errs("COUNTIF(a, \"x\" & 1)").contains("E024 criterion \"x\""));
    assert!(errs("SUMIFS(a, a + 1, 1)").contains("must name a list, a table or a value"));
    assert!(errs("SUMIFS(a, a)").contains("E023 SUMIFS takes at least 3"));
    assert!(
        errs("SUMIFS(a, a, 1, b)")
            .contains("E023 SUMIFS takes a range, then range/criterion pairs")
    );
    assert!(errs("COUNTIFS(a, 1, b)").contains("E023 COUNTIFS takes range/criterion pairs"));
    assert!(errs("COUNTIF(label, 1)").contains("'label' is text"));
    // A 2 × 2 table and a 4-value list have the same number of cells.
    assert!(
        Program::compile(
            &from_yaml_str("schema: 8ball/v0\nname: t\ninputs:\n  l: [1, 2, 3, 4]\n  t: [[1, 2], [3, 4]]\nformulas:\n  f: SUMIFS(t, l, \">2\")\n").unwrap()
        )
        .is_ok()
    );
}

#[test]
fn criterion_numbers_compare_like_libreoffice() {
    use eightball_formula::func::{Criterion, approx_eq, plain_number, round15};
    assert!(approx_eq(0.1 + 0.2, 0.3));
    assert!(!approx_eq(0.3, 0.3 + 1e-14));
    assert!(!approx_eq(0.0, 1e-300));
    // Two different integers are never equal, however close.
    assert!(!approx_eq(4e15, 4e15 + 1.0));
    assert_eq!(round15(1.0 / 3.0), 0.333333333333333);
    assert_eq!(round15(45000.0 + 1.0 / 48.0), 45000.0208333333);
    assert!(Criterion::Le.matches(1.0 / 3.0, round15(1.0 / 3.0)));
    assert!(!Criterion::Lt.matches(0.1 + 0.2, 0.3));
    assert!(Criterion::Ne.matches(f64::NAN, 1.0) && !Criterion::Eq.matches(f64::NAN, f64::NAN));
    for (text, want) in [
        ("5", Some(5.0)),
        (" -0.25 ", Some(-0.25)),
        ("1e3", Some(1000.0)),
        (".5", Some(0.5)),
        ("5.", Some(5.0)),
        ("5%", None),
        ("$5", None),
        ("1/1/2020", None),
        ("inf", None),
        ("", None),
        (".", None),
        ("1e", None),
    ] {
        assert_eq!(plain_number(text), want, "{text:?}");
    }
    assert_eq!(Criterion::split("<>x"), (Criterion::Ne, "x"));
    assert_eq!(Criterion::split("=<5"), (Criterion::Eq, "<5"));
    for op in [Criterion::Eq, Criterion::Ge] {
        for rounded in [false, true] {
            assert_eq!(Criterion::from_code(op.code(rounded)), (op, rounded));
        }
    }
}

#[test]
fn match_and_index_check_their_ranges_and_read_node_tables() {
    let errs = |formula: &str| {
        Program::compile(
            &from_yaml_str(&format!(
                "schema: 8ball/v0\nname: t\ninputs:\n  up: [1, 3, 2]\n  t: [[1, 2], [3, 4]]\nformulas:\n  f: {formula}\n"
            ))
            .unwrap(),
        )
        .err()
        .map(|e| e.into_iter().map(|d| d.message).collect::<Vec<_>>().join("; "))
        .unwrap_or_default()
    };
    assert!(errs("MATCH(1, t, 0)").contains("MATCH searches one row or column; 't' is 2 × 2"));
    assert!(errs("MATCH(2, up)").contains("needs 'up' sorted ascending (2 comes after 3)"));
    assert!(errs("MATCH(2, up, -1)").contains("sorted descending (3 comes after 1)"));
    assert_eq!(errs("MATCH(2, up, 0)"), "");
    assert!(errs("INDEX(t, 2)").contains("INDEX on table 't' (2 × 2) needs a row and a column"));
    assert_eq!(errs("INDEX(t, 2, 1) + INDEX(up, 2)"), "");

    // A table naming a formula is read per trial.
    let p = program(
        "schema: 8ball/v0\nname: t\ninputs:\n  base: 1\n  key: 0\n  grid: [[1, moving], [3, 4]]\n  row: [[5, moving, 7]]\nformulas:\n  moving: base * 10\n  pos: MATCH(key, row, 0)\n  at: INDEX(grid, 1, pos)\n",
    );
    let mut env: Vec<Val> = p
        .nodes
        .iter()
        .map(|n| match &n.def {
            Def::Const(v) => v.clone(),
            _ => Val::Const(f64::NAN),
        })
        .collect();
    env[p.index_of("base").unwrap()] = Val::Trials(vec![1.0, 2.0]);
    env[p.index_of("key").unwrap()] = Val::Trials(vec![10.0, 5.0]);
    solve(&p, &mut env, 2);
    let at = |n: &str| env[p.index_of(n).unwrap()].to_trials(2);
    assert_eq!(at("pos"), [2.0, 1.0]);
    assert_eq!(at("at"), [10.0, 1.0]);
}
