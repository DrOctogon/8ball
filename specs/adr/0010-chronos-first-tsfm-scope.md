# ADR-0010 — Chronos-Bolt Tiny is the v1 TSFM

- **Status:** accepted for v1.0 testing
- **Date:** 2026-10-28

## Decision

8ball v1 supports one local time-series foundation model: `amazon/chronos-bolt-tiny`, through a pinned Apache-2.0 ONNX export and ONNX Runtime. The model is not bundled; explicit use downloads about 35 MB into the user's cache, verifies SHA-256, and then runs entirely locally. When Chronos and classical methods are requested together, 8ball evaluates an equal-weight Chronos/classical ensemble on the same holdout.

TimesFM and Granite TTM move to v1.1.

## Why

- Chronos-Bolt has a small, complete, reproducible ONNX forecast graph with a documented tensor contract and numerical reference cases.
- The available TimesFM ONNX conversion is an unofficial ~1 GB artifact. Bundling or automatically downloading it is not proportionate for a local-first v1.
- No equally mature, complete Granite TTM ONNX forecast artifact was found. Some Granite research weights also carry use restrictions that conflict with 8ball's permissive-dependency policy.
- Advertising enum values without a working, tested runtime is worse than shipping one model honestly.

## Consequences

- `chronos_bolt` is opt-in in forecast method lists and available through CLI, desktop, MCP, Python, and forecast-backed assumptions.
- First use requires network access; later inference is offline.
- The pinned model revision, export revision, checksum, source, license, and cache path are reported by `8ball models status`.
- TimesFM and Granite TTM remain roadmap items, gated on compact, permissively licensed, reproducible local artifacts.

## Candidate review (2026-11-02)

- **Kronos** (shiyu-coder/Kronos, NeoQuasar weights): MIT code and weights; Kronos-mini about 16 MB plus a 16 MB tokenizer. It forecasts financial candlesticks (OHLCV with calendar features), so it fits only market-data inputs, not general series. It ships PyTorch only (no ONNX export), and its predictor averages sample paths internally, so 8ball would need its own export and sampling loop that keeps paths. Its published accuracy may include data seen in pretraining. Status: candidate. It needs an ONNX export matched to the repository's regression fixtures, and a post-training-cutoff rolling backtest beating a random walk on MASE, before it can be listed.
- TimesFM, Granite TTM and Chronos-2 remain gated as above and by ADR-0014. None has been added.
