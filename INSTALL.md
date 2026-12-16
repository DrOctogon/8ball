# Installing 8ball v7.0.0-rc.3 (draft v7)

`v7.0.0-rc.3` is the third draft of v7, published as an unsigned testing prerelease; features and file formats may still change: [https://github.com/DrOctogon/8ball/releases/tag/v7.0.0-rc.3](https://github.com/DrOctogon/8ball/releases/tag/v7.0.0-rc.3).

## Desktop installers

Download from the release page:

- macOS: `.dmg` (Apple Silicon or Intel) or `.app.tar.gz`
- Windows: `.msi` or setup `.exe` (the MSI reports version 6.99.3, because MSI versions cannot carry `-rc.3`; it upgrades over the earlier drafts (6.99.2, 6.99.1, 5.99.1, 4.99.1, 3.99.x, 2.99.x, 1.99.1, 0.99.1))
- Linux: `.AppImage`, `.deb` or `.rpm`

Release-candidate artifacts are unsigned unless the release says otherwise. On macOS, open the app once, then choose **Open Anyway** in System Settings → Privacy & Security. If macOS says the app "is damaged" (7.0.0-rc.3 and earlier, which were not sealed), run `xattr -dr com.apple.quarantine /Applications/8ball.app` after verifying the download came from the project's release page. On Windows, use **More info → Run anyway** only after verifying that the artifact came from the project's release page.

## CLI archive

Download `8ball-7.0.0-rc.3-<platform>` (`linux-x86_64`, `macos-aarch64`, `macos-x86_64` or `windows-x86_64`) from the release page, extract it, and place `8ball` (`8ball.exe` on Windows) on `PATH`.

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
git clone https://github.com/DrOctogon/8ball.git
cd 8ball
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0
cargo build --locked --release -p eightball-cli
```

The CLI is `target/release/8ball` (`8ball.exe` on Windows). Add its directory to `PATH` or call it by that path. From the source checkout, verify a bundled model with `8ball validate templates/futura-apartments.8ball.yaml`.

A source build of the default branch matches the published draft v7; later commits may add unreleased features.

Desktop:

```sh
cd apps/desktop
npm ci
npm run tauri build
```

## Python package

Install a wheel from the release page (abi3, Python ≥ 3.9; Linux wheels need glibc ≥ 2.28):

```sh
pip install eightball-7.0.0rc3-<tag>.whl
```

Or build and install from source:

```sh
python -m venv .venv
. .venv/bin/activate              # Windows: .venv\Scripts\activate
pip install maturin
cd python
maturin develop --release
python -c "import eightball; print(eightball.__version__)"
```

## R package

The `eightball` R package (R ≥ 4.0, imports `jsonlite`) runs models through the `8ball` CLI, so install or build the CLI first. From a checkout:

```sh
R CMD INSTALL integrations/r/eightball
```

Put `8ball` on the `PATH`, or point R at it with `options(eightball.bin = "/path/to/8ball")` or `EIGHTBALL_BIN`. `eb_template()` copies example models from the repository's `templates/` folder; set `options(eightball.templates = "/path/to/8ball/templates")` or `EIGHTBALL_TEMPLATES`. See [integrations/r/eightball/README.md](integrations/r/eightball/README.md).

## Excel add-in

Build or install the CLI, run `npx office-addin-dev-certs install` once (Node.js), start `8ball serve`, and sideload `integrations/excel/manifest.xml`. See [integrations/excel/README.md](integrations/excel/README.md).

## LAN sharing

No setup: `8ball share MODEL` prints a URL and pairing code, and colleagues run `8ball follow URL --code CODE` or use the desktop's **File → Open shared model…**. Allow the port (default 4889) through the sharer's firewall if asked. See [LAN model sharing](docs/guide/share-and-report.md#lan-model-sharing).

## Optional Chronos-Bolt model

Classical forecasting works offline with no model download. Chronos-Bolt requires an explicit one-time download of about 35 MB:

```sh
8ball models status
8ball models install chronos-bolt
8ball models status
```

8ball verifies the pinned file's SHA-256 before installing it in the user cache. The larger Chronos-Bolt Small (~191 MB) and Chronos-2 Small (~114 MB, with known-future covariates) are optional: `8ball models install chronos-bolt-small` or `chronos-2-small`. Remove a model with:

```sh
8ball models remove chronos-bolt
8ball models remove chronos-bolt-small
8ball models remove chronos-2-small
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

The command reads the secret without echoing it. Environment variables such as `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, and connector-specific API keys override stored values for CI/headless use. `8ball credentials set passphrase` stores the passphrase for encrypted (`.age`) model and data files; `EIGHTBALL_PASSPHRASE` overrides it.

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

Remove the application or binary normally. Optional cached Chronos weights and credentials are not deleted automatically; remove them first with `8ball models remove chronos-bolt` (and `chronos-bolt-small`, `chronos-2-small`) and `8ball credentials delete <provider>`.
