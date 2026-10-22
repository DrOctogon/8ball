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
        "schema: 8ball/v0\nname: t\ninputs: { list: [1, 2], label: hello }\nformulas:\n  a: ghost + 1\n  b: VLOOKUP(1, 2, 3)\n  c: list * 2\n  d: label + 1\n  e: 1 +* 2\n  f: D9\n",
    )
    .unwrap();
    let errs = Program::compile(&m).unwrap_err();
    let got: Vec<(&str, &str)> = errs.iter().map(|d| (d.code, d.path.as_str())).collect();
    for want in [
        ("E021", "formulas.a"),
        ("E023", "formulas.b"),
        ("E024", "formulas.c"),
        ("E024", "formulas.d"),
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
