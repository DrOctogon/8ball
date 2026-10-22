//! `8ball history …`: snapshots, branches, diffs and change attribution.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Subcommand;
use eightball_model::io;
use eightball_store::{Entry, History, StoreError, explain, model_diff, result_diff};
use serde_json::json;

#[derive(Subcommand)]
pub enum Action {
    /// Save the current model text as a history entry.
    Snapshot {
        file: PathBuf,
        #[arg(long, short)]
        message: Option<String>,
    },
    /// List entries on the current (or given) branch, newest first.
    Log {
        file: PathBuf,
        #[arg(long)]
        branch: Option<String>,
    },
    /// List branches, or create one at the current head and switch to it.
    Branch { file: PathBuf, name: Option<String> },
    /// Switch branch (does not change the model file; use `restore`).
    Switch { file: PathBuf, name: String },
    /// Print the model text stored for an entry or branch.
    Show { file: PathBuf, entry: String },
    /// Overwrite the model file with the text of an entry or branch.
    Restore { file: PathBuf, entry: String },
    /// Model changes between two entries (default: head vs the working file), plus result
    /// changes when both entries recorded runs.
    Diff {
        file: PathBuf,
        from: Option<String>,
        to: Option<String>,
    },
    /// Attribute the change in results between two versions to each model change
    /// (re-runs with a shared seed).
    Explain {
        file: PathBuf,
        /// Older version (default: history head).
        from: Option<String>,
        /// Newer version (default: the working file).
        to: Option<String>,
        #[arg(long, default_value_t = 20_000)]
        trials: u64,
        #[arg(long, default_value_t = 1)]
        seed: u64,
    },
}

fn fail(e: impl std::fmt::Display) -> ExitCode {
    eprintln!("error: {e}");
    ExitCode::from(1)
}

fn time(ms: u128) -> String {
    let secs = (ms / 1000) as u64;
    let age = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
        .saturating_sub(secs);
    match age {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", age / 60),
        3600..86_400 => format!("{} h ago", age / 3600),
        _ => format!("{} days ago", age / 86_400),
    }
}

/// Resolve a version: an entry id / branch, or the working file when `None`.
fn version_text(
    h: &History,
    file: &Path,
    v: Option<&str>,
) -> Result<(String, Option<Entry>), String> {
    match v {
        Some(id) => {
            let e = h.entry(id).map_err(|e| e.to_string())?;
            Ok((h.text(&e).map_err(|e| e.to_string())?, Some(e)))
        }
        None => Ok((
            std::fs::read_to_string(file)
                .map_err(|e| format!("cannot read {}: {e}", file.display()))?,
            None,
        )),
    }
}

pub fn cmd(action: Action, as_json: bool) -> ExitCode {
    match action {
        Action::Snapshot { file, message } => {
            let text = match std::fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) => return fail(format!("cannot read {}: {e}", file.display())),
            };
            match History::for_model(&file)
                .snapshot(&text, message.as_deref().unwrap_or("snapshot"))
            {
                Ok(e) if as_json => {
                    println!("{}", json!(e));
                    ExitCode::SUCCESS
                }
                Ok(e) => {
                    println!("{} on {}: {}", e.id, e.branch, e.message);
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        Action::Log { file, branch } => {
            let h = History::for_model(&file);
            match h.log(branch.as_deref()) {
                Ok(entries) if as_json => {
                    println!("{}", serde_json::to_string_pretty(&entries).expect("json"));
                    ExitCode::SUCCESS
                }
                Ok(entries) => {
                    if entries.is_empty() {
                        println!(
                            "no history yet (try `8ball history snapshot {}`)",
                            file.display()
                        );
                    }
                    for e in entries {
                        let run = e.run.as_ref().map(|r| {
                            let first = r
                                .outputs
                                .iter()
                                .next()
                                .map(|(n, s)| format!(" · {n} mean {:.4}", s.mean))
                                .unwrap_or_default();
                            format!(" [run {} trials{first}]", r.trials)
                        });
                        println!(
                            "{}  {:<12} {}{}",
                            e.id,
                            time(e.time_ms),
                            e.message,
                            run.unwrap_or_default()
                        );
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        Action::Branch { file, name } => {
            let h = History::for_model(&file);
            match name {
                Some(n) => match h.create_branch(&n, None) {
                    Ok(()) => {
                        println!("created and switched to '{n}'");
                        ExitCode::SUCCESS
                    }
                    Err(StoreError::Unknown(_)) => {
                        fail("snapshot the model first; there is no history to branch from")
                    }
                    Err(e) => fail(e),
                },
                None => match h.branches() {
                    Ok(b) => {
                        let cur = h.current_branch();
                        if as_json {
                            println!("{}", json!({ "current": cur, "branches": b }));
                        } else {
                            for (name, id) in b {
                                println!("{} {name} → {id}", if name == cur { "*" } else { " " });
                            }
                        }
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e),
                },
            }
        }
        Action::Switch { file, name } => match History::for_model(&file).switch(&name) {
            Ok(()) => {
                println!(
                    "switched to '{name}' (model file unchanged; `8ball history restore {} {name}` to load it)",
                    file.display()
                );
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        Action::Show { file, entry } => {
            let h = History::for_model(&file);
            match h.entry(&entry).and_then(|e| h.text(&e)) {
                Ok(t) => {
                    print!("{t}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        Action::Restore { file, entry } => {
            let h = History::for_model(&file);
            match h.entry(&entry).and_then(|e| h.text(&e)) {
                Ok(t) => match std::fs::write(&file, t) {
                    Ok(()) => {
                        println!("restored {} from {entry}", file.display());
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e),
                },
                Err(e) => fail(e),
            }
        }
        Action::Diff { file, from, to } => {
            let h = History::for_model(&file);
            let from = from.or_else(|| Some(h.current_branch()));
            let (a, b) = match (
                version_text(&h, &file, from.as_deref()),
                version_text(&h, &file, to.as_deref()),
            ) {
                (Ok(a), Ok(b)) => (a, b),
                (Err(e), _) | (_, Err(e)) => return fail(e),
            };
            let (ma, mb) = match (io::from_yaml_str(&a.0), io::from_yaml_str(&b.0)) {
                (Ok(x), Ok(y)) => (x, y),
                _ => return fail("both versions must parse as models"),
            };
            let changes = model_diff(&ma, &mb);
            let results = match (
                a.1.as_ref().and_then(|e| e.run.as_ref()),
                b.1.as_ref().and_then(|e| e.run.as_ref()),
            ) {
                (Some(x), Some(y)) => Some(result_diff(x, y)),
                _ => None,
            };
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &json!({ "changes": changes, "results": results })
                    )
                    .expect("json")
                );
                return ExitCode::SUCCESS;
            }
            if changes.is_empty() {
                println!("no model changes");
            }
            for c in &changes {
                let sym = match c.kind {
                    eightball_store::ChangeKind::Added => "+",
                    eightball_store::ChangeKind::Removed => "−",
                    eightball_store::ChangeKind::Changed => "~",
                };
                println!("{sym} {:<28} {}", c.path, c.detail);
            }
            if let Some(rs) = results {
                println!();
                for r in rs {
                    if let Some(d) = r.delta_mean {
                        println!("  {:<20} mean {d:+.4}", r.output);
                    }
                }
            }
            ExitCode::SUCCESS
        }
        Action::Explain {
            file,
            from,
            to,
            trials,
            seed,
        } => {
            let h = History::for_model(&file);
            let from = from.or_else(|| Some(h.current_branch()));
            let (a, b) = match (
                version_text(&h, &file, from.as_deref()),
                version_text(&h, &file, to.as_deref()),
            ) {
                (Ok(a), Ok(b)) => (a.0, b.0),
                (Err(e), _) | (_, Err(e)) => return fail(e),
            };
            let (ma, mb) = match (io::from_yaml_str(&a), io::from_yaml_str(&b)) {
                (Ok(x), Ok(y)) => (x, y),
                _ => return fail("both versions must parse as models"),
            };
            let e = match explain(&ma, &mb, trials, seed, file.parent()) {
                Ok(e) => e,
                Err(e) => return fail(format!("{e:?}")),
            };
            if as_json {
                println!("{}", serde_json::to_string_pretty(&e).expect("json"));
                return ExitCode::SUCCESS;
            }
            println!(
                "{} change(s); each re-run with {} trials, seed {}",
                e.changes.len(),
                e.trials,
                e.seed
            );
            for o in &e.outputs {
                let Some(total) = o.total.delta_mean else {
                    continue;
                };
                println!(
                    "\n{}: mean {:+.4} (P5 {:+.4}, P95 {:+.4})",
                    o.output,
                    total,
                    o.total.delta_p5.unwrap_or(f64::NAN),
                    o.total.delta_p95.unwrap_or(f64::NAN)
                );
                for c in &o.contributions {
                    match (c.delta_mean, &c.note) {
                        (Some(d), _)
                            if d.abs() > 1e-12 || c.delta_p95.is_some_and(|p| p.abs() > 1e-12) =>
                        {
                            println!(
                                "  {:<28} mean {d:+.4}  P95 {:+.4}   {}",
                                c.change,
                                c.delta_p95.unwrap_or(f64::NAN),
                                c.detail
                            )
                        }
                        (None, Some(note)) => println!("  {:<28} {note}", c.change),
                        _ => {}
                    }
                }
                if let Some(i) = o.interaction_mean {
                    if i.abs() > 1e-9 {
                        println!(
                            "  {:<28} mean {i:+.4}   (changes acting together)",
                            "interaction"
                        );
                    }
                }
            }
            ExitCode::SUCCESS
        }
    }
}
