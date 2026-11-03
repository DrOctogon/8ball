//! ABC/XYZ classification of items in a long-format demand file.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use eightball_forecast::classify::{Cutoffs, abc_xyz};

#[derive(clap::Args)]
pub struct Args {
    /// Long-format data file (CSV/TSV, Excel/ODS, JSON, Parquet, SQLite).
    file: PathBuf,
    /// Item identifier column.
    #[arg(long)]
    id: String,
    /// Quantity or value column (default: the first numeric column).
    #[arg(long)]
    value: Option<String>,
    /// Time column (default: detected).
    #[arg(long)]
    time: Option<String>,
    /// Sheet or SQLite table/query.
    #[arg(long)]
    sheet: Option<String>,
    /// Cumulative-share cut-offs for A and B.
    #[arg(long, default_value_t = 0.8)]
    a: f64,
    #[arg(long, default_value_t = 0.95)]
    b: f64,
    /// Coefficient-of-variation cut-offs for X and Y.
    #[arg(long, default_value_t = 0.5)]
    x: f64,
    #[arg(long, default_value_t = 1.0)]
    y: f64,
    /// Write the classes as CSV.
    #[arg(long)]
    out: Option<PathBuf>,
}

pub fn cmd(a: Args, as_json: bool) -> ExitCode {
    let run = || -> Result<_, String> {
        let table = eightball_data::load(&a.file, a.sheet.as_deref()).map_err(|e| e.to_string())?;
        let panel = eightball_data::panel(&table, &a.id, a.time.as_deref(), a.value.as_deref())
            .map_err(|e| e.to_string())?;
        let items: Vec<(String, Vec<Option<f64>>)> =
            panel.into_iter().map(|s| (s.name, s.values)).collect();
        abc_xyz(
            &items,
            Cutoffs {
                a: a.a,
                b: a.b,
                x: a.x,
                y: a.y,
            },
        )
    };
    let rows = match run() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if let Some(out) = &a.out {
        let mut csv =
            String::from("id,abc,xyz,total,share,cumulative_share,mean,cv,demand_class\n");
        for r in &rows {
            if r.id.starts_with(['=', '+', '-', '@']) {
                eprintln!(
                    "error: item id {:?} looks like a spreadsheet formula; use --json",
                    r.id
                );
                return ExitCode::from(2);
            }
            let class = r
                .demand
                .as_ref()
                .map(|d| format!("{:?}", d.class).to_lowercase())
                .unwrap_or_default();
            let id = if r.id.contains([',', '"', '\n']) {
                format!("\"{}\"", r.id.replace('"', "\"\""))
            } else {
                r.id.clone()
            };
            let _ = writeln!(
                csv,
                "{id},{},{},{},{},{},{},{},{class}",
                r.abc, r.xyz, r.total, r.share, r.cumulative_share, r.mean, r.cv
            );
        }
        if let Err(e) = std::fs::write(out, csv) {
            eprintln!("error: cannot write {}: {e}", out.display());
            return ExitCode::from(2);
        }
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&rows).expect("json"));
        return ExitCode::SUCCESS;
    }
    println!(
        "  {:<24}{:>4}{:>4}{:>14}{:>8}{:>8}{:>8}  demand",
        "item", "ABC", "XYZ", "total", "share", "cum", "CV"
    );
    for r in &rows {
        let class = r
            .demand
            .as_ref()
            .map(|d| format!("{:?}", d.class).to_lowercase())
            .unwrap_or_default();
        println!(
            "  {:<24}{:>4}{:>4}{:>14.2}{:>7.1}%{:>7.1}%{:>8.2}  {class}",
            r.id,
            r.abc,
            r.xyz,
            r.total,
            100.0 * r.share,
            100.0 * r.cumulative_share,
            r.cv
        );
    }
    ExitCode::SUCCESS
}
