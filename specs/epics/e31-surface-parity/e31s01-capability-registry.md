# Story e31s01: Capability registry and its checker

**type:** test · **risk:** P2 (3 BCP, CI gate) · **context:** cli, mcp, py, r, desktop

**Context:** v5 constraint: every capability reachable from the model file, CLI, MCP, Python, R and
desktop, enforced by e31's parity check. Today parity is checked only between MCP tools and Python
(`python/tests/test_api.py::test_interface_parity_with_mcp`).

## Requirements

#### ADDED: `specs/parity.yaml`

- Next to the scope that states the constraint: a list of `capabilities`, each with `id`, `title` and one
  value per surface — `model_file`, `cli`, `mcp`, `python`, `r`, `desktop`. A value is an entry point (or a
  list of them), `n/a: <reason>` (the surface does not apply, e.g. keychain or LAN sharing outside the CLI and
  desktop) or `gap: <reason>` (should exist, not built yet; the reason names the follow-up).
- Entry points per surface:
  - `model_file`: a dotted path in the model JSON Schema (`scenarios`, `data.fetch`, `optimize.objectives`).
  - `cli`: subcommand words, then optional flags (`data refresh`, `report --pdf`); an entry covers the
    subcommands below it (`fetch` covers `fetch fred`).
  - `mcp`, `python`, `r`: a name with optional parameters, `write_report(pdf)`, `Model.report(pdf)`,
    `eb_report(file)`.
  - `desktop`: `view:<id>` (a view of App.tsx's `View` type), `command:<id>` (a command palette entry),
    `tauri:<command>` (registered in src-tauri and invoked from the UI) or `engine:<tool>` (an engine tool the
    UI calls through `engine_call`).

#### ADDED: checker (`crates/eightball-cli/src/parity.rs`, a test module of the `8ball` binary)

Fails with one line per problem when:

- (a) a CLI subcommand (clap introspection of `Cli::command()`, leaves) or an MCP tool
  (`eightball_mcp::tools()`) is not in the registry;
- (b) an entry point does not exist: CLI subcommands and flags (clap), MCP tools and their `inputSchema`
  properties, Python names in `__all__` defined in `python/eightball/__init__.py` (methods inside their class,
  parameters in the signature), R functions exported in `NAMESPACE` and defined in `R/` (parameters in the
  formals), desktop markers as above, model-file paths in `eightball_model`'s JSON Schema;
- (c) a surface is missing, or `n/a:`/`gap:` has no reason; ids are unique.

Static text checks are used for Python, R and desktop so the check runs in the Rust job without building them.

## Steps

See `e31s01-tasks.yaml`.

## Acceptance

- `cargo test -p eightball-cli --bin 8ball parity` passes on the real registry.
- Unit tests on a synthetic registry and synthetic surfaces fail for (a), (b) on every surface and (c).

## Out of scope

- Behavioural equality between surfaces (the existing per-surface tests compare results).
