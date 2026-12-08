//! e34 text values: typing (E028, E023) and per-trial text.

use eightball_formula::text::TEXT_ERROR;
use eightball_formula::{Def, Program, Val};
use eightball_model::io::from_yaml_str;

fn compile(formulas: &str) -> Result<Program, Vec<String>> {
    let yaml = format!(
        "schema: 8ball/v0\nname: t\ninputs: {{ label: North, n: 3, ks: [1, 2] }}\nformulas:\n{formulas}"
    );
    Program::compile(&from_yaml_str(&yaml).unwrap())
        .map_err(|e| e.iter().map(|d| format!("{} {}", d.code, d.path)).collect())
}

fn error(formula: &str) -> String {
    let e = compile(&format!("  f: {formula}\n")).unwrap_err();
    assert_eq!(e.len(), 1, "{formula}: {e:?}");
    e[0].clone()
}

#[test]
fn mixed_types_are_e028() {
    for f in [
        "label + 1",
        "IF(n > 1, label, 0)",
        "IFERROR(label, 0)",
        "CHOOSE(1, \"a\", 2)",
        "label = 1",
        "label < \"b\"",
        "SQRT(LEFT(label, 2))",
        "SUM(label, 1)",
    ] {
        assert_eq!(error(f), "E028 formulas.f", "{f}");
    }
    // Through a text formula.
    let e = compile("  t: label & \"!\"\n  f: t * 2\n").unwrap_err();
    assert_eq!(e, vec!["E028 formulas.f".to_string()]);
}

#[test]
fn unsupported_text_formats_are_e023() {
    assert_eq!(error("TEXT(n, \"yyyy-mm-dd\")"), "E023 formulas.f");
    assert_eq!(error("TEXT(n, label)"), "E023 formulas.f");
    assert!(compile("  f: TEXT(n, \"#,##0.00\")\n").is_ok());
}

#[test]
fn text_cannot_be_an_assumption_parameter() {
    let yaml = "schema: 8ball/v0\nname: t\ninputs: { label: North }\nassumptions:\n  x: { dist: { type: normal, mean: LEN(label) & \"\", sd: 1 } }\n";
    let e = Program::compile(&from_yaml_str(yaml).unwrap()).unwrap_err();
    assert!(e.iter().any(|d| d.code == "E028"), "{e:?}");
}

#[test]
fn text_per_period_is_e028() {
    let yaml =
        "schema: 8ball/v0\nname: t\ntimeline: { periods: 3 }\nformulas:\n  f: PERIOD() & \"\"\n";
    let e = Program::compile(&from_yaml_str(yaml).unwrap()).unwrap_err();
    assert!(
        e.iter().any(|d| d.code == "E028" && d.path == "formulas.f"),
        "{e:?}"
    );
}

/// Per trial: text ids into the value's own categories, errors as TEXT_ERROR, comparisons and
/// LEN as numbers.
#[test]
fn per_trial_text_values() {
    let p = compile(
        "  t: IF(MID(label, k, 1) = \"o\", \"vowel\", MID(label, k, 1))\n  len: LEN(MID(label, k, 2))\n  k: 1\n",
    )
    .unwrap();
    let ks = [1.0, 2.0, 0.0, 5.0, 2.0];
    let mut env = vec![Val::Const(f64::NAN); p.nodes.len()];
    for &i in &p.order {
        env[i] = if p.nodes[i].name == "k" {
            Val::Trials(ks.to_vec())
        } else {
            match &p.nodes[i].def {
                Def::Const(v) => v.clone(),
                Def::Formula(e) => p.eval(e, &env, ks.len()),
                _ => Val::Const(f64::NAN),
            }
        };
    }
    let Val::Text { cats, ids } = &env[p.index_of("t").unwrap()] else {
        panic!("not text")
    };
    let got: Vec<Option<&str>> = ids
        .iter()
        .map(|&id| (id != TEXT_ERROR).then(|| cats[id as usize].as_str()))
        .collect();
    assert_eq!(
        got,
        [Some("N"), Some("vowel"), None, Some("h"), Some("vowel")]
    );
    assert_eq!(cats.len(), 3, "one category per distinct value: {cats:?}");
    let len = env[p.index_of("len").unwrap()].to_trials(ks.len());
    assert_eq!(&len[..2], [2.0, 2.0]);
    assert!(len[2].is_nan());
    assert_eq!(len[3], 1.0);
}

/// e34s05: `{ text: … }` table cells returned by INDEX/VLOOKUP/HLOOKUP and matched by text keys.
#[test]
fn text_table_cells_in_lookups() {
    let yaml = "schema: 8ball/v0\nname: t\ninputs:\n  key: b\n  bands:\n    - [0, { text: Small }]\n    - [100, { text: Large }]\n  names: [[{ text: a }, { text: B }, { text: c }]]\nformulas:\n  k: 1\n  band: VLOOKUP(k, bands, 2)\n  first: INDEX(names, 1, k)\n  at: MATCH(key, names, 0)\n  row: HLOOKUP(\"B\", names, 1, FALSE)\n  limit: VLOOKUP(\"large\", bands, 1, FALSE)\n";
    let p = Program::compile(&from_yaml_str(yaml).unwrap()).unwrap();
    let ks = [50.0, 150.0, -1.0, 2.0];
    let mut env = vec![Val::Const(f64::NAN); p.nodes.len()];
    for &i in &p.order {
        env[i] = if p.nodes[i].name == "k" {
            Val::Trials(ks.to_vec())
        } else {
            match &p.nodes[i].def {
                Def::Const(v) => v.clone(),
                Def::Formula(e) => p.eval(e, &env, ks.len()),
                _ => Val::Const(f64::NAN),
            }
        };
    }
    let text = |name: &str| -> Vec<Option<String>> {
        let Val::Text { cats, ids } = &env[p.index_of(name).unwrap()] else {
            panic!("{name} is not text")
        };
        let ids = if ids.len() == 1 {
            vec![ids[0]; ks.len()]
        } else {
            ids.clone()
        };
        ids.iter()
            .map(|&id| (id != TEXT_ERROR).then(|| cats[id as usize].clone()))
            .collect()
    };
    let s = |v: &str| Some(v.to_string());
    assert_eq!(text("band"), [s("Small"), s("Large"), None, s("Small")]);
    assert_eq!(text("first"), [None, None, None, s("B")]);
    assert_eq!(text("row"), [s("B"), s("B"), s("B"), s("B")]);
    assert_eq!(env[p.index_of("at").unwrap()].at(0), 2.0);
    // The key column holds numbers: a text key finds nothing (#N/A).
    assert!(env[p.index_of("limit").unwrap()].at(0).is_nan());

    for (f, code) in [
        ("MATCH(key, names, 1)", "E028"), // approximate match on a text key
        ("VLOOKUP(\"x\", bands, 2)", "E028"), // approximate by default
        ("INDEX(bands, 1, k)", "E028"),   // numbers and text returnable
        ("VLOOKUP(1, bands, 2) + 1", "E028"), // text in arithmetic
    ] {
        let y = yaml.replace("  k: 1\n", &format!("  k: 1\n  f: {f}\n"));
        let e = Program::compile(&from_yaml_str(&y).unwrap()).unwrap_err();
        assert!(
            e.iter().any(|d| d.code == code && d.path == "formulas.f"),
            "{f}: {e:?}"
        );
    }
}

/// e34s05: `IF(x = "-", 0, VALUE(x))` per trial: the unselected branch's VALUE("-") error does
/// not reach the trials where the guard picks 0; an error in x (an error condition, which IF
/// takes as false) reaches VALUE(x) when it is the last branch, as the Excel import writes it.
#[test]
fn a_guarded_value_error_stays_in_its_branch() {
    let p = compile(
        "  t: LEFT(label, 1)\n  f: IF(t = \"-\", 0, VALUE(t))\n  g: IF(\"-\" = t, 0, VALUE(t) + 1)\n",
    )
    .unwrap();
    let cats = std::sync::Arc::new(vec!["-".to_string(), "12".to_string()]);
    let ids = vec![0, 1, 0, TEXT_ERROR, 1];
    let mut env = vec![Val::Const(f64::NAN); p.nodes.len()];
    for &i in &p.order {
        env[i] = if p.nodes[i].name == "t" {
            Val::Text {
                cats: cats.clone(),
                ids: ids.clone(),
            }
        } else {
            match &p.nodes[i].def {
                Def::Const(v) => v.clone(),
                Def::Formula(e) => p.eval(e, &env, ids.len()),
                _ => Val::Const(f64::NAN),
            }
        };
    }
    let f = env[p.index_of("f").unwrap()].to_trials(ids.len());
    assert_eq!(f[..3], [0.0, 12.0, 0.0]);
    assert!(f[3].is_nan());
    assert_eq!(f[4], 12.0);
    let g = env[p.index_of("g").unwrap()].to_trials(ids.len());
    assert_eq!(g[..3], [0.0, 13.0, 0.0]);
    assert!(g[3].is_nan());
}
