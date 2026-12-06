//! `8ball` command-line interface.
//!
//! Exit codes: 0 = success, 1 = model has validation errors / fmt check failed,
//! 2 = could not read or parse input.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use eightball_model::{
    Severity, content_hash,
    io::{self, Format, LoadError},
    json_schema, validate,
};
use serde_json::json;

mod aicmd;
mod analysiscmd;
mod classifycmd;
mod comparecmd;
mod credentialscmd;
mod cryptcmd;
mod datacmd;
mod diffcmd;
mod estimatecmd;
mod excelcmd;
mod fetchcmd;
mod fitcmd;
mod forecastcmd;
mod frontiercmd;
mod history;
mod modelscmd;
mod optcmd;
#[cfg(test)]
mod parity;
mod reconcilecmd;
mod regresscmd;
mod run;
mod scenarioscmd;
mod servecmd;
mod sharecmd;
mod testcmd;

/// Diagnostics printed in human-readable mode before truncating.
pub(crate) const MAX_SHOWN: usize = 25;

#[derive(Clone, Copy, clap::ValueEnum)]
pub(crate) enum SamplingArg {
    MonteCarlo,
    Lhs,
    Sobol,
}

impl From<SamplingArg> for eightball_model::Sampling {
    fn from(s: SamplingArg) -> Self {
        match s {
            SamplingArg::MonteCarlo => eightball_model::Sampling::MonteCarlo,
            SamplingArg::Lhs => eightball_model::Sampling::LatinHypercube,
            SamplingArg::Sobol => eightball_model::Sampling::Sobol,
        }
    }
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum RankArg {
    AndersonDarling,
    Ks,
    Aic,
    Bic,
}

impl From<RankArg> for eightball_stats::fit::RankBy {
    fn from(r: RankArg) -> Self {
        use eightball_stats::fit::RankBy;
        match r {
            RankArg::AndersonDarling => RankBy::AndersonDarling,
            RankArg::Ks => RankBy::KolmogorovSmirnov,
            RankArg::Aic => RankBy::Aic,
            RankArg::Bic => RankBy::Bic,
        }
    }
}

pub(crate) fn parse_kv(s: &str) -> Result<(String, f64), String> {
    let (k, v) = s.split_once('=').ok_or("expected name=value")?;
    let v: f64 = v
        .trim()
        .parse()
        .map_err(|_| format!("'{v}' is not a number"))?;
    Ok((k.trim().to_string(), v))
}

#[derive(Parser)]
#[command(
    name = "8ball",
    version,
    about = "Monte Carlo simulation, forecasting and optimization"
)]
struct Cli {
    /// Emit machine-readable JSON (for scripts and agents).
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run a Monte Carlo simulation.
    Run {
        file: PathBuf,
        /// Override the number of trials.
        #[arg(long)]
        trials: Option<u64>,
        /// Override the seed.
        #[arg(long)]
        seed: Option<u64>,
        /// Override the sampling method.
        #[arg(long, value_enum)]
        sampling: Option<SamplingArg>,
        /// Set a decision variable, e.g. `--decision price=550` (repeatable).
        #[arg(long = "decision", value_parser = parse_kv)]
        decisions: Vec<(String, f64)>,
        /// Run this scenario of the model's `scenarios` section instead of the base model.
        #[arg(long)]
        scenario: Option<String>,
        /// Write receipt.json, results.json and trials.csv into this directory.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Record the run (and a snapshot of the model) in the model's history.
        #[arg(long)]
        record: bool,
        /// Message for the history entry (with --record).
        #[arg(long, short)]
        message: Option<String>,
    },
    /// One-at-a-time sensitivity: tornado (two percentiles) or spider (several).
    Tornado {
        file: PathBuf,
        /// Percentiles to sweep each assumption through (0–1).
        #[arg(long, value_delimiter = ',', default_value = "0.1,0.9")]
        percentiles: Vec<f64>,
    },
    /// Run the model once and write a self-contained HTML report, a PDF report and/or an Excel
    /// workbook of the results.
    #[command(group(clap::ArgGroup::new("dest").required(true).multiple(true).args(["output", "pdf", "xlsx"])))]
    Report {
        file: PathBuf,
        /// HTML report to write.
        #[arg(long, short)]
        output: Option<PathBuf>,
        /// PDF report to write (same content, vector charts, embedded font).
        #[arg(long)]
        pdf: Option<PathBuf>,
        /// Excel workbook to write: inputs, assumptions, output statistics and percentiles,
        /// sensitivity, native charts.
        #[arg(long)]
        xlsx: Option<PathBuf>,
        #[arg(long)]
        trials: Option<u64>,
        #[arg(long)]
        seed: Option<u64>,
        /// Report on this scenario of the model instead of the base model.
        #[arg(long)]
        scenario: Option<String>,
    },
    /// Forecast a time series from a data file (Predictor): ranks methods, prints the forecast.
    Forecast(forecastcmd::Args),
    /// Make hierarchical forecasts coherent (bottom-up, top-down, middle-out, OLS/WLS/MinT);
    /// aggregate intervals require joint scenario paths.
    Reconcile(reconcilecmd::Args),
    /// ABC/XYZ classes and demand patterns for items in a long-format file.
    Classify(classifycmd::Args),
    /// Forecast a hierarchy from leaf data: every level, joint paths, reconciled intervals.
    ForecastHierarchy(analysiscmd::HierarchyArgs),
    /// Optimize decision variables under uncertainty (OptQuest): objectives, constraints,
    /// chance constraints; CMA-ES, NSGA-II, Bayesian optimization.
    Optimize(optcmd::Args),
    /// Efficient frontier between two objectives: optimize the first under evenly spaced bounds
    /// on the second.
    ///
    /// The second objective is the model's second objective or, with one objective, its first
    /// requirement's statistic (ge/gt → maximize, le/lt → minimize). That requirement is replaced
    /// by the swept bound and its own value is swept too; other requirements and constraints
    /// apply to every point. Infeasible and dominated points are dropped.
    Frontier(frontiercmd::Args),
    /// Download a public time series to CSV: FRED, World Bank, SEC EDGAR, Alpha Vantage,
    /// Polygon, Tiingo, SDMX (ECB, Eurostat, IMF, BIS), BLS, US Treasury Fiscal Data, NASA
    /// POWER, Open-Meteo, EIA, GB carbon intensity, Wikimedia pageviews or a CSV/JSON URL.
    Fetch(fetchcmd::Args),
    /// Data entries: `data refresh MODEL [NAME...]` rewrites fetch-backed snapshots; `data
    /// resample FILE --to monthly --how mean` downsamples a dated series; `data prepare FILE
    /// --steps STEPS.yaml` and `data preview MODEL ENTRY` run preparation steps; `data sources`
    /// lists the admitted public sources.
    Data {
        #[command(subcommand)]
        action: datacmd::Action,
    },
    /// Import a spreadsheet model (.xlsx, .xlsm, .xls, .ods) as an 8ball model plus a conversion
    /// report; optionally mark uncertain cells as assumptions.
    ImportExcel(excelcmd::Args),
    /// Encrypt a model or data file with a passphrase (writes FILE.age).
    Encrypt(cryptcmd::Args),
    /// Decrypt an encrypted (.age) file back to plaintext.
    Decrypt(cryptcmd::Args),
    /// Store cloud and market-data API keys and the file passphrase in the native OS keychain.
    Credentials {
        #[command(subcommand)]
        action: credentialscmd::Action,
    },
    /// Manage optional local foundation-model weights.
    Models {
        #[command(subcommand)]
        action: modelscmd::Action,
    },
    /// Hypothesis tests on data columns: t-tests, rank tests, ANOVA, post-hoc comparisons,
    /// chi-square, correlations.
    Test(testcmd::Args),
    /// Linear (least squares) or logistic regression on data columns, with inference.
    Regress(regresscmd::Args),
    /// Price elasticity or promotion lift from a sales history, with confidence intervals.
    Estimate {
        #[command(subcommand)]
        action: estimatecmd::Action,
    },
    /// Scenario discovery (PRIM): which assumption ranges produce an outcome (e.g. a loss).
    Discover(analysiscmd::DiscoverArgs),
    /// Bootstrap: standard errors and confidence intervals for an output's statistics.
    Bootstrap(analysiscmd::BootstrapArgs),
    /// Decision table: an output statistic over a grid of one or two decision variables.
    DecisionTable(analysiscmd::TableArgs),
    /// Two-dimensional simulation: uncertainty (outer draws) separated from variability.
    Sim2d(analysiscmd::TwoDArgs),
    /// Value of information: EVPI and per-assumption EVPPI for the model's decision alternatives.
    Voi(analysiscmd::VoiArgs),
    /// Decision tree: roll back the model's `decision_tree` to the optimal policy, with
    /// break-even probabilities and EVPI.
    Tree(analysiscmd::TreeArgs),
    /// Build or revise a model from a description with an LLM (local by default).
    Ask(aicmd::AskArgs),
    /// Run a model and explain the results in plain language (LLM).
    Explain(aicmd::ExplainArgs),
    /// Engine lint plus an LLM review of a model.
    Review(aicmd::ReviewArgs),
    /// Turn an expert's judgement (low / likely / high, or words) into a Metalog distribution.
    Elicit(aicmd::ElicitArgs),
    /// Serve the Model Context Protocol over stdio, for AI agents (Claude, Cursor, …).
    Mcp,
    /// Serve the MCP tool set as JSON over HTTP(S) on loopback, with the Excel add-in's task pane.
    Serve(servecmd::Args),
    /// Share one saved model read-only on the local network (pairing code; plain HTTP).
    Share(sharecmd::ShareArgs),
    /// Keep a read-only local copy of a model shared with `8ball share`.
    Follow(sharecmd::FollowArgs),
    /// Run the base model and every scenario of its `scenarios` section with common random numbers
    /// (one seed, trials and sampling) and compare them; optionally write a PDF and/or workbook.
    Scenarios(scenarioscmd::Args),
    /// Compare saved runs side by side (result JSON files or history entries): statistics,
    /// certainty and differences from the first run, flagged when beyond Monte Carlo error.
    Compare(comparecmd::Args),
    /// What changed between two model files, in sentences: inputs, assumptions (distributions and
    /// parameters), formulas, outputs, settings, scenarios, data (fetch, prepare) and the rest.
    Diff(diffcmd::Args),
    /// Model history: snapshots, branches, diffs and change attribution.
    History {
        #[command(subcommand)]
        action: history::Action,
    },
    /// Variance-based (Sobol) sensitivity indices: first-order and total effects.
    Sensitivity {
        file: PathBuf,
        /// Base sample size N (cost: N × (assumptions + 2) model evaluations).
        #[arg(long, default_value_t = 8192)]
        samples: u64,
        #[arg(long)]
        seed: Option<u64>,
    },
    /// Fit probability distributions to a column of data and rank them.
    Fit {
        /// CSV or TSV file with a header row.
        file: PathBuf,
        /// Column to fit (default: the first numeric column).
        #[arg(long)]
        column: Option<String>,
        /// Comma-separated families to try (default: all that suit the data).
        #[arg(long, value_delimiter = ',')]
        families: Vec<String>,
        /// Ranking statistic.
        #[arg(long, value_enum, default_value = "anderson-darling")]
        rank: RankArg,
        /// Show this many results.
        #[arg(long, default_value_t = 5)]
        top: usize,
    },
    /// Re-run a simulation from its receipt and verify the results are identical.
    Replay {
        receipt: PathBuf,
        /// The model file the receipt was produced from.
        #[arg(long)]
        model: PathBuf,
    },
    /// Parse and validate one or more model files.
    Validate {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Treat warnings as errors.
        #[arg(long)]
        strict: bool,
    },
    /// Print the model JSON Schema.
    Schema,
    /// Print the content hash (SHA-256 of canonical JSON) of model files.
    Hash {
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// Rewrite model files in canonical formatting (comments are not preserved).
    Fmt {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Report files that would change without writing them.
        #[arg(long)]
        check: bool,
    },
}

fn main() -> ExitCode {
    // Windows gives the main thread 1 MiB, which the large clap command tree overflows in
    // debug builds; run on a thread with a roomier stack.
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(run)
        .expect("spawn the main thread")
        .join()
        .unwrap_or(ExitCode::FAILURE)
}

fn run() -> ExitCode {
    let cli = Cli::parse();
    // The servers have no terminal to prompt on.
    if !matches!(cli.command, Command::Mcp | Command::Serve(_)) {
        eightball_crypt::enable_prompt();
    }
    match cli.command {
        Command::Validate { files, strict } => cmd_validate(&files, strict, cli.json),
        Command::Schema => {
            println!(
                "{}",
                serde_json::to_string_pretty(&json_schema()).expect("schema")
            );
            ExitCode::SUCCESS
        }
        Command::Hash { files } => cmd_hash(&files, cli.json),
        Command::Fmt { files, check } => cmd_fmt(&files, check, cli.json),
        Command::Run {
            file,
            trials,
            seed,
            sampling,
            decisions,
            scenario,
            out,
            record,
            message,
        } => run::cmd_run(
            &file,
            run::RunArgs {
                trials,
                seed,
                sampling: sampling.map(Into::into),
                decisions,
                scenario,
                out,
                record: record.then(|| message.unwrap_or_else(|| "run".into())),
            },
            cli.json,
        ),
        Command::Tornado { file, percentiles } => run::cmd_tornado(&file, &percentiles, cli.json),
        Command::Report {
            file,
            output,
            pdf,
            xlsx,
            trials,
            seed,
            scenario,
        } => run::cmd_report(
            &file,
            run::ReportFiles {
                html: output,
                pdf,
                xlsx,
            },
            trials,
            seed,
            scenario.as_deref(),
        ),
        Command::History { action } => history::cmd(action, cli.json),
        Command::Diff(args) => diffcmd::cmd(args, cli.json),
        Command::Compare(args) => comparecmd::cmd(args, cli.json),
        Command::Scenarios(args) => scenarioscmd::cmd(args, cli.json),
        Command::Forecast(args) => forecastcmd::cmd(args, cli.json),
        Command::Reconcile(args) => reconcilecmd::cmd(args, cli.json),
        Command::Classify(args) => classifycmd::cmd(args, cli.json),
        Command::ForecastHierarchy(args) => analysiscmd::hierarchy(args, cli.json),
        Command::Optimize(args) => optcmd::cmd(args, cli.json),
        Command::Frontier(args) => frontiercmd::cmd(args, cli.json),
        Command::Fetch(args) => fetchcmd::cmd(args, cli.json),
        Command::Data { action } => datacmd::cmd(action, cli.json),
        Command::ImportExcel(args) => excelcmd::cmd(args, cli.json),
        Command::Encrypt(args) => cryptcmd::encrypt(args, cli.json),
        Command::Decrypt(args) => cryptcmd::decrypt(args, cli.json),
        Command::Credentials { action } => credentialscmd::cmd(action, cli.json),
        Command::Models { action } => modelscmd::cmd(action, cli.json),
        Command::Test(args) => testcmd::cmd(args, cli.json),
        Command::Regress(args) => regresscmd::cmd(args, cli.json),
        Command::Estimate { action } => estimatecmd::cmd(action, cli.json),
        Command::Discover(args) => analysiscmd::discover(args, cli.json),
        Command::Bootstrap(args) => analysiscmd::bootstrap(args, cli.json),
        Command::DecisionTable(args) => analysiscmd::table(args, cli.json),
        Command::Sim2d(args) => analysiscmd::two_d(args, cli.json),
        Command::Voi(args) => analysiscmd::voi(args, cli.json),
        Command::Tree(args) => analysiscmd::tree(args, cli.json),
        Command::Ask(args) => aicmd::ask(args, cli.json),
        Command::Explain(args) => aicmd::explain(args),
        Command::Review(args) => aicmd::review(args, cli.json),
        Command::Elicit(args) => aicmd::elicit(args),
        Command::Mcp => {
            match eightball_mcp::serve(std::io::stdin().lock(), std::io::stdout().lock()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("mcp: {e}");
                    ExitCode::from(2)
                }
            }
        }
        Command::Serve(args) => servecmd::cmd(args),
        Command::Share(args) => sharecmd::share(args),
        Command::Follow(args) => sharecmd::follow(args),
        Command::Sensitivity {
            file,
            samples,
            seed,
        } => run::cmd_sensitivity(&file, samples, seed, cli.json),
        Command::Fit {
            file,
            column,
            families,
            rank,
            top,
        } => fitcmd::cmd_fit(
            &file,
            column.as_deref(),
            &families,
            rank.into(),
            top,
            cli.json,
        ),
        Command::Replay { receipt, model } => run::cmd_replay(&receipt, &model, cli.json),
    }
}

fn load_error_json(path: &Path, e: &LoadError) -> serde_json::Value {
    match e {
        LoadError::Parse { source, .. } => json!({
            "file": path, "ok": false,
            "parse_error": { "message": source.message, "line": source.line, "column": source.column }
        }),
        LoadError::Io { source, .. } => json!({
            "file": path, "ok": false, "io_error": source.to_string()
        }),
    }
}

fn cmd_validate(files: &[PathBuf], strict: bool, as_json: bool) -> ExitCode {
    let mut worst = 0u8;
    let mut reports = Vec::new();
    for f in files {
        match eightball_crypt::load_model(f) {
            Err(e) => {
                worst = worst.max(2);
                if as_json {
                    reports.push(load_error_json(f, &e));
                } else {
                    eprintln!("{e}");
                }
            }
            Ok(model) => {
                let mut diags = validate(&model);
                diags.extend(eightball_model::snapshot::check(
                    &model,
                    run::base_dir(f).as_deref(),
                    &f.display().to_string(),
                    eightball_model::snapshot::now_unix(),
                ));
                diags.extend(eightball_sim::forecasting::alignment_warnings(
                    &model,
                    run::base_dir(f).as_deref(),
                ));
                // Formula checks need well-formed unique names; report them with schema problems.
                if diags.iter().all(|d| !matches!(d.code, "E002" | "E003")) {
                    match eightball_formula::Program::compile(&model) {
                        Err(more) => diags.extend(more),
                        Ok(_) => diags.extend(eightball_sim::lint::lint(&model)),
                    }
                }
                let failing = diags.iter().any(|d| {
                    d.severity == Severity::Error || (strict && d.severity == Severity::Warning)
                });
                if failing {
                    worst = worst.max(1);
                }
                if as_json {
                    reports.push(json!({
                        "file": f, "ok": !failing,
                        "content_hash": content_hash(&model),
                        "diagnostics": diags,
                    }));
                } else {
                    for d in diags.iter().take(MAX_SHOWN) {
                        eprintln!("{}: {d}", f.display());
                    }
                    if diags.len() > MAX_SHOWN {
                        eprintln!(
                            "{}: … and {} more (use --json for the full list)",
                            f.display(),
                            diags.len() - MAX_SHOWN
                        );
                    }
                    if !failing {
                        println!("{}: ok", f.display());
                    }
                }
            }
        }
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&reports).expect("json"));
    }
    ExitCode::from(worst)
}

fn cmd_hash(files: &[PathBuf], as_json: bool) -> ExitCode {
    let mut code = 0u8;
    let mut out = Vec::new();
    for f in files {
        match eightball_crypt::load_model(f) {
            Ok(m) => {
                let h = content_hash(&m);
                if as_json {
                    out.push(json!({ "file": f, "content_hash": h }));
                } else {
                    println!("{h}  {}", f.display());
                }
            }
            Err(e) => {
                code = 2;
                if as_json {
                    out.push(load_error_json(f, &e));
                } else {
                    eprintln!("{e}");
                }
            }
        }
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&out).expect("json"));
    }
    ExitCode::from(code)
}

fn cmd_fmt(files: &[PathBuf], check: bool, as_json: bool) -> ExitCode {
    let mut code = 0u8;
    let mut out = Vec::new();
    for f in files {
        let original = match eightball_crypt::read_to_string(f) {
            Ok(t) => t,
            Err(e) => {
                code = 2;
                eprintln!("cannot read {}: {e}", f.display());
                continue;
            }
        };
        let format = Format::from_path(f);
        let model = match io::from_str(&original, format) {
            Ok(m) => m,
            Err(e) => {
                code = 2;
                eprintln!("{}: {e}", f.display());
                continue;
            }
        };
        let mut formatted = io::to_string(&model, format);
        if !formatted.ends_with('\n') {
            formatted.push('\n');
        }
        let changed = formatted != original;
        if changed && check {
            code = code.max(1);
        }
        if changed
            && !check
            && let Err(e) = eightball_crypt::write(f, &formatted)
        {
            code = 2;
            eprintln!("cannot write {}: {e}", f.display());
            continue;
        }
        if as_json {
            out.push(json!({ "file": f, "changed": changed, "written": changed && !check }));
        } else if changed {
            println!(
                "{}{}",
                if check {
                    "would reformat "
                } else {
                    "reformatted "
                },
                f.display()
            );
        }
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&out).expect("json"));
    }
    ExitCode::from(code)
}
