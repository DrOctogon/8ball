//! NORMSDIST, NORM.S.DIST, STDEV and VLOOKUP/HLOOKUP vs oracles/fixtures/excel_functions.json
//! (oracles/gen_excel_functions.py: SciPy, numpy, and lookups cross-checked in LibreOffice).

use eightball_formula::{Def, Expr, Func, Program, Val};
use eightball_model::io::from_yaml_str;
use serde_json::Value;

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracles/fixtures/excel_functions.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Compile `expr` against `inputs` (a JSON object of input values) and evaluate it.
fn eval(inputs: Value, expr: &str) -> Result<f64, String> {
    let model = serde_json::json!({ "schema": "8ball/v0", "name": "t", "inputs": inputs });
    let p =
        Program::compile(&serde_json::from_value(model).unwrap()).map_err(|e| format!("{e:?}"))?;
    let env: Vec<Val> = p
        .nodes
        .iter()
        .map(|n| match &n.def {
            Def::Const(v) => v.clone(),
            _ => Val::Const(f64::NAN),
        })
        .collect();
    let e = p
        .compile_expr(expr)
        .map_err(|e| format!("{}: {}", e.code, e.message))?;
    match p.eval(&e, &env, 1) {
        Val::Const(v) => Ok(v),
        other => panic!("{other:?}"),
    }
}

fn rel_err(got: f64, want: f64) -> f64 {
    if got == want {
        0.0
    } else {
        (got - want).abs() / want.abs().max(f64::MIN_POSITIVE)
    }
}

#[test]
fn normal_cdf_and_pdf_match_scipy() {
    let mut worst: f64 = 0.0;
    for case in fixture()["normal"].as_array().unwrap() {
        let z = case["z"].as_f64().unwrap();
        let (cdf, pdf) = (case["cdf"].as_f64().unwrap(), case["pdf"].as_f64().unwrap());
        let inputs = serde_json::json!({ "z": z });
        for (expr, want) in [
            ("NORMSDIST(z)", cdf),
            ("NORM.S.DIST(z, TRUE)", cdf),
            ("NORM.S.DIST(z, 1)", cdf),
            ("NORM.S.DIST(z, FALSE)", pdf),
        ] {
            let got = eval(inputs.clone(), expr).unwrap();
            // Relative 1e-12 down to 1e-300; below that (z < -37) values are subnormal.
            let err = if want.abs() < 1e-300 {
                (got - want).abs()
            } else {
                rel_err(got, want)
            };
            worst = worst.max(err);
            assert!(err <= 1e-12, "{expr} at z = {z}: {got} vs {want}");
        }
    }
    println!("worst relative error vs SciPy: {worst:e}");
}

#[test]
fn stdev_matches_numpy() {
    for case in fixture()["stdev"].as_array().unwrap() {
        let inputs = serde_json::json!({ "xs": case["values"] });
        let (sample, population) = (
            case["sample"].as_f64().unwrap(),
            case["population"].as_f64().unwrap(),
        );
        for (expr, want) in [
            ("STDEV(xs)", sample),
            ("STDEV.S(xs)", sample),
            ("STDEV.P(xs)", population),
        ] {
            let got = eval(inputs.clone(), expr).unwrap();
            assert!(
                (got - want).abs() <= 1e-12 * want.abs().max(1e-300),
                "{expr} on {}: {got} vs {want}",
                case["name"]
            );
        }
    }
    let none = serde_json::json!({});
    assert_eq!(
        eval(none.clone(), "STDEV(1, 2, 3, 4)").unwrap(),
        1.2909944487358056
    );
    assert!(eval(none.clone(), "STDEV(5)").unwrap().is_nan()); // #DIV/0!
    assert_eq!(eval(none, "STDEV.P(5)").unwrap(), 0.0);
}

#[test]
fn lookups_match_excel_cases() {
    let f = fixture();
    let tables = &f["tables"];
    for case in f["lookups"].as_array().unwrap() {
        let mut inputs = tables.clone();
        inputs["key"] = case["key"].clone();
        inputs["idx"] = case["index"].clone();
        let approximate = match case["approximate"].as_bool() {
            None => String::new(),
            Some(true) => ", TRUE".into(),
            Some(false) => ", FALSE".into(),
        };
        let expr = format!(
            "{}(key, {}, idx{approximate})",
            case["function"].as_str().unwrap(),
            case["table"].as_str().unwrap()
        );
        let got = eval(inputs, &expr).unwrap();
        match case["expected"].as_f64() {
            Some(want) => assert_eq!(got, want, "{expr} with {case}"),
            None => assert!(got.is_nan(), "{expr} with {case}: {got}, want #N/A"),
        }
    }
}

#[test]
fn lookup_keys_vary_per_trial() {
    let m = from_yaml_str(
        "schema: 8ball/v0\nname: t\ninputs:\n  spreads:\n    - [0, 0.1]\n    - [1, 0.2]\n    - [2, 0.3]\nassumptions: { cover: { dist: { type: uniform, min: 0, max: 3 } } }\nformulas:\n  spread: VLOOKUP(cover, spreads, 2)\n  exact: VLOOKUP(cover, spreads, 2, FALSE)\n",
    )
    .unwrap();
    let p = Program::compile(&m).unwrap();
    let mut env: Vec<Val> = p
        .nodes
        .iter()
        .map(|n| match &n.def {
            Def::Const(v) => v.clone(),
            _ => Val::Const(f64::NAN),
        })
        .collect();
    env[p.index_of("cover").unwrap()] = Val::Trials(vec![-0.5, 0.0, 1.5, 2.0, 9.0]);
    let get = |name: &str, env: &[Val]| {
        let Def::Formula(e) = &p.nodes[p.index_of(name).unwrap()].def else {
            panic!()
        };
        p.eval(e, env, 5)
    };
    let Val::Trials(spread) = get("spread", &env) else {
        panic!()
    };
    assert!(spread[0].is_nan());
    assert_eq!(spread[1..], [0.1, 0.2, 0.3, 0.3]);
    let Val::Trials(exact) = get("exact", &env) else {
        panic!()
    };
    assert_eq!(
        exact.iter().map(|v| v.is_nan()).collect::<Vec<_>>(),
        [true, false, true, false, true]
    );
}

#[test]
fn lookup_misuse_is_a_compile_error() {
    let inputs = serde_json::json!({
        "sorted": [[0, 1, 2], [5, 6, 7]],
        "unsorted": [[3, 1], [1, 10]],
        "list": [1, 2],
        "x": 1,
    });
    let err = |expr: &str| eval(inputs.clone(), expr).unwrap_err();
    for (expr, want) in [
        (
            "VLOOKUP(x, unsorted, 2)",
            "first column of table 'unsorted' sorted ascending",
        ),
        ("VLOOKUP(x, unsorted, 2, TRUE)", "sorted ascending"),
        ("VLOOKUP(x, unsorted, 2, x)", "sorted ascending"),
        (
            "HLOOKUP(x, unsorted, 2)",
            "first row of table 'unsorted' sorted ascending",
        ),
        (
            "VLOOKUP(x, sorted, 4)",
            "column 4 is outside table 'sorted' (1 to 3)",
        ),
        ("VLOOKUP(x, sorted, 0)", "column 0 is outside"),
        (
            "HLOOKUP(x, sorted, 3)",
            "row 3 is outside table 'sorted' (1 to 2)",
        ),
        (
            "VLOOKUP(x, list, 1)",
            "2nd argument of VLOOKUP must name a table input",
        ),
        ("VLOOKUP(x, 5, 1)", "must name a table input"),
        ("sorted + 1", "'sorted' is a table"),
        ("SUM(sorted) + sorted", "'sorted' is a table"),
        ("VLOOKUP(sorted, sorted, 1)", "'sorted' is a table"),
        ("VLOOKUP(x, sorted)", "VLOOKUP takes 3 to 4 argument(s)"),
    ] {
        let got = err(expr);
        assert!(
            got.starts_with("E02") && got.contains(want),
            "{expr}: {got}"
        );
    }
    // Exact match does not need sorted keys.
    assert_eq!(
        eval(inputs.clone(), "VLOOKUP(1, unsorted, 2, FALSE)").unwrap(),
        10.0
    );
    assert_eq!(eval(inputs, "VLOOKUP(1, unsorted, 2, 0)").unwrap(), 10.0);
}

#[test]
fn every_function_name_parses_to_itself() {
    let p = Program::compile(
        &serde_json::from_value(serde_json::json!({
            "schema": "8ball/v0", "name": "t", "inputs": { "t": [[1, 2]] }
        }))
        .unwrap(),
    )
    .unwrap();
    for &f in Func::ALL {
        let args = match f {
            Func::Vlookup | Func::Hlookup => "1, t, 1".to_string(),
            Func::Sumif | Func::Countif | Func::Countifs => "t, 1".to_string(),
            Func::Sumifs | Func::Averageifs | Func::Minifs | Func::Maxifs => "t, t, 1".to_string(),
            Func::Text => "1, \"0\"".to_string(),
            _ => vec!["1"; f.arity().0].join(", "),
        };
        let expr = format!("{}({args})", f.name());
        // compile_expr wants a number: a text function is read through LEN.
        let text = eightball_formula::text::returns_text(f);
        let src = if text {
            format!("LEN({expr})")
        } else {
            expr.clone()
        };
        match p.compile_expr(&src) {
            Ok(Expr::Call(Func::Len, a)) if text => {
                assert!(matches!(a[0], Expr::Call(g, _) if g == f), "{expr}")
            }
            Ok(Expr::Call(g, _)) => assert_eq!(g, f, "{expr}"),
            other => panic!("{expr}: {other:?}"),
        }
    }
}

/// Every node's deterministic value, in evaluation order (no assumptions).
fn deterministic(p: &Program) -> Vec<Val> {
    let mut env = vec![Val::Const(f64::NAN); p.nodes.len()];
    for &i in &p.order {
        env[i] = match &p.nodes[i].def {
            Def::Const(v) => v.clone(),
            Def::Formula(e) => p.eval(e, &env, 1),
            _ => Val::Const(f64::NAN),
        };
    }
    env
}

/// The text value of `expr` as a formula over group `g`'s inputs; `None` for an error.
fn text_formula(g: &Value, expr: &str) -> Option<String> {
    let mut formulas = g["formulas"].clone();
    formulas["case"] = expr.into();
    let model = serde_json::json!({
        "schema": "8ball/v0", "name": "t", "inputs": g["inputs"], "formulas": formulas,
    });
    let p = Program::compile(&serde_json::from_value(model).unwrap())
        .unwrap_or_else(|e| panic!("{expr}: {e:?}"));
    match &deterministic(&p)[p.index_of("case").unwrap()] {
        Val::Text { cats, ids } if ids[0] != eightball_formula::text::TEXT_ERROR => {
            Some(cats[ids[0] as usize].clone())
        }
        Val::Text { .. } => None,
        other => panic!("{expr}: not text: {other:?}"),
    }
}

/// e28 groups: each expression over the group's inputs equals LibreOffice's recalculated value
/// (or Excel's documented one where the fixture says LibreOffice differs) to 1e-12; `null` is an
/// Excel error: NaN here, or ±inf for a division by zero.
#[test]
fn formula_groups_match_libreoffice() {
    let f = fixture();
    let groups = f["groups"].as_object().expect("groups (soffice needed)");
    let mut n = 0;
    for (name, g) in groups {
        let model = serde_json::json!({
            "schema": "8ball/v0", "name": name, "inputs": g["inputs"], "formulas": g["formulas"],
        });
        let p = Program::compile(&serde_json::from_value(model).unwrap())
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let env = deterministic(&p);
        for case in g["cases"].as_array().unwrap() {
            let expr = case["expr"].as_str().unwrap();
            if let Some(want) = case["expected"].as_str() {
                assert_eq!(
                    text_formula(g, expr).as_deref(),
                    Some(want),
                    "{name}: {expr}"
                );
                n += 1;
                continue;
            }
            let e = p
                .compile_expr(expr)
                .unwrap_or_else(|e| panic!("{expr}: {}", e.message));
            let got = match p.eval(&e, &env, 1) {
                Val::Const(v) => v,
                other => panic!("{expr}: {other:?}"),
            };
            match case["expected"].as_f64() {
                None => assert!(
                    !got.is_finite(),
                    "{name}: {expr} = {got}, expected an error"
                ),
                Some(want) => assert!(
                    rel_err(got, want) <= 1e-12 || (got - want).abs() <= 1e-12,
                    "{name}: {expr} = {got}, expected {want} ({})",
                    case["source"]
                ),
            }
            n += 1;
        }
    }
    assert!(n > 0);
    println!("{n} cases");
}
