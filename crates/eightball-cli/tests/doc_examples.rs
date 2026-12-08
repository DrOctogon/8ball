//! Doc examples run in CI (e32s03): every fenced ```yaml and ```sh block in docs/guide and
//! docs/reference is checked, or says why not. Info-string conventions:
//!
//! - ```yaml — a full model; `8ball validate --strict` must pass (written into a copy of `templates/`, so
//!   `data/...` paths resolve).
//! - ```yaml snippet — part of a model; merged into `schema`/`name` it must deserialize as a model.
//! - ```yaml skip REASON, ```sh norun REASON — not checked; the reason is required.
//! - ```sh run — every `8ball ...` command runs in the page's temp directory (a copy of
//!   `templates/` under `templates/`) and must exit 0; a following `# => text` line requires
//!   `text` in its output. Supports quotes, `\` continuations, `> FILE` and trailing `#` comments;
//!   arguments naming files under `crates/` or `specs/` (test fixtures) are read from the repository.
//! - ```csv file=NAME, ```json file=NAME — written as NAME into the page's temp directory before
//!   its commands run.
//! - ```yaml file=NAME — a full model written as NAME into the page's temp directory (a tutorial
//!   builds it up block by block; a later block may overwrite it); `8ball validate --strict` must pass.
//!
//! Every page also gets the model-reference coverage check: each top-level property of the model
//! JSON schema has a page in docs/reference/model/.

use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Fenced blocks of a Markdown file: (line number, info string, body). A block indented under a
/// list item loses its fence's indent.
fn blocks(markdown: &str) -> Vec<(usize, String, String)> {
    let mut out = Vec::new();
    let mut open: Option<(usize, String, String, usize)> = None;
    for (i, line) in markdown.lines().enumerate() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        match open.take() {
            None if trimmed.starts_with("```") => {
                open = Some((
                    i + 1,
                    trimmed[3..].trim().to_string(),
                    String::new(),
                    indent,
                ))
            }
            None => {}
            Some((l, info, body, _)) if trimmed.starts_with("```") => out.push((l, info, body)),
            Some((l, info, mut body, fence)) => {
                body.push_str(&line[indent.min(fence)..]);
                body.push('\n');
                open = Some((l, info, body, fence));
            }
        }
    }
    out
}

/// Split a command line into words: quotes, backslash escapes outside single quotes, and a
/// `#` at the start of a word ends the line.
fn words(line: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => cur.push(c),
                        None => return Err(format!("unclosed ' in: {line}")),
                    }
                }
            }
            '"' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => cur.push(chars.next().unwrap_or('\\')),
                        Some(c) => cur.push(c),
                        None => return Err(format!("unclosed \" in: {line}")),
                    }
                }
            }
            '\\' => {
                in_word = true;
                cur.push(chars.next().unwrap_or('\\'));
            }
            '#' if !in_word => break,
            c if c.is_whitespace() => {
                if in_word {
                    out.push(std::mem::take(&mut cur));
                    in_word = false;
                }
            }
            c => {
                in_word = true;
                cur.push(c);
            }
        }
    }
    if in_word {
        out.push(cur);
    }
    Ok(out)
}

/// A copy of `templates/` under `dir/templates`.
fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &target);
        } else {
            std::fs::copy(e.path(), target).unwrap();
        }
    }
}

fn check_model_snippet(body: &str) -> Result<(), String> {
    let mut value: serde_json::Value =
        serde_saphyr::from_str(body).map_err(|e| format!("not YAML: {e}"))?;
    let map = value
        .as_object_mut()
        .ok_or("a snippet must be a mapping of model sections")?;
    map.entry("schema").or_insert("8ball/v0".into());
    map.entry("name").or_insert("snippet".into());
    serde_json::from_value::<eightball_model::Model>(value)
        .map(|_| ())
        .map_err(|e| format!("not part of a model: {e}"))
}

fn run_8ball(dir: &Path, args: &[String]) -> Result<String, String> {
    let (args, redirect) = match args.iter().position(|a| a == ">") {
        Some(i) if i + 2 == args.len() => (&args[..i], Some(dir.join(&args[i + 1]))),
        Some(_) => return Err("only `> FILE` at the end is supported".into()),
        None => (args, None),
    };
    // Test fixtures under crates/ and specs/ are read from the repository.
    let args = args.iter().map(|a| match root().join(a) {
        p if (a.starts_with("crates/") || a.starts_with("specs/")) && p.exists() => {
            p.display().to_string()
        }
        _ => a.clone(),
    });
    let out = Command::new(env!("CARGO_BIN_EXE_8ball"))
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(format!("exit {:?}\n{stdout}{stderr}", out.status.code()));
    }
    if let Some(path) = redirect {
        std::fs::write(path, &stdout).map_err(|e| e.to_string())?;
    }
    Ok(format!("{stdout}{stderr}"))
}

fn check_commands(dir: &Path, body: &str) -> Result<(), String> {
    let joined = body.replace("\\\n", " ");
    let mut last: Option<(String, String)> = None;
    for line in joined.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(want) = line.strip_prefix("# =>") {
            let (cmd, output) = last.as_ref().ok_or("`# =>` before any command")?;
            if !output.contains(want.trim()) {
                return Err(format!("`{cmd}`: output lacks `{}`\n{output}", want.trim()));
            }
        } else if line.starts_with('#') {
        } else if let Some(rest) = line.strip_prefix("8ball ") {
            let output = run_8ball(dir, &words(rest)?).map_err(|e| format!("`{line}`: {e}"))?;
            last = Some((line.to_string(), output));
        } else {
            return Err(format!(
                "`{line}`: only `8ball` commands run; mark the block `sh norun REASON`"
            ));
        }
    }
    Ok(())
}

/// Check every block of one page; `dir` is its scratch directory. Returns one message per failure.
fn check_page(markdown: &str, dir: &Path) -> Vec<String> {
    let mut errors = Vec::new();
    let models = dir.join("templates");
    for (line, info, body) in blocks(markdown) {
        let mut parts = info.splitn(2, char::is_whitespace);
        let lang = parts.next().unwrap_or("");
        let rest = parts.next().unwrap_or("").trim();
        let (mark, reason) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let result = match (lang, mark) {
            ("yaml", "") => {
                let path = models.join(format!("doc-example-{line}.8ball.yaml"));
                std::fs::create_dir_all(&models).unwrap();
                std::fs::write(&path, &body).unwrap();
                run_8ball(
                    dir,
                    &[
                        "validate".into(),
                        "--strict".into(),
                        path.display().to_string(),
                    ],
                )
                .map(|_| ())
            }
            ("yaml", "snippet") => check_model_snippet(&body),
            ("yaml", "skip") | ("sh", "norun") if reason.trim().is_empty() => {
                Err(format!("`{lang} {mark}` needs a reason"))
            }
            ("yaml", "skip") | ("sh", "norun") => Ok(()),
            ("sh", "run") => check_commands(dir, &body),
            ("csv" | "json", m) if m.starts_with("file=") => {
                std::fs::write(dir.join(&m[5..]), &body).map_err(|e| e.to_string())
            }
            ("yaml", m) if m.starts_with("file=") => {
                let path = dir.join(&m[5..]);
                std::fs::write(&path, &body)
                    .map_err(|e| e.to_string())
                    .and_then(|()| {
                        run_8ball(
                            dir,
                            &[
                                "validate".into(),
                                "--strict".into(),
                                path.display().to_string(),
                            ],
                        )
                    })
                    .map(|_| ())
            }
            ("yaml" | "sh", _) => Err(format!(
                "unmarked block `{info}`: use yaml, yaml snippet, yaml skip REASON, sh run or sh norun REASON"
            )),
            _ => Ok(()),
        };
        if let Err(e) = result {
            errors.push(format!("line {line} ({info}): {e}"));
        }
    }
    errors
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "8ball-doc-examples-{}-{}",
        std::process::id(),
        name.replace(['/', '\\', '.'], "-")
    ));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&root().join("templates"), &dir.join("templates"));
    dir
}

fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            markdown_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "md") {
            out.push(p);
        }
    }
}

#[test]
fn doc_examples_run() {
    let mut files = Vec::new();
    markdown_files(&root().join("docs/guide"), &mut files);
    markdown_files(&root().join("docs/reference"), &mut files);
    assert!(files.len() > 20, "docs/guide and docs/reference found");
    let errors: Vec<String> = files
        .par_iter()
        .flat_map(|f| {
            let rel = f.strip_prefix(root()).unwrap().display().to_string();
            let dir = scratch(&rel);
            let errors = check_page(&std::fs::read_to_string(f).unwrap(), &dir);
            let _ = std::fs::remove_dir_all(&dir);
            errors
                .into_iter()
                .map(|e| format!("{rel}: {e}"))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(errors.is_empty(), "{}", errors.join("\n\n"));
}

/// Top-level schema properties without a reference page; `schema`, `name` and `description`
/// share `header.md`.
fn missing_reference_pages(keys: &[String], dir: &Path) -> Vec<String> {
    keys.iter()
        .filter(|k| {
            let page = match k.as_str() {
                "schema" | "name" | "description" => "header",
                k => k,
            };
            !dir.join(format!("{page}.md")).exists()
        })
        .cloned()
        .collect()
}

#[test]
fn every_model_section_has_a_reference_page() {
    let schema = eightball_model::json_schema();
    let keys: Vec<String> = schema["properties"]
        .as_object()
        .expect("schema properties")
        .keys()
        .cloned()
        .collect();
    assert!(keys.len() > 10);
    let missing = missing_reference_pages(&keys, &root().join("docs/reference/model"));
    assert!(
        missing.is_empty(),
        "no docs/reference/model page for {missing:?}"
    );
}

#[test]
fn reference_check_fails_on_a_missing_page() {
    let keys = ["inputs".to_string(), "no_such_section".to_string()];
    assert_eq!(
        missing_reference_pages(&keys, &root().join("docs/reference/model")),
        ["no_such_section"]
    );
}

#[test]
fn checker_fails_on_broken_examples() {
    let dir = scratch("unit");
    let page = |s: &str| check_page(s, &dir);
    // A valid model, snippet, command and expected output pass.
    assert_eq!(
        page(
            "```yaml\nschema: 8ball/v0\nname: ok\nassumptions: { a: { dist: { type: uniform, min: 1, max: 2 } } }\nformulas: { b: a * 2 }\noutputs: { b: {} }\n```\n\
             ```yaml snippet\noutputs:\n  profit: { risk: { confidence: 0.95 } }\n```\n\
             ```sh run\n8ball validate templates/futura-apartments.8ball.yaml   # comment\n# => futura\n```\n"
        ),
        Vec::<String>::new()
    );
    // A JSON file block is written before the commands; a specs/ fixture is read from the repo.
    assert_eq!(
        page(
            "```json file=r.json\n{\"hierarchy\": [{\"parent\": \"t\", \"child\": \"a\"}, {\"parent\": \"t\", \"child\": \"b\"}],\n\
             \"series\": [{\"id\": \"a\", \"labels\": [\"p1\"], \"forecast\": [1]}, {\"id\": \"b\", \"labels\": [\"p1\"], \"forecast\": [2]}]}\n```\n\
             ```sh run\n8ball reconcile r.json\n# => \"t\": [3.0]\n\
             8ball import-excel specs/epics/e15-excel-model-import/spike/fixtures/futura-apartments.xlsx -o f.8ball.yaml\n# => 2 converted\n```\n"
        ),
        Vec::<String>::new()
    );
    // A YAML file block is a full model written before the commands; an invalid one fails.
    assert_eq!(
        page(
            "```yaml file=m.8ball.yaml\nschema: 8ball/v0\nname: ok\nassumptions: { a: { dist: { type: uniform, min: 1, max: 2 } } }\nformulas: { b: a * 2 }\noutputs: { b: {} }\n```\n\
             ```sh run\n8ball run m.8ball.yaml --trials 100\n# => b\n```\n"
        ),
        Vec::<String>::new()
    );
    let e = page(
        "```yaml file=bad.8ball.yaml\nschema: 8ball/v0\nname: x\nassumptions:\n  a: { dist: { type: normal, mean: 1, sd: -2 } }\noutputs: { a: {} }\n```\n",
    );
    assert!(e.len() == 1 && e[0].contains("E005"), "{e:?}");
    // An invalid model (negative sd) fails validation.
    let e = page(
        "```yaml\nschema: 8ball/v0\nname: x\nassumptions:\n  a: { dist: { type: normal, mean: 1, sd: -2 } }\noutputs: { a: {} }\n```\n",
    );
    assert!(e.len() == 1 && e[0].contains("E005"), "{e:?}");
    // A misspelt field in a snippet.
    let e = page("```yaml snippet\noutputs:\n  profit: { risk: { confidense: 0.95 } }\n```\n");
    assert!(e.len() == 1 && e[0].contains("confidense"), "{e:?}");
    // A failing command, a missing expected output, an unmarked block, a skip without reason.
    let e = page("```sh run\n8ball run no-such-model.8ball.yaml\n```\n");
    assert!(e.len() == 1 && e[0].contains("no-such-model"), "{e:?}");
    let e = page(
        "```sh run\n8ball validate templates/futura-apartments.8ball.yaml\n# => not in the output\n```\n",
    );
    assert!(e.len() == 1 && e[0].contains("output lacks"), "{e:?}");
    let e = page("```sh\n8ball --version\n```\n```sh norun\nx\n```\n```sh run\nls\n```\n");
    assert_eq!(e.len(), 3, "{e:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn words_split_like_a_shell() {
    assert_eq!(
        words(r#"a 'b c' "d \" e" f\ g # comment"#).unwrap(),
        ["a", "b c", "d \" e", "f g"]
    );
    assert_eq!(words("x --q 'up'").unwrap(), ["x", "--q", "up"]);
    assert!(words("'open").is_err());
}
