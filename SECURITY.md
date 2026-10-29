# Security policy

## Supported version

Security fixes are currently provided for the latest v1 release candidate only.

## Report a vulnerability

Do not open a public issue for an unpatched vulnerability. Use GitHub's private vulnerability reporting for this repository. Include affected versions, reproduction steps, impact, and any proposed mitigation.

## Trust boundary

8ball is local-first and has no telemetry. Local model files, imported datasets, simulation results, reports, and prompts sent to local LLM endpoints remain on the machine.

Network access is explicit and limited to:

- model installation from the pinned Chronos-Bolt source;
- a cloud LLM selected by the user;
- a live data connector invoked by the user; and
- normal package/release downloads outside the application.

Cloud providers receive the content needed for the selected operation. Do not send sensitive data to a provider unless its policy and your organization's rules permit it.

## Credentials

Supported API keys can be stored in the native OS credential store. Environment variables override stored values for CI/headless use. 8ball status output reports only whether a credential exists; it does not print the secret.

Never commit credentials to model files, shell scripts, fixtures, or issue reports. Rotate a credential immediately if it may have been exposed.

## Monitoring endpoints (unreleased v2)

The Prometheus-compatible connector only reads caller-selected range queries. It rejects redirects, embedded URL credentials and incomplete/partial results, with bounds on both compressed and decoded responses. Bearer credentials require HTTPS for remote servers; HTTP is permitted only for literal loopback IPs and those authenticated requests bypass environment proxies. Error messages do not include server bodies or tokens. No metrics database is bundled or started.

## Model downloads

Chronos-Bolt uses a pinned upstream revision and SHA-256 verification. A mismatched download is rejected and not installed. Release binaries and desktop installers should be downloaded only from this repository's GitHub releases.

## Dependency advisories

CI checks RustSec advisories with `cargo deny`. `deny.toml` records narrow, reasoned waivers for unreachable APIs and upstream Tauri maintenance notices. The quick-xml waiver is confined to Tauri's trusted build metadata; zstd seekable/legacy features are not enabled, and Parquet contexts are not reused across data owners. Re-evaluate these waivers whenever Tauri or Parquet is updated.

## Release-candidate warning

v1.0.0-rc.1 desktop artifacts are unsigned unless the release notes explicitly state otherwise. Verify the source and checksums before bypassing operating-system warnings.
