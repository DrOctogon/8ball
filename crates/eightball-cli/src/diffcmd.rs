//! `8ball diff OLD NEW`: what changed between two model files, in sentences.

use std::path::PathBuf;
use std::process::ExitCode;

use eightball_store::{ChangeKind, model_diff};
use serde_json::json;

#[derive(clap::Args)]
pub struct Args {
    /// The older model file.
    old: PathBuf,
    /// The newer model file.
    new: PathBuf,
}

pub fn cmd(args: Args, as_json: bool) -> ExitCode {
    let (old, new) = match (
        eightball_crypt::load_model(&args.old),
        eightball_crypt::load_model(&args.new),
    ) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let changes = model_diff(&old, &new);
    let count = |k: ChangeKind| changes.iter().filter(|c| c.kind == k).count();
    let (added, removed, changed) = (
        count(ChangeKind::Added),
        count(ChangeKind::Removed),
        count(ChangeKind::Changed),
    );
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "old": args.old, "new": args.new,
                "counts": { "added": added, "removed": removed, "changed": changed },
                "changes": changes,
            }))
            .expect("json")
        );
        return ExitCode::SUCCESS;
    }
    if changes.is_empty() {
        println!("no model changes");
        return ExitCode::SUCCESS;
    }
    println!(
        "{} → {}: {added} added, {removed} removed, {changed} changed",
        args.old.display(),
        args.new.display()
    );
    for c in &changes {
        let sym = match c.kind {
            ChangeKind::Added => "+",
            ChangeKind::Removed => "−",
            ChangeKind::Changed => "~",
        };
        println!("{sym} {}", c.summary);
    }
    ExitCode::SUCCESS
}
