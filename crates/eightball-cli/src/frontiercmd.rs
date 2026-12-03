//! `8ball frontier`: the efficient frontier between two objectives (epsilon-constraint sweep).

use std::path::PathBuf;
use std::process::ExitCode;

use eightball_model::{Objective, io};
use eightball_opt::{OptOptions, frontier};

use crate::optcmd::stat_name;

#[derive(clap::Args)]
pub struct Args {
    file: PathBuf,
    /// Points on the frontier: the two ends plus evenly spaced bounds between them.
    #[arg(long, default_value_t = 10)]
    points: usize,
    /// Simulated candidates per point (default 100).
    #[arg(long)]
    max_candidates: Option<u64>,
    /// Trials per candidate (default: the optimize section, else adaptive).
    #[arg(long)]
    trials: Option<u64>,
    /// Parallel CMA-ES populations per point (default: the model's optimize.islands, else 1).
    #[arg(long)]
    islands: Option<u64>,
    #[arg(long)]
    seed: Option<u64>,
    /// Write a self-contained HTML page with the frontier chart and table.
    #[arg(long)]
    html: Option<PathBuf>,
}

fn label(o: &Objective) -> String {
    let s = o.stat();
    let dir = match o {
        Objective::Maximize(_) => "max",
        Objective::Minimize(_) => "min",
    };
    format!("{dir} {}({})", stat_name(s.stat), s.output)
}

pub fn cmd(a: Args, as_json: bool) -> ExitCode {
    let model = match io::load(&a.file) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let opts = OptOptions {
        seed: a.seed,
        trials: a.trials,
        max_candidates: a.max_candidates,
        islands: a.islands,
        base_dir: crate::run::base_dir(&a.file),
        ..Default::default()
    };
    let f = match frontier(&model, a.points, &opts) {
        Ok(f) => f,
        Err(eightball_opt::OptError::Invalid(d)) => {
            for x in &d {
                eprintln!("{} {}: {}", x.code, x.path, x.message);
            }
            return ExitCode::from(1);
        }
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    let space = eightball_opt::Space::new(&model);
    let decisions = |p: &eightball_opt::FrontierPoint| {
        p.decisions
            .iter()
            .map(|(k, v)| format!("{k}={}", space.display(k, *v)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let names = [label(&f.objectives[0]), label(&f.objectives[1])];
    if let Some(path) = &a.html {
        let rows: Vec<(String, [f64; 2])> = f
            .points
            .iter()
            .map(|p| (decisions(p), p.objectives))
            .collect();
        let html = eightball_report::frontier_html(&model.name, [&names[0], &names[1]], &rows);
        if let Err(e) = std::fs::write(path, html) {
            eprintln!("cannot write {}: {e}", path.display());
            return ExitCode::from(2);
        }
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&f).expect("json"));
    } else {
        println!(
            "Efficient frontier · {} points · seed {} · dropped {} infeasible, {} dominated",
            f.points.len(),
            f.seed,
            f.infeasible,
            f.dominated
        );
        let (w0, w1) = (names[0].len(), names[1].len());
        println!(
            "\n  {:>w0$}  {:>w1$}  {:>10}  decisions",
            names[0], names[1], "bound"
        );
        for p in &f.points {
            println!(
                "  {:>w0$.6}  {:>w1$.6}  {:>10}  {}",
                p.objectives[0],
                p.objectives[1],
                p.bound.map_or("-".into(), |b| format!("{b:.4}")),
                decisions(p)
            );
        }
        if let Some(path) = &a.html {
            println!("\nwrote {}", path.display());
        }
    }
    ExitCode::SUCCESS
}
