//! `8ball compare RUN RUN [...]`: saved runs side by side, deltas tested against Monte Carlo error.

use std::path::PathBuf;
use std::process::ExitCode;

use eightball_model::OutputFormat;
use eightball_report::num;

#[derive(clap::Args)]
pub struct Args {
    /// Runs to compare, the first being the baseline: result JSON files (`8ball run --json`
    /// output or `run --out` results.json, or that directory), or history entry ids / branches
    /// of `--model`.
    #[arg(required = true, num_args = 2..)]
    runs: Vec<String>,
    /// Model file whose history holds the entries named in RUN.
    #[arg(long)]
    model: Option<PathBuf>,
}

const LABELS: [(&str, &str); 6] = [
    ("mean", "mean"),
    ("median", "median"),
    ("std", "std. deviation"),
    ("p5", "P5"),
    ("p95", "P95"),
    ("certainty", "certainty"),
];

pub fn cmd(args: Args, as_json: bool) -> ExitCode {
    let mut runs = Vec::new();
    for spec in &args.runs {
        match eightball_store::load_run(spec, args.model.as_deref()) {
            Ok(r) => runs.push(r),
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        }
    }
    let c = eightball_store::compare(&runs);
    if as_json {
        println!("{}", serde_json::to_string_pretty(&c).expect("json"));
        return ExitCode::SUCCESS;
    }
    print(&c, "independent runs");
    ExitCode::SUCCESS
}

/// The comparison as text: the runs, then one table per output. `runs` says how the runs relate,
/// for the footnote.
pub fn print(c: &eightball_store::Comparison, runs: &str) {
    for (i, r) in c.runs.iter().enumerate() {
        println!(
            "[{}] {}  ({} trials · seed {} · {}){}",
            i + 1,
            r.label,
            r.trials,
            r.seed,
            r.sampling,
            if i == 0 { "  baseline" } else { "" }
        );
    }
    for o in &c.outputs {
        println!("\n{}", o.output);
        print!("  {:<16}", "");
        for i in 0..c.runs.len() {
            print!("{:>26}", format!("[{}]", i + 1));
        }
        println!();
        for s in &o.stats {
            if s.values.iter().all(Option::is_none) {
                continue;
            }
            let format = (s.stat == "certainty").then_some(OutputFormat::Percent);
            let label = LABELS
                .iter()
                .find(|l| l.0 == s.stat)
                .map_or(s.stat, |l| l.1);
            print!("  {label:<16}");
            for i in 0..c.runs.len() {
                let cell = match (s.values[i], s.deltas[i]) {
                    (None, _) => "—".to_string(),
                    (Some(v), None) => num(v, format),
                    (Some(v), Some(d)) => {
                        let sign = if d > 0.0 { "+" } else { "" };
                        let flag = if s.beyond_error[i] == Some(true) {
                            " *"
                        } else {
                            "  "
                        };
                        format!("{} ({sign}{}){flag}", num(v, format), num(d, format))
                    }
                };
                print!("{cell:>26}");
            }
            println!();
        }
    }
    println!(
        "\n* beyond Monte Carlo error: |Δ| > {:.2} standard errors of the difference ({runs}). \
Median, P5 and P95 are not tested.",
        c.z
    );
}
