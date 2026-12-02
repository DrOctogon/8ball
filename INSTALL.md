# Installing 8ball v1.0.0-rc.1 (draft v1)

This is the draft of v1, a public testing prerelease: [https://github.com/DrOctogon/8ball/releases/tag/v1.0.0-rc.1](https://github.com/DrOctogon/8ball/releases/tag/v1.0.0-rc.1). Features and file formats may still change. Back up important models and inspect results before making decisions from them.

## Desktop app

Download the artifact for your operating system from the [release page](https://github.com/DrOctogon/8ball/releases/tag/v1.0.0-rc.1):

- macOS: `.dmg` (Apple Silicon or Intel) or `.app.tar.gz`
- Windows: `.msi` (reports version 0.99.1, because MSI versions cannot carry `-rc.1`) or setup `.exe`
- Linux: `.AppImage`, `.deb` or `.rpm`

Release-candidate artifacts are unsigned unless the release says otherwise. On macOS, Control-click the app and choose **Open** if Gatekeeper blocks it. On Windows, use **More info → Run anyway** only after verifying that the artifact came from the project's release page.

## CLI archive

Download the archive for your operating system, extract it, and place `8ball` (`8ball.exe` on Windows) on `PATH`.

Verify it:

```sh
8ball --version
8ball validate templates/futura-apartments.8ball.yaml
```

## Build from source

Prerequisites:

- Rust 1.89 or newer
- Node.js 22 and npm
- Tauri 2 platform prerequisites for desktop builds
- Python 3.9+ only if building the Python package

```sh
git clone https://github.com/DrOctogon/8ball.git
cd 8ball
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0
cargo build --release -p eightball-cli
```

The CLI is `target/release/8ball`.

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

With Ollama:

```sh
ollama serve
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
- call a live market-data connector; or
- use a local AI server whose own model is not installed.

## Uninstall

Remove the application or binary normally. Optional cached Chronos weights and credentials are not deleted automatically; remove them first with `8ball models remove chronos-bolt` and `8ball credentials delete <provider>`.
