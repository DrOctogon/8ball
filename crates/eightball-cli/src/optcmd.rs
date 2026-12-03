//! `8ball optimize`: choose decision values that optimize simulated outputs (OptQuest).

use std::path::PathBuf;
use std::process::ExitCode;

use eightball_model::{Algorithm, io};
use eightball_opt::{OptOptions, optimize};

#[derive(clap::Args)]
pub struct Args {
    file: PathBuf,
    /// Search method (default: the model's optimize.algorithm).
    #[arg(long, value_enum)]
    algorithm: Option<AlgorithmArg>,
    /// Simulated candidates to try at most (in total, across islands).
    #[arg(long)]
    max_candidates: Option<u64>,
    /// Parallel CMA-ES populations with migration (default: the model's optimize.islands, else 1).
    #[arg(long)]
    islands: Option<u64>,
    /// Trials per candidate (default: adaptive — search with up to 1,000, refine the leaders).
    #[arg(long)]
    trials: Option<u64>,
    #[arg(long)]
    seed: Option<u64>,
    /// Write the model with the best solution applied (decision defaults) to this file.
    #[arg(long)]
    apply: Option<PathBuf>,
    /// Print every candidate (the solution log).
    #[arg(long)]
    log: bool,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum AlgorithmArg {
    Auto,
    CmaEs,
    Nsga2,
    Bayes,
}

pub fn cmd(a: Args, as_json: bool) -> ExitCode {
    let model = match eightball_crypt::load_model(&a.file) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let quiet = as_json;
    let progress = |_: &eightball_opt::Candidate, done: usize, budget: usize| {
        if !quiet && (done.is_multiple_of(25) || done == budget) {
            eprint!("\r  {done}/{budget} candidates…");
        }
    };
    let opts = OptOptions {
        seed: a.seed,
        trials: a.trials,
        max_candidates: a.max_candidates,
        islands: a.islands,
        algorithm: a.algorithm.map(|x| match x {
            AlgorithmArg::Auto => Algorithm::Auto,
            AlgorithmArg::CmaEs => Algorithm::CmaEs,
            AlgorithmArg::Nsga2 => Algorithm::Nsga2,
            AlgorithmArg::Bayes => Algorithm::Bayes,
        }),
        base_dir: crate::run::base_dir(&a.file),
        progress: Some(&progress),
        ..Default::default()
    };
    let r = match optimize(&model, &opts) {
        Ok(r) => r,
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
    if !quiet {
        eprintln!();
    }
    if let (Some(path), Some(best)) = (&a.apply, r.best_candidate()) {
        let applied = eightball_opt::apply(&model, &best.decisions);
        if let Err(e) = eightball_crypt::write(path, io::to_yaml_string(&applied)) {
            eprintln!("cannot write {}: {e}", path.display());
            return ExitCode::from(2);
        }
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&r).expect("json"));
        return if r.best.is_some() || !r.pareto.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }
    let opt = model.optimize.as_ref().expect("validated");
    let obj_names: Vec<String> = opt
        .objectives
        .iter()
        .map(|o| {
            let s = o.stat();
            let dir = matches!(o, eightball_model::Objective::Maximize(_))
                .then_some("max")
                .unwrap_or("min");
            format!("{dir} {}({})", stat_name(s.stat), s.output)
        })
        .collect();
    let space = eightball_opt::Space::new(&model);
    println!(
        "{:?} · {} candidates (budget {}) · {} trials each · seed {}",
        r.method, r.evaluations, r.budget, r.trials_per_candidate, r.seed
    );
    let show = |c: &eightball_opt::Candidate| {
        let d: Vec<String> = c
            .decisions
            .iter()
            .map(|(k, v)| format!("{k}={}", space.display(k, *v)))
            .collect();
        let o: Vec<String> = obj_names
            .iter()
            .zip(&c.objectives)
            .map(|(n, v)| format!("{n} {v:.6}"))
            .collect();
        let q: Vec<String> = opt
            .requirements
            .iter()
            .zip(&c.requirements)
            .map(|(q, v)| {
                let op = match q.op {
                    eightball_model::CompareOp::Lt => "<",
                    eightball_model::CompareOp::Le => "<=",
                    eightball_model::CompareOp::Gt => ">",
                    eightball_model::CompareOp::Ge => ">=",
                };
                format!(
                    "{}({}) {v:.6} {op} {}",
                    stat_name(q.stat),
                    q.output,
                    q.value
                )
            })
            .collect();
        format!(
            "#{:<4} {}  |  {}{}{}{}",
            c.id,
            d.join(", "),
            o.join(", "),
            if q.is_empty() {
                String::new()
            } else {
                format!("  |  {}", q.join(", "))
            },
            if c.feasible { "" } else { "  [infeasible]" },
            if c.refined {
                format!("  [{} trials]", c.trials)
            } else {
                String::new()
            }
        )
    };
    if a.log {
        println!("\nsolution log:");
        for c in &r.candidates {
            println!("  {}", show(c));
        }
    }
    if let Some(b) = r.best_candidate() {
        println!("\nbest:\n  {}", show(b));
    }
    if !r.pareto.is_empty() {
        println!("\nPareto front ({} solutions):", r.pareto.len());
        let mut idx = r.pareto.clone();
        idx.sort_by(|&x, &y| {
            r.candidates[x].objectives[0].total_cmp(&r.candidates[y].objectives[0])
        });
        for i in idx {
            println!("  {}", show(&r.candidates[i]));
        }
    }
    for w in &r.warnings {
        println!("\nwarning: {w}");
    }
    if let Some(p) = &a.apply {
        println!("\nwrote {} with the best solution applied", p.display());
    }
    if r.best.is_some() || !r.pareto.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

pub(crate) fn stat_name(s: eightball_model::StatKind) -> String {
    serde_json::to_value(s)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}
