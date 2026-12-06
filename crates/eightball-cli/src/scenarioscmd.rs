//! `8ball scenarios MODEL`: the base model and every scenario with common random numbers,
//! compared as `8ball compare` does, optionally written as a PDF and/or workbook.

use std::path::PathBuf;
use std::process::ExitCode;

use eightball_sim::{RunOptions, SimError};

use crate::run::{base_dir, print_sim_error};

#[derive(clap::Args)]
pub struct Args {
    file: PathBuf,
    /// Trials of every run (default: the model's).
    #[arg(long)]
    trials: Option<u64>,
    /// Seed shared by every run (default: the model's, else one drawn for all runs).
    #[arg(long)]
    seed: Option<u64>,
    #[arg(long, value_enum)]
    sampling: Option<crate::SamplingArg>,
    /// Set a decision variable in every run, e.g. `--decision price=550` (repeatable).
    #[arg(long = "decision", value_parser = crate::parse_kv)]
    decisions: Vec<(String, f64)>,
    /// Scenario report to write as a PDF: overrides, comparison and each run's outputs.
    #[arg(long)]
    pdf: Option<PathBuf>,
    /// Scenario report to write as an Excel workbook: overrides, comparison, statistics per run.
    #[arg(long)]
    xlsx: Option<PathBuf>,
}

pub fn cmd(args: Args, as_json: bool) -> ExitCode {
    let model = match eightball_crypt::load_model(&args.file) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    if model.scenarios.is_empty() {
        return print_sim_error(
            &SimError::Unsupported(format!(
                "{} has no `scenarios` section to compare",
                args.file.display()
            )),
            as_json,
        );
    }
    let opts = RunOptions {
        trials: args.trials,
        seed: args.seed,
        sampling: args.sampling.map(Into::into),
        decisions: args.decisions.into_iter().collect(),
        base_dir: base_dir(&args.file),
        ..Default::default()
    };
    let sc = match eightball_store::run_scenarios(&model, &opts) {
        Ok(sc) => sc,
        Err(e) => return print_sim_error(&e, as_json),
    };
    let today = eightball_report::today_utc();
    let mut files: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    if let Some(p) = args.pdf {
        files.push((p, eightball_report::render_scenarios_pdf(&sc, &today)));
    }
    if let Some(p) = args.xlsx {
        match eightball_report::render_scenarios_xlsx(&sc, &today) {
            Ok(bytes) => files.push((p, bytes)),
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        }
    }
    for (path, bytes) in &files {
        if let Err(e) = std::fs::write(path, bytes) {
            eprintln!("cannot write {}: {e}", path.display());
            return ExitCode::from(2);
        }
        // stdout stays JSON with --json.
        if as_json {
            eprintln!("wrote {}", path.display());
        }
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&sc).expect("json"));
        return ExitCode::SUCCESS;
    }
    println!(
        "{} · {} runs with common random numbers: seed {}, {} trials each",
        model.name,
        sc.scenarios.len(),
        sc.seed,
        sc.trials
    );
    for r in sc.scenarios.iter().skip(1) {
        println!(
            "\n{}{}",
            r.name,
            r.description
                .as_ref()
                .map(|d| format!(" — {d}"))
                .unwrap_or_default()
        );
        for o in &r.overrides {
            println!("  {o}");
        }
    }
    println!();
    crate::comparecmd::print(
        &sc.comparison,
        "treated as independent; conservative here, as the runs share random numbers",
    );
    for (path, _) in &files {
        println!("wrote {}", path.display());
    }
    ExitCode::SUCCESS
}
