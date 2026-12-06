//! The capability registry check (`specs/parity.yaml`, e31): every CLI subcommand and MCP tool is
//! in the registry, every entry point it names exists on its surface, and every surface has an entry
//! point or an `n/a:`/`gap:` reason. The CLI is read by clap introspection, MCP from its tool list and
//! the model file from its JSON Schema; Python, R and the desktop are read as source text, so the
//! check runs in the Rust CI job without their toolchains.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

const SURFACES: [&str; 6] = ["model_file", "cli", "mcp", "python", "r", "desktop"];

/// What exists on each surface.
struct Surfaces {
    cli: clap::Command,
    mcp_tools: Vec<Value>,
    model_schema: Value,
    /// `python/eightball/__init__.py`.
    python: String,
    r_namespace: String,
    /// Every `R/*.R` file of the R package.
    r_source: String,
    /// `apps/desktop/src/App.tsx`.
    desktop_app: String,
    /// Every `.ts`/`.tsx` file under `apps/desktop/src`.
    desktop_src: String,
    /// `apps/desktop/src-tauri/src/lib.rs`.
    desktop_tauri: String,
}

/// One line per problem; empty when the registry and the surfaces agree.
fn check(registry: &Value, s: &Surfaces) -> Vec<String> {
    let Some(caps) = registry.get("capabilities").and_then(Value::as_array) else {
        return vec!["registry: no `capabilities` list".into()];
    };
    let mut errors = vec![];
    let mut ids = HashSet::new();
    let mut cli_paths = vec![];
    let mut mcp_names = HashSet::new();
    for cap in caps {
        let id = cap.get("id").and_then(Value::as_str).unwrap_or("?");
        if !ids.insert(id) {
            errors.push(format!("{id}: duplicate id"));
        }
        if cap
            .get("title")
            .and_then(Value::as_str)
            .is_none_or(str::is_empty)
        {
            errors.push(format!("{id}: no title"));
        }
        for surface in SURFACES {
            let entries: Vec<&str> = match cap.get(surface) {
                None | Some(Value::Null) => {
                    errors.push(format!(
                        "{id}.{surface}: missing; give an entry point, \"n/a: <reason>\" or \"gap: <reason>\""
                    ));
                    continue;
                }
                Some(Value::String(v)) => vec![v.as_str()],
                Some(Value::Array(a)) if !a.is_empty() && a.iter().all(Value::is_string) => {
                    a.iter().filter_map(Value::as_str).collect()
                }
                Some(other) => {
                    errors.push(format!(
                        "{id}.{surface}: expected an entry point or a list of them, got {other}"
                    ));
                    continue;
                }
            };
            for e in &entries {
                if let Some(reason) = e.strip_prefix("n/a:").or_else(|| e.strip_prefix("gap:")) {
                    if reason.trim().is_empty() {
                        errors.push(format!("{id}.{surface}: `{e}` gives no reason"));
                    }
                    if entries.len() > 1 {
                        errors.push(format!(
                            "{id}.{surface}: `{e}` must be the surface's only value"
                        ));
                    }
                    continue;
                }
                let found = match surface {
                    "model_file" => check_model_file(&s.model_schema, e),
                    "cli" => check_cli(&s.cli, e),
                    "mcp" => check_mcp(&s.mcp_tools, e),
                    "python" => check_python(&s.python, e),
                    "r" => check_r(&s.r_namespace, &s.r_source, e),
                    _ => check_desktop(s, e),
                };
                if let Err(why) = found {
                    errors.push(format!("{id}.{surface}: `{e}` {why}"));
                }
                match surface {
                    "cli" => cli_paths.push(cli_path(e)),
                    "mcp" => {
                        mcp_names.insert(split_call(e).map_or("", |(name, _)| name));
                    }
                    _ => {}
                }
            }
        }
    }
    for leaf in cli_leaves(&s.cli, "") {
        let covered = cli_paths
            .iter()
            .any(|p| leaf == *p || leaf.starts_with(&format!("{p} ")));
        if !covered {
            errors.push(format!("cli: `8ball {leaf}` is not in the registry"));
        }
    }
    for tool in &s.mcp_tools {
        let name = tool["name"].as_str().unwrap_or("?");
        if !mcp_names.contains(name) {
            errors.push(format!("mcp: tool `{name}` is not in the registry"));
        }
    }
    errors
}

/// `name` or `name(param, param)`.
fn split_call(e: &str) -> Result<(&str, Vec<&str>), String> {
    match e.split_once('(') {
        None => Ok((e.trim(), vec![])),
        Some((name, rest)) => {
            let inner = rest.strip_suffix(')').ok_or("has an unclosed `(`")?;
            let params = inner
                .split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .collect();
            Ok((name.trim(), params))
        }
    }
}

/// The subcommand words of a CLI entry (before its first flag).
fn cli_path(e: &str) -> String {
    e.split_whitespace()
        .take_while(|w| !w.starts_with("--"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn cli_leaves(c: &clap::Command, prefix: &str) -> Vec<String> {
    let mut out = vec![];
    for sub in c.get_subcommands().filter(|s| s.get_name() != "help") {
        let path = if prefix.is_empty() {
            sub.get_name().to_string()
        } else {
            format!("{prefix} {}", sub.get_name())
        };
        if sub.has_subcommands() {
            out.extend(cli_leaves(sub, &path));
        } else {
            out.push(path);
        }
    }
    out
}

fn check_cli(root: &clap::Command, e: &str) -> Result<(), String> {
    let mut c = root;
    for word in e.split_whitespace() {
        if let Some(flag) = word.strip_prefix("--") {
            if !c.get_arguments().any(|a| a.get_long() == Some(flag)) {
                return Err(format!("has no flag --{flag}"));
            }
        } else {
            c = c
                .find_subcommand(word)
                .ok_or_else(|| format!("is not a subcommand (`{word}`)"))?;
        }
    }
    Ok(())
}

fn check_mcp(tools: &[Value], e: &str) -> Result<(), String> {
    let (name, params) = split_call(e)?;
    let tool = tools
        .iter()
        .find(|t| t["name"] == name)
        .ok_or("is not an MCP tool")?;
    for p in params {
        if tool["inputSchema"]["properties"].get(p).is_none() {
            return Err(format!("has no input property `{p}`"));
        }
    }
    Ok(())
}

/// Identifier-like words of a signature: parameter names, types and defaults.
fn words(sig: &str) -> HashSet<&str> {
    sig.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
        .filter(|w| !w.is_empty())
        .collect()
}

/// The text between the `(` that ends `head` and its matching `)`.
fn signature<'a>(text: &'a str, head: &str) -> Option<&'a str> {
    let start = text.find(head)? + head.len();
    let mut depth = 1;
    for (i, ch) in text[start..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[start..start + i]);
                }
            }
            _ => {}
        }
    }
    None
}

fn check_params(sig: &str, params: &[&str]) -> Result<(), String> {
    let have = words(sig);
    match params.iter().find(|p| !have.contains(**p)) {
        Some(p) => Err(format!("has no parameter `{p}`")),
        None => Ok(()),
    }
}

/// The body of a top-level `class name` (after a newline): its lines up to the next top-level
/// statement.
fn python_class(src: &str, name: &str) -> Option<String> {
    let mut lines = src.lines().skip_while(|l| {
        !(l.starts_with(&format!("class {name}(")) || l.starts_with(&format!("class {name}:")))
    });
    lines.next()?;
    let body: Vec<&str> = lines
        .take_while(|l| l.trim().is_empty() || l.starts_with(char::is_whitespace))
        .collect();
    Some(format!("\n{}", body.join("\n")))
}

fn check_python(src: &str, e: &str) -> Result<(), String> {
    let (name, params) = split_call(e)?;
    let exported: HashSet<&str> = block(src, "__all__ = [", "]")
        .split(',')
        .map(|w| w.trim().trim_matches('"'))
        .collect();
    let (top, method) = match name.split_once('.') {
        Some((class, m)) => (class, Some(m)),
        None => (name, None),
    };
    if !exported.contains(top) {
        return Err("is not in eightball.__all__".into());
    }
    let sig = match method {
        None if params.is_empty() && python_class(src, top).is_some() => return Ok(()),
        None => signature(src, &format!("\ndef {top}(")).map(str::to_string),
        Some(m) => {
            let body = python_class(src, top).ok_or("names a class that is not defined")?;
            signature(&body, &format!("\n    def {m}(")).map(str::to_string)
        }
    };
    check_params(&sig.ok_or("is not defined")?, &params)
}

fn check_r(namespace: &str, source: &str, e: &str) -> Result<(), String> {
    let (name, params) = split_call(e)?;
    if !namespace
        .lines()
        .any(|l| l.trim() == format!("export({name})"))
    {
        return Err("is not exported in NAMESPACE".into());
    }
    let sig = signature(source, &format!("{name} <- function(")).ok_or("is not defined in R/")?;
    check_params(sig, &params)
}

/// The text between `start` and the next `end`.
fn block<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    text.find(start).map_or("", |i| {
        let rest = &text[i + start.len()..];
        &rest[..rest.find(end).unwrap_or(rest.len())]
    })
}

fn check_desktop(s: &Surfaces, e: &str) -> Result<(), String> {
    let called = |name: &str| s.desktop_src.contains(&format!("(\"{name}\""));
    match e.split_once(':') {
        Some(("view", id)) => block(&s.desktop_app, "type View =", ";")
            .contains(&format!("\"{id}\""))
            .then_some(())
            .ok_or_else(|| "is not a view of App.tsx's `View` type".into()),
        Some(("command", id)) => s
            .desktop_app
            .contains(&format!("{{ id: \"{id}\", label:"))
            .then_some(())
            .ok_or_else(|| "is not an App.tsx command or view id".into()),
        Some(("tauri", cmd)) => {
            let registered = s
                .desktop_tauri
                .split("generate_handler![")
                .skip(1)
                .any(|b| {
                    b[..b.find(']').unwrap_or(b.len())]
                        .split(|c: char| c == ',' || c.is_whitespace())
                        .any(|h| h.trim_start_matches("commands::") == cmd)
                });
            if !registered {
                Err("is not a registered Tauri command".into())
            } else if !called(cmd) {
                Err("is registered but the UI never invokes it".into())
            } else {
                Ok(())
            }
        }
        Some(("engine", tool)) => {
            if !block(&s.desktop_tauri, "ENGINE_TOOLS: &[&str] = &[", "]")
                .contains(&format!("\"{tool}\""))
            {
                Err("is not in the app's ENGINE_TOOLS".into())
            } else if !called(tool) {
                Err("is allowed but the UI never calls it".into())
            } else {
                Ok(())
            }
        }
        _ => Err("must start with view:, command:, tauri: or engine:".into()),
    }
}

/// A dotted path through the JSON Schema: `$ref`, `anyOf`/`oneOf`/`allOf` and map values
/// (`additionalProperties`) are followed without consuming a segment.
fn schema_has(schema: &Value, node: &Value, path: &[&str], depth: usize) -> bool {
    if path.is_empty() {
        return true;
    }
    if depth > 32 {
        return false;
    }
    if let Some(r) = node.get("$ref").and_then(Value::as_str) {
        let target = r
            .strip_prefix("#/$defs/")
            .and_then(|d| schema["$defs"].get(d));
        return target.is_some_and(|t| schema_has(schema, t, path, depth + 1));
    }
    let alternatives = ["anyOf", "oneOf", "allOf"]
        .iter()
        .filter_map(|k| node.get(*k).and_then(Value::as_array))
        .flatten();
    let next = node
        .get("properties")
        .and_then(|p| p.get(path[0]))
        .map(|p| (p, &path[1..]));
    alternatives
        .map(|n| (n, path))
        .chain(next)
        .chain(
            node.get("additionalProperties")
                .filter(|v| v.is_object())
                .map(|n| (n, path)),
        )
        .any(|(n, p)| schema_has(schema, n, p, depth + 1))
}

fn check_model_file(schema: &Value, e: &str) -> Result<(), String> {
    let path: Vec<&str> = e.split('.').collect();
    schema_has(schema, schema, &path, 0)
        .then_some(())
        .ok_or_else(|| "is not a path in the model JSON Schema".into())
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The concatenated text of every file under `dir` with one of `extensions`.
fn read_tree(dir: &Path, extensions: &[&str]) -> String {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.expect("dir entry").path())
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|p| {
            if p.is_dir() {
                read_tree(p, extensions)
            } else if p
                .extension()
                .is_some_and(|x| extensions.iter().any(|e| x == *e))
            {
                read(p)
            } else {
                String::new()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn real_surfaces() -> Surfaces {
    let root = repo();
    Surfaces {
        cli: <super::Cli as clap::CommandFactory>::command(),
        mcp_tools: eightball_mcp::tools(),
        model_schema: serde_json::to_value(eightball_model::json_schema()).expect("schema"),
        python: read(&root.join("python/eightball/__init__.py")),
        r_namespace: read(&root.join("integrations/r/eightball/NAMESPACE")),
        r_source: read_tree(&root.join("integrations/r/eightball/R"), &["R"]),
        desktop_app: read(&root.join("apps/desktop/src/App.tsx")),
        desktop_src: read_tree(&root.join("apps/desktop/src"), &["ts", "tsx"]),
        desktop_tauri: read(&root.join("apps/desktop/src-tauri/src/lib.rs")),
    }
}

const SURFACE_NAMES: [&str; 6] = ["Model file", "CLI", "MCP", "Python", "R", "Desktop"];

/// docs/parity.md: the table of entry points, then the reasons of every `n/a` and `gap`.
fn markdown(registry: &Value) -> String {
    let mut out = String::from(
        "# Surface parity\n\n\
         <!-- Generated from specs/parity.yaml by `EIGHTBALL_WRITE_PARITY=1 cargo test -p eightball-cli --bin 8ball parity`; do not edit. -->\n\n\
         Every capability of 8ball and its entry point on each surface: the model file (a section or field), the \
         `8ball` command line, the MCP server (`8ball mcp`; `8ball serve` offers the same tools to the Excel add-in), \
         the Python package, the R package and the desktop app (a view, a command palette entry, or the app command \
         or engine tool the UI calls). *n/a* marks a surface where the capability does not apply and **gap** one \
         where it should exist and does not yet; the reasons follow the table. The registry is \
         [specs/parity.yaml](../specs/parity.yaml); CI checks that every entry point exists and that every CLI \
         command and MCP tool is listed.\n\n",
    );
    out.push_str(&format!("| Capability | {} |\n", SURFACE_NAMES.join(" | ")));
    out.push_str(&format!("|---|{}\n", "---|".repeat(SURFACES.len())));
    let caps = registry["capabilities"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let values = |cap: &Value, surface: &str| -> Vec<String> {
        match &cap[surface] {
            Value::Array(a) => a
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
            Value::String(v) => vec![v.clone()],
            _ => vec![],
        }
    };
    let mut reasons = vec![];
    for cap in &caps {
        let title = cap["title"].as_str().unwrap_or("?");
        let mut cells = vec![];
        let mut why = vec![];
        for (surface, name) in SURFACES.iter().zip(SURFACE_NAMES) {
            let v = values(cap, surface);
            if let Some(r) = v.first().and_then(|e| e.strip_prefix("n/a:")) {
                cells.push("*n/a*".to_string());
                why.push(format!("{name} n/a: {}", r.trim()));
            } else if let Some(r) = v.first().and_then(|e| e.strip_prefix("gap:")) {
                cells.push("**gap**".to_string());
                why.push(format!("{name} **gap**: {}", r.trim()));
            } else {
                cells.push(
                    v.iter()
                        .map(|e| format!("`{e}`"))
                        .collect::<Vec<_>>()
                        .join(", "),
                );
            }
        }
        out.push_str(&format!("| {title} | {} |\n", cells.join(" | ")));
        if !why.is_empty() {
            reasons.push(format!("- **{title}**\n  - {}\n", why.join("\n  - ")));
        }
    }
    out.push_str("\n## Not applicable and gaps\n\n");
    out.push_str(&reasons.concat());
    out
}

fn registry(text: &str) -> Value {
    serde_saphyr::from_str(text).expect("registry YAML")
}

#[test]
fn parity_registry_matches_every_surface() {
    let errors = check(
        &registry(&read(&repo().join("specs/parity.yaml"))),
        &real_surfaces(),
    );
    assert!(
        errors.is_empty(),
        "specs/parity.yaml disagrees with the surfaces:\n{}",
        errors.join("\n")
    );
}

#[test]
fn parity_docs_table_is_current() {
    let path = repo().join("docs/parity.md");
    let generated = markdown(&registry(&read(&repo().join("specs/parity.yaml"))));
    if std::env::var_os("EIGHTBALL_WRITE_PARITY").is_some() {
        std::fs::write(&path, &generated).expect("write docs/parity.md");
    }
    let committed = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        committed == generated,
        "docs/parity.md is stale: run `EIGHTBALL_WRITE_PARITY=1 cargo test -p eightball-cli --bin 8ball parity`"
    );
}

mod synthetic {
    use super::*;
    use clap::{Arg, Command};
    use serde_json::json;

    fn surfaces() -> Surfaces {
        Surfaces {
            cli: Command::new("8ball")
                .subcommand(Command::new("run").arg(Arg::new("seed").long("seed")))
                .subcommand(
                    Command::new("data")
                        .subcommand(Command::new("refresh"))
                        .subcommand(Command::new("sources")),
                ),
            mcp_tools: vec![
                json!({ "name": "run_simulation", "inputSchema": { "properties": { "seed": {} } } }),
            ],
            model_schema: json!({
                "properties": {
                    "settings": { "$ref": "#/$defs/Settings" },
                    "data": { "type": "object", "additionalProperties": { "$ref": "#/$defs/DataSource" } }
                },
                "$defs": {
                    "Settings": { "properties": { "seed": {} } },
                    "DataSource": { "anyOf": [{ "properties": { "fetch": {} } }, { "type": "null" }] }
                }
            }),
            python: "__all__ = [\n    \"Model\", \"fetch\",\n]\n\nclass Model:\n    def run(self, trials=None,\n            seed=None):\n        pass\n\n\ndef fetch(source, output):\n    pass\n".into(),
            r_namespace: "export(eb_run)\n".into(),
            r_source: "eb_run <- function(model, seed = NULL) {\n}\n".into(),
            desktop_app: "type View = \"distribution\" | \"sources\";\nconst c = [{ id: \"run\", label: \"Run\" }];\n".into(),
            desktop_src: "invoke<X>(\"refresh_data\", {}); api.engineCall<Y>(\"run_simulation\", {});".into(),
            desktop_tauri: "pub const ENGINE_TOOLS: &[&str] = &[\n    \"run_simulation\",\n];\n.invoke_handler(tauri::generate_handler![\n    commands::refresh_data,\n])".into(),
        }
    }

    const REGISTRY: &str = r#"
capabilities:
  - id: run
    title: Run
    model_file: settings.seed
    cli: run --seed
    mcp: run_simulation(seed)
    python: Model.run(seed)
    r: eb_run(seed)
    desktop: [command:run, view:distribution, engine:run_simulation]
  - id: refresh
    title: Refresh
    model_file: data.fetch
    cli: data refresh
    mcp: "gap: no tool yet"
    python: fetch(source)
    r: "n/a: not for R"
    desktop: tauri:refresh_data
  - id: sources
    title: Sources
    model_file: "n/a: a catalog"
    cli: data sources
    mcp: "n/a: none"
    python: Model
    r: "n/a: none"
    desktop: view:sources
"#;

    fn errors_with(edit: impl FnOnce(&mut Value)) -> Vec<String> {
        let mut r = registry(REGISTRY);
        edit(&mut r);
        check(&r, &surfaces())
    }

    #[test]
    fn parity_markdown_lists_entries_and_reasons() {
        let md = markdown(&registry(REGISTRY));
        assert!(md.contains("| Run | `settings.seed` | `run --seed` | `run_simulation(seed)` | `Model.run(seed)` | `eb_run(seed)` | `command:run`, `view:distribution`, `engine:run_simulation` |\n"), "{md}");
        assert!(md.contains("| Refresh | `data.fetch` | `data refresh` | **gap** | `fetch(source)` | *n/a* | `tauri:refresh_data` |\n"), "{md}");
        assert!(
            md.contains("- **Refresh**\n  - MCP **gap**: no tool yet\n  - R n/a: not for R\n"),
            "{md}"
        );
        assert!(!md.contains("- **Run**"), "{md}");
    }

    #[test]
    fn parity_synthetic_registry_passes() {
        assert_eq!(errors_with(|_| {}), Vec::<String>::new());
    }

    #[test]
    fn parity_fails_when_a_cli_subcommand_is_not_in_the_registry() {
        let errors = errors_with(|r| {
            r["capabilities"].as_array_mut().unwrap().remove(2);
        });
        assert_eq!(errors, ["cli: `8ball data sources` is not in the registry"]);
    }

    #[test]
    fn parity_fails_when_an_mcp_tool_is_not_in_the_registry() {
        let mut s = surfaces();
        s.mcp_tools
            .push(json!({ "name": "optimize", "inputSchema": {} }));
        assert_eq!(
            check(&registry(REGISTRY), &s),
            ["mcp: tool `optimize` is not in the registry"]
        );
    }

    #[test]
    fn parity_fails_when_an_entry_point_does_not_exist_on_any_surface() {
        let cases = [
            (
                "model_file",
                "settings.trials",
                "not a path in the model JSON Schema",
            ),
            ("model_file", "nope", "not a path in the model JSON Schema"),
            ("cli", "run --trials", "no flag --trials"),
            ("cli", "walk", "not a subcommand"),
            (
                "mcp",
                "run_simulation(trials)",
                "no input property `trials`",
            ),
            ("mcp", "simulate", "not an MCP tool"),
            ("python", "Model.run(nope)", "no parameter `nope`"),
            ("python", "Model.walk", "not defined"),
            ("python", "Result.run", "not in eightball.__all__"),
            ("python", "fetch(nope)", "no parameter `nope`"),
            ("r", "eb_run(nope)", "no parameter `nope`"),
            ("r", "eb_walk", "not exported in NAMESPACE"),
            ("desktop", "view:tornado", "not a view"),
            ("desktop", "command:stop", "not an App.tsx command"),
            (
                "desktop",
                "tauri:optimize",
                "not a registered Tauri command",
            ),
            (
                "desktop",
                "engine:optimize",
                "not in the app's ENGINE_TOOLS",
            ),
            ("desktop", "sheet", "must start with view:"),
        ];
        for (surface, entry, why) in cases {
            let errors = errors_with(|r| r["capabilities"][0][surface] = json!(entry));
            // Besides the entry's own error, a CLI entry that is gone leaves `8ball run` uncovered.
            let (own, rest): (Vec<_>, Vec<_>) = errors
                .iter()
                .partition(|e| e.starts_with(&format!("run.{surface}: `{entry}`")));
            assert!(
                own.len() == 1
                    && own[0].contains(why)
                    && rest.iter().all(|e| e.ends_with("is not in the registry")),
                "{surface} {entry}: {errors:?}"
            );
        }
        // The R function must also be defined, the Tauri command and the engine tool called.
        let mut s = surfaces();
        s.r_source.clear();
        s.desktop_src = s
            .desktop_src
            .replace("refresh_data", "x")
            .replace("run_simulation", "y");
        let errors = check(&registry(REGISTRY), &s);
        assert!(
            errors.iter().any(|e| e.contains("not defined in R/")),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|e| e.contains("never invokes it")),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|e| e.contains("never calls it")),
            "{errors:?}"
        );
    }

    #[test]
    fn parity_fails_when_a_surface_has_neither_an_entry_point_nor_a_reason() {
        let errors = errors_with(|r| {
            r["capabilities"][0].as_object_mut().unwrap().remove("r");
        });
        assert_eq!(errors.len(), 1);
        assert!(errors[0].starts_with("run.r: missing"), "{errors:?}");
        for empty in ["n/a:", "gap:  "] {
            let errors = errors_with(|r| r["capabilities"][1]["r"] = json!(empty));
            assert_eq!(errors, [format!("refresh.r: `{empty}` gives no reason")]);
        }
        let errors = errors_with(|r| r["capabilities"][0]["r"] = json!(["eb_run", "n/a: also"]));
        assert_eq!(
            errors,
            ["run.r: `n/a: also` must be the surface's only value"]
        );
        let errors = errors_with(|r| r["capabilities"][1]["id"] = json!("run"));
        assert_eq!(errors, ["run: duplicate id"]);
    }
}
