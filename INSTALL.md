# Installing 8ball v1.0.0-rc.1

The source is versioned `1.0.0-rc.1`, but no release has been published from this checkout. Use a source build today. Unreleased panel/backtest/reconciliation/metrics features are on `v2`; see the [v2 guide](docs/v2.md). Back up important models and inspect results before using them for decisions.

## Planned desktop artifacts

Once a release is published, the intended download formats are:

- macOS: `.dmg`
- Windows: `.msi` or setup `.exe`
- Linux: `.AppImage` or `.deb`

Release-candidate artifacts are unsigned unless the release says otherwise. On macOS, Control-click the app and choose **Open** if Gatekeeper blocks it. On Windows, use **More info → Run anyway** only after verifying that the artifact came from the project's release page.

## Planned CLI archive

Once published, extract the archive for your operating system and place `8ball` (`8ball.exe` on Windows) on `PATH`. Until then, use the source build below.

Verify it:

```sh
8ball --version
```

## Build from source

Prerequisites:

- Rust 1.89 or newer
- Node.js 22 and npm for the desktop frontend
- Tauri 2 platform prerequisites for desktop builds
- Python 3.9+ only if building the Python package

```sh
# Run from the repository root of your local source copy.
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0
cargo build --locked --release -p eightball-cli
```

The CLI is `target/release/8ball` (`8ball.exe` on Windows). Add its directory to `PATH` or call it by that path. From the source checkout, verify a bundled model with `8ball validate templates/futura-apartments.8ball.yaml`.

The current branch controls available features; a `1.0.0-rc.1` version string does not mean an unreleased `v2` checkout has been published. A future repository URL should be configured before adding clone/download instructions.

Desktop:

```sh
cd apps/desktop
npm ci
npm run tauri build
```

## Python package

Build and install from source:

```sh
python -m venv .venv
. .venv/bin/activate              # Windows: .venv\Scripts\activate
pip install maturin
cd python
maturin develop --release
python -c "import eightball; print(eightball.__version__)"
```

## Optional Chronos-Bolt model

Classical forecasting works offline with no model download. Chronos-Bolt requires an explicit one-time download of about 35 MB:

```sh
8ball models status
8ball models install chronos-bolt
8ball models status
```

8ball verifies the pinned file's SHA-256 before installing it in the user cache. Remove it with:

```sh
8ball models remove chronos-bolt
```

## Local AI

Start `ollama serve` in a separate terminal, then run:

```sh
ollama pull qwen2.5:3b
8ball ask "Build a simple profit model" --llm ollama:qwen2.5:3b -o profit.8ball.yaml
```

A 3B-or-larger instruct model is recommended. Local model availability and quality are controlled by the local server, not 8ball.

## Cloud and connector credentials

Store a key in the OS credential store:

```sh
8ball credentials set openai
8ball credentials status
```

The command reads the secret without echoing it. Environment variables such as `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, and connector-specific API keys override stored values for CI/headless use.

## MCP server

The server communicates over standard input/output:

```sh
8ball mcp
```

Example client configuration:

```json
{
  "mcpServers": {
    "8ball": { "command": "8ball", "args": ["mcp"] }
  }
}
```

## Offline use

Validation, simulation, optimization, classical forecasting, reports, history, desktop authoring, CLI, MCP, and Python run without network access. Network access occurs only when you explicitly:

- install Chronos-Bolt weights;
- use a cloud AI provider;
- call a live data connector, including an explicit metrics query; or
- send a request to the configured local AI endpoint.

LLM downloads are managed by the local server/operator. 8ball does not implicitly pull Ollama weights. Local reconciliation and forecasting do not contact a TSDB or LLM.

## Uninstall

Remove the application or binary normally. Optional cached Chronos weights and credentials are not deleted automatically; remove them first with `8ball models remove chronos-bolt` and `8ball credentials delete <provider>`.
