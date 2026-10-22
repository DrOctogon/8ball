# UI checks in a browser

The desktop UI talks to Rust through Tauri commands. For browser-based checks (screenshots,
automated UI tests), a dev-only HTTP bridge serves the same command functions on 127.0.0.1.

```bash
# terminal 1: the bridge (never shipped; behind the `dev-bridge` feature)
cargo run -p eightball-desktop --features dev-bridge --bin dev-bridge
# terminal 2: the UI with /invoke proxied to the bridge
cd apps/desktop && VITE_BRIDGE=1 npx vite --port 1420
# open http://localhost:1420
```

Automated: `npm run test:e2e` (Playwright; starts the bridge and Vite itself; also runs in CI).

Not covered by the bridge: native file dialogs (Open/Save) and live progress streaming
(Tauri events). Those must be checked in `npm run tauri dev`.

Checked on 2026-10-22 (light theme, 1200×916): Futura run and certainty; distribution gallery
with parameters seeded from the current distribution; SaaS DCF fan chart; YAML inline
diagnostics (E005 and E021 together); Run disabled while the model has errors.
