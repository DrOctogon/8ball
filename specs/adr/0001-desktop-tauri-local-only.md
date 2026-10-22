# ADR-0001: Desktop app (Tauri 2), local only

- Status: Accepted (2026-10-22)
- Context: User requires local-only operation. Users = financial analysts, data scientists, AI agents. Options weighed: Excel add-in, web app, Python library, desktop, hybrid.
- Decision: Tauri 2 desktop app (Rust backend, React/TS UI) plus CLI, MCP server, and Python package over a shared Rust engine. No hosted service.
- Rationale: native multi-core Rust engine without WASM/browser memory limits; direct file access; small installer vs Electron; local-first privacy for financial data. Excel add-in rejected (Office.js limits, Microsoft lock-in, poor agent story). Pure Python rejected (analysts excluded).
- Consequences: must ship signed installers for 3 OSes; realtime collaboration deferred (ADR-0006). A WASM build of the engine remains possible for a future web playground.
