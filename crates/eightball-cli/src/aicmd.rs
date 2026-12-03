//! Assistant commands: `8ball ask`, `8ball explain`, `8ball review`, `8ball elicit`.
//! Local models by default (Ollama, LM Studio, llama.cpp); cloud only when chosen with a key.

use std::path::PathBuf;
use std::process::ExitCode;

use eightball_ai::{AiError, Provider};

#[derive(clap::Args)]
pub struct LlmArg {
    /// Model to use: ollama:<model>, lmstudio:<model>, llamacpp:<model>, openai:<model>,
    /// anthropic:<model>, or <base-url>#<model> (default: EIGHTBALL_LLM, else a running local server).
    #[arg(long, global = true)]
    llm: Option<String>,
}

impl LlmArg {
    fn provider(&self) -> Result<Provider, AiError> {
        let p = match &self.llm {
            Some(s) => Provider::from_spec(s)?,
            None => Provider::default_provider()?,
        };
        if p.is_cloud() {
            eprintln!("note: sending to a cloud model ({})", p.label());
        }
        Ok(p)
    }
}

fn fail(e: impl std::fmt::Display) -> ExitCode {
    eprintln!("error: {e}");
    ExitCode::from(1)
}

#[derive(clap::Args)]
pub struct AskArgs {
    /// What to model (or, with --edit, what to change).
    request: String,
    /// Revise this model instead of starting from scratch (written back unless -o is given).
    #[arg(long)]
    edit: Option<PathBuf>,
    /// Write the model here (default: print it).
    #[arg(long, short)]
    out: Option<PathBuf>,
    #[command(flatten)]
    llm: LlmArg,
}

pub fn ask(a: AskArgs, as_json: bool) -> ExitCode {
    let p = match a.llm.provider() {
        Ok(p) => p,
        Err(e) => return fail(e),
    };
    let current = match &a.edit {
        Some(f) => match eightball_crypt::read_to_string(f) {
            Ok(t) => Some(t),
            Err(e) => return fail(format!("cannot read {}: {e}", f.display())),
        },
        None => None,
    };
    eprintln!("asking {}…", p.label());
    let b = match eightball_ai::build_model(&p, &a.request, current.as_deref(), 3) {
        Ok(b) => b,
        Err(e) => return fail(e),
    };
    if as_json {
        println!("{}", serde_json::to_string_pretty(&b).expect("json"));
    }
    let target = a.out.clone().or(a.edit.clone());
    match &target {
        Some(path) if b.ok => {
            if let Err(e) = eightball_crypt::write(path, &b.yaml) {
                return fail(format!("cannot write {}: {e}", path.display()));
            }
            eprintln!("wrote {} ({} attempt(s))", path.display(), b.attempts);
        }
        _ if !as_json => print!("{}", b.yaml),
        _ => {}
    }
    if let Some(note) = b
        .transcript
        .iter()
        .rev()
        .find(|m| m.role == "assistant")
        .and_then(|m| m.content.rsplit("```").next())
        && !as_json
        && !note.trim().is_empty()
    {
        eprintln!("\n{}", note.trim());
    }
    for pr in &b.problems {
        eprintln!("{pr}");
    }
    if b.ok {
        ExitCode::SUCCESS
    } else {
        fail("the model still has errors after 3 repair attempts")
    }
}

#[derive(clap::Args)]
pub struct ExplainArgs {
    file: PathBuf,
    #[arg(long)]
    trials: Option<u64>,
    #[arg(long)]
    seed: Option<u64>,
    #[command(flatten)]
    llm: LlmArg,
}

pub fn explain(a: ExplainArgs) -> ExitCode {
    let model = match eightball_crypt::load_model(&a.file) {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    let o = eightball_sim::RunOptions {
        trials: a.trials,
        seed: a.seed,
        base_dir: crate::run::base_dir(&a.file),
        ..Default::default()
    };
    let r = match eightball_sim::run(&model, &o) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    let p = match a.llm.provider() {
        Ok(p) => p,
        Err(e) => return fail(e),
    };
    match eightball_ai::explain(&p, &model, &r) {
        Ok(t) => {
            println!("{t}");
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}

#[derive(clap::Args)]
pub struct ReviewArgs {
    file: PathBuf,
    #[command(flatten)]
    llm: LlmArg,
}

pub fn review(a: ReviewArgs, as_json: bool) -> ExitCode {
    let text = match eightball_crypt::read_to_string(&a.file) {
        Ok(t) => t,
        Err(e) => return fail(e),
    };
    let p = match a.llm.provider() {
        Ok(p) => p,
        Err(e) => return fail(e),
    };
    match eightball_ai::review(&p, &text) {
        Ok(f) if as_json => {
            println!("{}", serde_json::to_string_pretty(&f).expect("json"));
            ExitCode::SUCCESS
        }
        Ok(f) => {
            if f.is_empty() {
                println!("no findings");
            }
            for x in f {
                println!("[{}] {}: {}", x.severity, x.path, x.issue);
                if !x.suggestion.is_empty() {
                    println!("    → {}", x.suggestion);
                }
            }
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}

#[derive(clap::Args)]
pub struct ElicitArgs {
    /// The expert's judgement in words (needs a model), or use --low/--likely/--high.
    judgement: Option<String>,
    #[arg(long, allow_hyphen_values = true)]
    low: Option<f64>,
    #[arg(long, allow_hyphen_values = true)]
    likely: Option<f64>,
    #[arg(long, allow_hyphen_values = true)]
    high: Option<f64>,
    /// Hard minimum.
    #[arg(long, allow_hyphen_values = true)]
    min: Option<f64>,
    /// Hard maximum.
    #[arg(long, allow_hyphen_values = true)]
    max: Option<f64>,
    #[command(flatten)]
    llm: LlmArg,
}

pub fn elicit(a: ElicitArgs) -> ExitCode {
    let d = match (a.low, a.likely, a.high, &a.judgement) {
        (Some(l), Some(m), Some(h), _) => {
            eightball_ai::elicit(l, m, h, a.min, a.max).map_err(|e| e.to_string())
        }
        (_, _, _, Some(j)) => a
            .llm
            .provider()
            .and_then(|p| eightball_ai::elicit_text(&p, j))
            .map_err(|e| e.to_string()),
        _ => Err("give a judgement in words, or --low --likely --high".into()),
    };
    match d {
        Ok(d) => {
            println!("dist: {}", serde_json::to_string(&d).expect("json"));
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}
