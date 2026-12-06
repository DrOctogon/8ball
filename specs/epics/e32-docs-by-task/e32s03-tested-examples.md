# Story e32s03: Tested doc examples

**type:** test · **risk:** P2 (3 BCPs) · **context:** docs, cli, ci

**Context:** Examples in docs drift from the code. The scope's success criterion: every doc code example
runs in CI.

## Requirements

#### ADDED: `crates/eightball-cli/tests/doc_examples.rs`

- Reads every Markdown file under docs/guide and docs/reference and checks its fenced blocks by info string:
  - ```` ```yaml ````: a full model; must pass `8ball validate --strict` (written next to a copy of `templates/`).
  - ```` ```yaml snippet ````: part of a model; its keys are merged into `schema: 8ball/v0, name: snippet` and
    the result must deserialize as a model (unknown or misspelt fields fail).
  - ```` ```yaml skip <reason> ```` and ```` ```sh norun <reason> ````: not run; the reason is required.
  - ```` ```sh run ````: each `8ball …` command (with `\` continuations, quotes, `> FILE` redirection and
    trailing `#` comments) runs in a per-page temp directory holding a copy of `templates/` and must exit 0;
    a following `# => text` line requires `text` in its output.
  - ```` ```csv file=NAME ````: written as NAME into the page's temp directory before its commands run.
  - A ```` ```sh ```` or ```` ```yaml ```` block without one of these markers fails the test.
- Unit tests show the checker fails on a broken model, a failing command and a missing expected output.

#### MODIFIED: `.github/workflows/ci.yml`

- A named step runs `cargo test -p eightball-cli --test doc_examples` in the `rust` job on Linux.

## Steps

See `e32s03-tasks.yaml`.

## Acceptance

- The checker passes on the docs and its unit tests prove it fails on broken examples.

## Out of scope

- Running Python, R or JSON examples (they stay illustrative).
