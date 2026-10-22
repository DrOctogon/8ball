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
    let cli = Cli::parse();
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
        match io::load(f) {
            Err(e) => {
                worst = worst.max(2);
                if as_json {
                    reports.push(load_error_json(f, &e));
                } else {
                    eprintln!("{e}");
                }
            }
            Ok(model) => {
                let diags = validate(&model);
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
                    for d in &diags {
                        eprintln!("{}: {d}", f.display());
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
        match io::load(f) {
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
        let original = match std::fs::read_to_string(f) {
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
        if changed && !check {
            if let Err(e) = std::fs::write(f, &formatted) {
                code = 2;
                eprintln!("cannot write {}: {e}", f.display());
                continue;
            }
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
