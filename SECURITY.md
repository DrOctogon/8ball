# Security policy

## Supported version

This checkout contains a prepared, unpublished v1 testing candidate and unreleased v2 work. There is no stable-release support guarantee. Report the exact source commit and any working-tree changes when describing a defect.

## Report a vulnerability

Do not open a public issue for an unpatched vulnerability. Once the repository is published and private vulnerability reporting is enabled, use that channel. Until then, ask the maintainer for a private reporting channel before sending exploit details or sensitive data; no public repository/contact endpoint is configured in this checkout. Include the affected source revision, reproduction steps, impact and proposed mitigation.

## Trust boundary

8ball is local-first and has no telemetry. Local model files, imported datasets, simulation results and reports are processed locally by default. AI requests send the operation's content to the configured endpoint: loopback endpoints stay on the device, while LAN or cloud endpoints may leave it. Selecting an OpenAI-compatible URL does not make that server local.

Network access is explicit and limited to:

- model installation from the pinned Chronos-Bolt source;
- the configured local/LAN/cloud LLM endpoint selected by the user;
- a live data connector invoked by the user; and
- normal package/release downloads outside the application.

Cloud providers receive the content needed for the selected operation. Do not send sensitive data to a provider unless its policy and your organization's rules permit it.

## Credentials

Supported API keys can be stored in the native OS credential store. Environment variables override stored values for CI/headless use. 8ball status output reports only whether a credential exists; it does not print the secret.

Never commit credentials to model files, shell scripts, fixtures, or issue reports. Rotate a credential immediately if it may have been exposed.

## Monitoring endpoints (unreleased v2)

`8ball serve` (the Excel add-in's engine) listens on loopback only, requires a random per-session bearer token for every tool call, and answers browser requests only from its own origin or `--allow-origin` origins (never `*`). The token is printed once and not stored by the server; any local process that obtains it can use the MCP tools, which read and write files they are given.

`8ball share` and the desktop's **File → Share on LAN** (off unless started) serve one model file read-only over **plain HTTP** to the local network: they bind only private, link-local or (explicitly chosen) loopback addresses, drop peers outside those ranges, have no write endpoint, require a random 6-digit pairing code (constant-time compare; the share locks after 10 wrong codes) and refuse encrypted `.age` models. Anyone who can observe the network traffic can read the shared model and the code.

The Prometheus-compatible connector only reads caller-selected range queries. It rejects redirects, embedded URL credentials and incomplete/partial results, with bounds on both compressed and decoded responses. Bearer credentials require HTTPS for remote servers; HTTP is permitted only for literal loopback IPs and those authenticated requests bypass environment proxies. Error messages do not include server bodies or tokens. No metrics database is bundled or started.

## Model downloads

Chronos-Bolt uses a pinned upstream revision and SHA-256 verification. A mismatched download is rejected and not installed. No release download is currently configured; once publication is approved, use the project's verified release location rather than an unrelated package or mirror.

## Dependency advisories

CI checks RustSec advisories with `cargo deny`. `deny.toml` records narrow, reasoned waivers for unreachable APIs and upstream Tauri maintenance notices. The quick-xml waiver is confined to Tauri's trusted build metadata; zstd seekable/legacy features are not enabled, and Parquet contexts are not reused across data owners. Re-evaluate these waivers whenever Tauri or Parquet is updated.

## Release-candidate warning

The prepared v1.0.0-rc.1 candidate is not published. Any future unsigned testing artifact must be labeled as such. Verify its source and checksums before approving operating-system warnings; a successful source test suite does not verify installer safety.
