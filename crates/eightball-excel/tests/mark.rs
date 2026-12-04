//! Marking uncertain cells (e15s07): marked inputs become assumptions under the user's name,
//! parameter cells come in as inputs, and every mistake is an error naming the cell.

use std::path::{Path, PathBuf};

use eightball_excel::{ImportError, ImportOptions, Uncertain, import};
use eightball_model::{Distribution, Param};

fn spike_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../specs/epics/e15-excel-model-import/spike/fixtures")
        .join(name)
}

fn marked(
    workbook: &str,
    specs: &[&str],
) -> Result<(eightball_model::Model, eightball_excel::ImportReport), ImportError> {
    let mut o = ImportOptions::default();
    o.uncertain = specs.iter().map(|s| s.parse().unwrap()).collect();
    import(&spike_fixture(workbook), &o)
}

fn error(workbook: &str, specs: &[&str]) -> String {
    marked(workbook, specs).unwrap_err().to_string()
}

#[test]
fn a_marked_input_takes_the_users_name_everywhere() {
    let (model, report) = marked(
        "futura-apartments.xlsx",
        &["Model!C7=opex:{type: normal, mean: 15000, sd: 1000}"],
    )
    .unwrap();
    assert!(!model.inputs.contains_key("operating_costs_per_month"));
    assert!(!model.inputs.contains_key("opex"));
    let a = &model.assumptions["opex"];
    assert_eq!(
        a.dist,
        Some(Distribution::Normal {
            mean: Param::Number(15000.0),
            sd: Param::Number(1000.0)
        })
    );
    assert_eq!(model.formulas["profit_or_loss_per_month"], "revenue - opex");
    assert_eq!(model.grid.unwrap().cells["C7"], "opex");
    assert_eq!(report.names["Model!C7"], "opex");
}

#[test]
fn a_parameter_cell_comes_in_as_an_input() {
    // C9 (patients tested) is read by no formula; C4 (development costs) is.
    let (model, report) = marked(
        "vision-research.xlsx",
        &[
            "Model!C10=patients_cured:{type: binomial, p: 0.25, trials: C9}",
            "Model!C5=testing_costs:{type: uniform, min: 3, max: Model!C4}",
        ],
    )
    .unwrap();
    let tested = &report.names["Model!C9"];
    assert_eq!(tested, "patients_tested");
    assert_eq!(
        model.inputs[tested.as_str()],
        eightball_model::InputValue::Number(100.0)
    );
    assert_eq!(model.grid.as_ref().unwrap().cells["C9"], *tested);
    assert_eq!(
        model.assumptions["patients_cured"].dist,
        Some(Distribution::Binomial {
            p: Param::Number(0.25),
            trials: Param::Expr(tested.clone())
        })
    );
    let dev = &report.names["Model!C4"];
    assert_eq!(
        model.assumptions["testing_costs"].dist,
        Some(Distribution::Uniform {
            min: Param::Number(3.0),
            max: Param::Expr(dev.clone())
        })
    );
}

#[test]
fn mistakes_are_errors_naming_the_cell() {
    let futura = "futura-apartments.xlsx";
    let normal = "{type: normal, mean: 1, sd: 1}";
    let e = error(futura, &[&format!("Model!C6=x:{normal}")]);
    assert!(e.contains("Model!C6") && e.contains("formula cell"), "{e}");
    let e = error(futura, &[&format!("Model!C8=x:{normal}")]);
    assert!(e.contains("no imported formula reads Model!C8"), "{e}");
    let e = error(futura, &[&format!("Model!C7=revenue:{normal}")]);
    assert!(
        e.contains("'revenue' is already the node of Model!C6"),
        "{e}"
    );
    let e = error(
        futura,
        &[
            &format!("Model!C7=x:{normal}"),
            &format!("Model!C5=X:{normal}"),
        ],
    );
    assert!(e.contains("Model!C5") && e.contains("given twice"), "{e}");
    let e = error(futura, &[&format!("Model!C7=2x:{normal}")]);
    assert!(e.contains("not a valid name"), "{e}");
    let e = error(futura, &[&format!("Other!C7=x:{normal}")]);
    assert!(e.contains("no sheet named 'Other'"), "{e}");
    let e = error(futura, &["Model!C7=x:{type: normal, mean: 1, sd: -1}"]);
    assert!(e.contains("Model!C7") && e.contains("sd"), "{e}");
    let e = error(futura, &["Model!C7=x:{type: normal, mean: nope, sd: 1}"]);
    assert!(e.contains("Model!C7") && e.contains("nope"), "{e}");
    // A parameter naming a text cell: that cell cannot be imported.
    let e = error(futura, &["Model!C7=x:{type: normal, mean: B4, sd: 1}"]);
    assert!(
        e.contains("mean: Model!B4 is not imported (text not yet supported)"),
        "{e}"
    );
    // Only cells the outputs' formulas read can be marked.
    let mut o = ImportOptions::default();
    o.outputs = vec!["Model!C6".parse().unwrap()];
    o.uncertain = vec![format!("Model!C7=x:{normal}").parse().unwrap()];
    let e = import(&spike_fixture(futura), &o).unwrap_err().to_string();
    assert!(e.contains("no imported formula reads Model!C7"), "{e}");
}

#[test]
fn uncertain_cells_parse_inline_and_as_a_list() {
    let u: Uncertain = "'Model'!C7 = opex : {type: normal, mean: 15000, sd: 1000}"
        .parse()
        .unwrap();
    assert_eq!(u.cell.to_string(), "Model!C7");
    assert_eq!(u.name, "opex");
    for bad in [
        "Model!C7",
        "Model!C7=opex",
        "Model!C7=opex:{type: normal, mean: 1}",
        "Model!C7=opex:{type: norml, mean: 1, sd: 1}",
        "C7=opex:{type: normal, mean: 1, sd: 1}",
    ] {
        assert!(bad.parse::<Uncertain>().is_err(), "{bad}");
    }

    let yaml = "- cell: Model!C19\n  name: market_penetration\n  dist: { type: normal, mean: 0.08, sd: 0.02 }\n  truncate: { min: 0.05 }\n";
    let json = r#"[{"cell": "Model!C19", "name": "market_penetration",
        "dist": {"type": "normal", "mean": 0.08, "sd": 0.02}, "truncate": {"min": 0.05}}]"#;
    let list = Uncertain::parse_list(yaml).unwrap();
    assert_eq!(list, Uncertain::parse_list(json).unwrap());
    assert_eq!(list[0].truncate.as_ref().unwrap().min, Some(0.05));
    let e = Uncertain::parse_list("- cell: Model!C19\n  nam: x\n").unwrap_err();
    assert!(
        e.to_string().contains("invalid list of uncertain cells"),
        "{e}"
    );
}
