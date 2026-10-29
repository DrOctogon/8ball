# Contributing

8ball welcomes focused bug reports, documentation fixes, test cases, and small implementation changes.

## Before opening an issue

- Search existing issues.
- Include the 8ball version and operating system.
- Reduce model problems to the smallest `.8ball.yaml` that reproduces them.
- Remove proprietary data and secrets.
- State the expected and actual result.

Use private vulnerability reporting for security issues; see [SECURITY.md](SECURITY.md).

## Development setup

```sh
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0
cargo test --workspace
cd apps/desktop
npm ci
npm run build
```

Rust 1.89 is the minimum supported compiler. Node 22 is used in CI.

## Required checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p eightball-cli -- validate --strict templates/*.8ball.yaml
cargo deny check advisories licenses bans sources
cd apps/desktop && npm run build && npx playwright test
```

Python:

```sh
python -m venv python/.venv
. python/.venv/bin/activate
pip install maturin pytest
cd python
maturin develop
pytest -q tests
```

## Dependency policy

Only permissively licensed dependencies are accepted for v1. `cargo deny` is the enforced license/source gate. Avoid new dependencies when the standard library or an existing workspace dependency is enough.

## Design rules

- Preserve deterministic runs for a fixed model, seed, and sampling method.
- Keep models human-readable and backward-compatible within `8ball/v0`.
- Keep local execution the default. Cloud features must be explicit opt-in.
- Validate untrusted files, model responses, and downloaded artifacts at their boundary.
- Add a focused test for new non-trivial logic.
- Do not claim product parity without a reproducible oracle or source workbook.

## Pull requests

Keep each pull request narrow. Explain user impact, tests run, known limits, and any format or compatibility changes. Do not include generated build output, downloaded model weights, credentials, or vendor reference files that cannot be redistributed.
