//! `8ball import-excel`: turn a spreadsheet model into an 8ball model plus a conversion report.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use eightball_excel::{
    CellRef, ImportOptions, ImportReport, Reason, Status, Uncertain, import, report_path,
};
use eightball_model::{InputValue, Model, io};

/// Refused cells printed per reason before pointing at the report.
const SHOWN_PER_REASON: usize = 5;

#[derive(clap::Args)]
#[command(
    after_help = "The model is written next to the workbook (WORKBOOK stem + .8ball.yaml) unless -o
is given; the report goes next to the model as <model stem>.import.json and lists every cell
that is not converted exactly, with its formula and reason, plus the cell → node map. Refused
cells are not an error: the exit status is non-zero only for unreadable files or bad options.
Circular references are refused unless --iterate is given; then they are solved per trial by
iteration (the workbook's iteration count and max change, Excel's 100 and 0.001 by default)
and reported as approximated. `#REF!` (a reference to deleted cells) is refused unless
--ref-as-missing is given; then it is a missing value (NaN), reported approximated, which
matters only where it is read (often an IF branch the workbook never takes).

A distribution parameter may name another cell (`mean: Model!B4`, or `mean: B4` on the
marked cell's sheet); that cell is imported as an input. The name you give is the
assumption's node name, which also keys its sampling stream.

--mark FILE is a YAML or JSON list:
  - cell: Model!C7
    name: operating_costs
    dist: { type: normal, mean: 15000, sd: 1000 }
    truncate: { min: 0 }        # optional; only --mark can truncate

Examples:
  8ball import-excel futura.xlsx
  8ball import-excel futura.xlsx --output 'Model!C9' -o futura.8ball.yaml
  8ball import-excel futura.xlsx --force \\
    --uncertain 'Model!C5=units_rented:{type: uniform_discrete, min: 30, max: 40}' \\
    --uncertain 'Model!C7=operating_costs:{type: normal, mean: 15000, sd: 1000}'
  8ball import-excel vision.xlsx --mark uncertain.yaml --force
  8ball import-excel valuation.xlsx --iterate   # solve circular references (interest <-> debt)"
)]
pub struct Args {
    /// Workbook: .xlsx, .xlsm, .xls or .ods.
    workbook: PathBuf,
    /// Output cell, e.g. `Model!C9` (repeatable). Default: every formula cell on the sheet that
    /// no other formula reads.
    #[arg(long = "output", value_name = "SHEET!A1")]
    outputs: Vec<CellRef>,
    /// Sheet whose unread formula cells are the default outputs (default: the first sheet).
    #[arg(long)]
    sheet: Option<String>,
    /// Import a constant cell as an assumption: `SHEET!A1=name:{distribution in YAML}`
    /// (repeatable), e.g. `Model!C7=operating_costs:{type: normal, mean: 15000, sd: 1000}`.
    #[arg(long = "uncertain", value_name = "SHEET!A1=NAME:DIST")]
    uncertain: Vec<Uncertain>,
    /// YAML or JSON list of uncertain cells `{cell, name, dist, truncate}` (see below).
    #[arg(long, value_name = "FILE")]
    mark: Option<PathBuf>,
    /// Model file to write (default: next to the workbook, `<workbook stem>.8ball.yaml`).
    #[arg(short = 'o', long = "out", value_name = "MODEL")]
    out: Option<PathBuf>,
    /// Import circular references as formulas solved by iteration, with the workbook's
    /// iteration settings (`settings.iteration`); without it, cycles are refused.
    #[arg(long)]
    iterate: bool,
    /// Import `#REF!` (a deleted reference, as a literal or a lookup table) as a missing value
    /// (NaN), reported approximated, instead of refusing the cell and its dependents.
    #[arg(long)]
    ref_as_missing: bool,
    /// Overwrite the model and report files if they exist.
    #[arg(long)]
    force: bool,
}

pub fn cmd(a: Args, as_json: bool) -> ExitCode {
    match run(a, as_json) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn run(a: Args, as_json: bool) -> Result<(), String> {
    let mut options = ImportOptions::default();
    options.outputs = a.outputs;
    options.sheet = a.sheet;
    options.uncertain = a.uncertain;
    options.iterate = a.iterate;
    options.ref_as_missing = a.ref_as_missing;
    if let Some(f) = &a.mark {
        let text =
            std::fs::read_to_string(f).map_err(|e| format!("cannot read {}: {e}", f.display()))?;
        let list = Uncertain::parse_list(&text).map_err(|e| format!("{}: {e}", f.display()))?;
        options.uncertain.extend(list);
    }
    let model_path = a.out.unwrap_or_else(|| {
        let stem = a.workbook.file_stem().unwrap_or_default().to_string_lossy();
        a.workbook.with_file_name(format!("{stem}.8ball.yaml"))
    });
    let report_path = report_path(&model_path);
    for p in [&model_path, &report_path] {
        if p.exists() && !a.force {
            return Err(format!(
                "{} already exists; use --force to overwrite it",
                p.display()
            ));
        }
    }

    let (model, report) = import(&a.workbook, &options).map_err(|e| e.to_string())?;
    let mut text = io::to_string(&model, io::Format::from_path(&model_path));
    if !text.ends_with('\n') {
        text.push('\n');
    }
    eightball_crypt::write(&model_path, text)
        .map_err(|e| format!("cannot write {}: {e}", model_path.display()))?;
    let json = serde_json::to_string_pretty(&report).expect("report serializes") + "\n";
    std::fs::write(&report_path, json)
        .map_err(|e| format!("cannot write {}: {e}", report_path.display()))?;

    if as_json {
        let out = serde_json::json!({
            "model_path": model_path,
            "report_path": report_path,
            "report": report,
        });
        println!("{}", serde_json::to_string_pretty(&out).expect("json"));
    } else {
        print_summary(&model, &report, &model_path, &report_path);
    }
    Ok(())
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn print_summary(model: &Model, report: &ImportReport, model_path: &Path, report_path: &Path) {
    let s = &report.summary;
    println!("Imported {} → {}", report.workbook, model_path.display());
    println!(
        "  {}: {} converted, {} approximated, {} folded, {} presentation, {} refused, {} not imported",
        plural(s.formula_cells, "formula cell"),
        s.converted,
        s.approximated,
        s.folded,
        s.presentation,
        s.refused,
        s.not_imported
    );
    println!(
        "  model: {}, {}, {}, {}",
        plural(model.inputs.len(), "input"),
        plural(model.assumptions.len(), "assumption"),
        plural(model.formulas.len(), "formula"),
        plural(model.outputs.len(), "output")
    );
    println!("  report: {}", report_path.display());

    // Refused cells grouped by reason; "depends on refused cell X" is one group.
    let mut groups: Vec<(String, Vec<&eightball_excel::ReportEntry>)> = Vec::new();
    for e in report.cells.iter().filter(|e| e.status == Status::Refused) {
        let reason = match &e.reason {
            Reason::DependsOnRefused(_) => "depends on a refused cell".to_string(),
            r => r.to_string(),
        };
        match groups.iter_mut().find(|(r, _)| *r == reason) {
            Some((_, cells)) => cells.push(e),
            None => groups.push((reason, vec![e])),
        }
    }
    if !groups.is_empty() {
        println!("\nRefused cells, by reason:");
        for (reason, cells) in &groups {
            println!("  {reason} ({})", plural(cells.len(), "cell"));
            for e in cells.iter().take(SHOWN_PER_REASON) {
                let formula = e.formula.as_deref().unwrap_or("(constant)");
                match &e.reason {
                    Reason::DependsOnRefused(p) => println!("    {}  {formula}  (on {p})", e.cell),
                    _ => println!("    {}  {formula}", e.cell),
                }
            }
            if cells.len() > SHOWN_PER_REASON {
                println!(
                    "    … and {} more (all are in {})",
                    cells.len() - SHOWN_PER_REASON,
                    report_path.display()
                );
            }
        }
    }

    println!("\nNext steps:");
    if model.assumptions.is_empty() {
        println!(
            "  Mark uncertain inputs and re-import with --force (--uncertain is repeatable; --mark FILE reads a list)"
        );
        let example = report
            .names
            .iter()
            .find_map(|(cell, node)| match model.inputs.get(node) {
                Some(InputValue::Number(v)) => Some((cell, node, *v)),
                _ => None,
            });
        if let Some((cell, node, v)) = example {
            let sd = if v == 0.0 { 1.0 } else { v.abs() / 10.0 };
            println!("    e.g. --uncertain '{cell}={node}:{{type: normal, mean: {v}, sd: {sd}}}'");
        }
    }
    println!("  Run the model: 8ball run {}", model_path.display());
}
