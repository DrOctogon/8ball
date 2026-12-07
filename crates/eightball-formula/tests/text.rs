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
