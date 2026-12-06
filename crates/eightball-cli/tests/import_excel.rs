//! `8ball import-excel` (e15s06, e15s07): the rebuilt Crystal Ball tutorials, marked with their
//! templates' uncertain cells, reproduce the templates' results; files, overwrite protection,
//! errors and the --json shape.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_8ball"))
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A fresh directory holding a copy of `workbook` (from the spike fixtures or the importer's
/// test fixtures); returns the copy's path.
fn workbook(test: &str, workbook: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("8ball-import-excel-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let source = [
        "specs/epics/e15-excel-model-import/spike/fixtures",
        "crates/eightball-excel/tests/fixtures",
    ]
    .iter()
    .map(|d| root().join(d).join(workbook))
    .find(|p| p.exists())
    .unwrap();
    let copy = dir.join(workbook);
    std::fs::copy(source, &copy).unwrap();
    copy
}

fn import(args: &[&str]) -> Output {
    bin().arg("import-excel").args(args).output().unwrap()
}

fn ok(out: &Output) -> String {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    assert_eq!(out.status.code(), Some(2));
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// `outputs_sha256` of `8ball run --seed 1 --json`, in output order.
fn shas(model: &Path) -> Vec<Value> {
    let out = bin()
        .args(["--json", "run", "--seed", "1"])
        .arg(model)
        .output()
        .unwrap();
    let v: Value = serde_json::from_str(&ok(&out)).unwrap();
    let outputs: Vec<String> = v["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["name"].as_str().unwrap().to_string())
        .collect();
    outputs
        .iter()
        .map(|o| v["receipt"]["outputs_sha256"][o].clone())
        .collect()
}

#[test]
fn futura_marked_inline_reproduces_the_template() {
    let wb = workbook("futura", "futura-apartments.xlsx");
    let text = ok(&import(&[
        wb.to_str().unwrap(),
        "--uncertain",
        "Model!C5=units_rented:{type: uniform_discrete, min: 30, max: 40}",
        "--uncertain",
        "Model!C7=operating_costs:{type: normal, mean: 15000, sd: 1000}",
    ]));
    assert!(
        text.contains("2 formula cells: 2 converted, 0 approximated"),
        "{text}"
    );
    assert!(text.contains("Run the model: 8ball run"), "{text}");
    // Written next to the workbook: the model and its report.
    let model = wb.with_file_name("futura-apartments.8ball.yaml");
    let report: Value = serde_json::from_str(
        &std::fs::read_to_string(wb.with_file_name("futura-apartments.import.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(report["names"]["Model!C7"], "operating_costs");
    assert_eq!(
        shas(&model),
        shas(&root().join("templates/futura-apartments.8ball.yaml"))
    );
}

#[test]
fn vision_research_marked_from_a_file_reproduces_the_template() {
    let wb = workbook("vision", "vision-research.xlsx");
    let marks = wb.with_file_name("uncertain.yaml");
    // patients_tested (C9) is read by no formula: the binomial's `trials` pulls it in.
    std::fs::write(
        &marks,
        "- { cell: Model!C5, name: testing_costs, dist: { type: uniform, min: 3, max: 5 } }
- { cell: Model!C6, name: marketing_costs, dist: { type: triangular, min: 12, mode: 16, max: 18 } }
- { cell: Model!C10, name: patients_cured, dist: { type: binomial, p: 0.25, trials: C9 } }
- cell: Model!C15
  name: growth_rate
  dist:
    type: custom
    entries:
      - { min: 0.0, max: 0.05, weight: 0.75 }
      - { min: -0.15, max: -0.05, weight: 0.25 }
- cell: Model!C19
  name: market_penetration
  dist: { type: normal, mean: 0.08, sd: 0.02 }
  truncate: { min: 0.05 }
",
    )
    .unwrap();
    let model = wb.with_file_name("vision.8ball.yaml");
    ok(&import(&[
        wb.to_str().unwrap(),
        "--output",
        "Model!C21",
        "--output",
        "Model!C23",
        "--mark",
        marks.to_str().unwrap(),
        "-o",
        model.to_str().unwrap(),
    ]));
    assert!(wb.with_file_name("vision.import.json").exists());
    assert_eq!(
        shas(&model),
        shas(&root().join("templates/vision-research.8ball.yaml"))
    );
}

#[test]
fn existing_files_are_kept_without_force() {
    let wb = workbook("force", "futura-apartments.xlsx");
    let wb = wb.to_str().unwrap();
    let model = Path::new(wb).with_file_name("futura-apartments.8ball.yaml");
    let report = Path::new(wb).with_file_name("futura-apartments.import.json");
    ok(&import(&[wb]));
    std::fs::write(&model, "kept").unwrap();
    let e = stderr(&import(&[wb]));
    assert!(e.contains("already exists; use --force"), "{e}");
    assert_eq!(std::fs::read_to_string(&model).unwrap(), "kept");
    // The report alone blocks too.
    std::fs::remove_file(&model).unwrap();
    assert!(stderr(&import(&[wb])).contains("futura-apartments.import.json"));
    assert!(!model.exists());
    ok(&import(&[wb, "--force"]));
    assert!(
        std::fs::read_to_string(&model)
            .unwrap()
            .contains("profit_or_loss_per_month")
    );
    assert!(report.exists());
}

#[test]
fn bad_options_are_clear_errors() {
    let wb = workbook("errors", "futura-apartments.xlsx");
    let wb = wb.to_str().unwrap();
    let cases: &[(&[&str], &str)] = &[
        (&["--output", "C9"], "invalid cell 'C9' (expected Sheet!A1)"),
        (&["--output", "Nope!C9"], "no sheet named 'Nope'"),
        (
            &["--uncertain", "Model!C7=costs:{type: normal, mean: 1}"],
            "missing field `sd`",
        ),
        (
            &[
                "--uncertain",
                "Model!C7=costs:{type: normal, mean: 1, sd: -1}",
            ],
            "cannot mark Model!C7 uncertain",
        ),
        (
            &[
                "--uncertain",
                "Model!C6=costs:{type: normal, mean: 1, sd: 1}",
            ],
            "it is a formula cell",
        ),
        (&["--mark", "missing.yaml"], "cannot read missing.yaml"),
    ];
    for (args, message) in cases {
        let mut all = vec![wb];
        all.extend_from_slice(args);
        let e = stderr(&import(&all));
        assert!(e.contains(message), "{args:?}: {e}");
    }
    assert!(
        !Path::new(wb)
            .with_file_name("futura-apartments.8ball.yaml")
            .exists()
    );
    let e = stderr(&import(&["missing.xlsx"]));
    assert!(e.contains("cannot read missing.xlsx"), "{e}");
}

#[test]
fn json_prints_the_paths_and_the_report_and_refused_cells_are_no_error() {
    let wb = workbook("json", "refused.xlsx");
    let out = bin()
        .args(["--json", "import-excel"])
        .arg(&wb)
        .output()
        .unwrap();
    let v: Value = serde_json::from_str(&ok(&out)).unwrap();
    assert_eq!(
        v["model_path"].as_str().unwrap(),
        wb.with_file_name("refused.8ball.yaml").to_str().unwrap()
    );
    assert_eq!(
        v["report_path"].as_str().unwrap(),
        wb.with_file_name("refused.import.json").to_str().unwrap()
    );
    let written: Value = serde_json::from_str(
        &std::fs::read_to_string(wb.with_file_name("refused.import.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(v["report"], written);
    assert!(v["report"]["summary"]["refused"].as_u64().unwrap() > 0);
    assert_eq!(v["report"]["cells"][0]["status"], "refused");

    // Without --json: refused cells grouped by reason.
    let out = import(&[wb.to_str().unwrap(), "--force"]);
    let text = ok(&out);
    assert!(text.contains("Refused cells, by reason:"), "{text}");
    assert!(text.contains("  circular reference (3 cells)"), "{text}");
    assert!(text.contains("    Model!B8  =B9+1"), "{text}");
}

#[test]
fn ref_as_missing_flag_imports_ref_as_nan() {
    let book = workbook("ref-as-missing", "refused_raw.xlsx");
    let book = book.to_str().unwrap();
    let reason = |extra: &[&str]| -> String {
        let out: Value = serde_json::from_str(&ok(&bin()
            .args(["--json", "import-excel", book, "--force"])
            .args(extra)
            .output()
            .unwrap()))
        .unwrap();
        let cells = out["report"]["cells"].as_array().unwrap();
        let b5 = cells.iter().find(|c| c["cell"] == "Model!B5").unwrap();
        format!("{} {}", b5["status"], b5["reason"])
    };
    assert_eq!(
        reason(&[]),
        r##""refused" "#REF! (reference to deleted cells)""##
    );
    assert_eq!(
        reason(&["--ref-as-missing"]),
        r##""approximated" "#REF! treated as missing""##
    );
}

#[test]
fn iterate_flag_imports_circular_references() {
    let book = workbook("iterate", "cycles.xlsx");
    let book = book.to_str().unwrap();
    // Without --iterate the cycle is refused (but the import still succeeds).
    let out: Value = serde_json::from_str(&ok(&bin()
        .args(["--json", "import-excel", book])
        .output()
        .unwrap()))
    .unwrap();
    let refused = |v: &Value| {
        v["report"]["cells"].as_array().unwrap().iter().any(|c| {
            c["status"] == "refused" && c["reason"].as_str().unwrap_or("").contains("circular")
        })
    };
    assert!(refused(&out), "{out}");
    let model = PathBuf::from(out["model_path"].as_str().unwrap());
    let text = std::fs::read_to_string(&model).unwrap();
    assert!(!text.contains("iteration"), "{text}");
    // With --iterate the cycle converts and the model carries the iteration settings.
    let out: Value = serde_json::from_str(&ok(&bin()
        .args(["--json", "import-excel", book, "--iterate", "--force"])
        .output()
        .unwrap()))
    .unwrap();
    assert!(!refused(&out), "{out}");
    let text = std::fs::read_to_string(&model).unwrap();
    assert!(text.contains("iteration"), "{text}");
    ok(&bin()
        .args(["run", "--seed", "1"])
        .arg(&model)
        .output()
        .unwrap());
}
