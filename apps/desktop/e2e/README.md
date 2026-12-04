# Browser UI checks

The desktop UI normally calls Rust through Tauri commands. Browser tests use a dev-only HTTP bridge on `127.0.0.1:1430` that invokes the same command functions. It is a feature-gated Cargo **example**, not a production binary or bundled server.

## Automated checks

From the source root:

```sh
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0
cd apps/desktop
npm ci
npx playwright install chromium
npm run test:e2e
```

Playwright starts the bridge and Vite itself. Browser installation is setup work, not needed on every run. CI also installs the required browser/system packages.

## Manual browser session

In terminal 1, from the repository root:

```sh
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0
cargo run -p eightball-desktop --features dev-bridge --example dev-bridge
```

In terminal 2, from the repository root:

```sh
cd apps/desktop
VITE_BRIDGE=1 npx vite --port 1420 --strictPort
```

Open `http://localhost:1420`. Reuse an existing test server only when it serves this checkout; otherwise a stale bridge can hide backend changes.

## Current coverage

The 28 Playwright tests include:

- no serious/critical axe findings in the main authoring view;
- Futura simulation/certainty, distribution editing and blocking YAML diagnostics;
- tornado, overlay/scatter views and history/result differences;
- single-series forecasting, data profiles, events and forecast-backed assumptions;
- regression coefficients/driver selection (regression is pinned explicitly; unbiased holdout may select ARIMA instead);
- single/multi-objective optimization, applying a solution and the efficient-frontier sweep;
- assistant authoring/explanation through a scripted local-compatible endpoint;
- LAN sharing: a second page opens a model shared by the first (the bridge shares on 127.0.0.1), rejects a wrong pairing code, follows a saved edit read-only and makes an editable copy;
- **Refresh data** on a fetch-backed data entry rewrites its snapshot from a scripted Prometheus-compatible server, then the forecast refits;
- the **Data sources…** catalog lists publisher, key need and licence, prefills a source's example request, previews the first rows fetched from a scripted loopback CSV server (`url` source) and adds a fetch-backed data entry whose snapshot it refreshes, with an axe check;
- the Panel view: long-format backtests, pooled coverage, per-series results and top-down reconciliation, with an axe check;
- the **Classify** tab: ABC/XYZ matrix counts, sorting and a CSV export byte-identical to `8ball classify --out` on `templates/data/store-sales.csv`, with an axe check;
- the **Decision table · 2D** tab: cells and best cell of `inventory-order` and the 2D bands of `futura-apartments` as printed by `8ball decision-table` / `8ball sim2d`, with an axe check;
- the metrics (Prometheus-compatible) form in **Data sources…** against a scripted loopback server: validation errors before any request, preview, **Save CSV…** identical to `8ball fetch prometheus --out`, and a fetch-backed entry, with an axe check;
- the Optimize view's **Islands** field: written to `optimize.islands` and used by Optimize and Frontier (results as `8ball optimize`/`frontier --islands`), with an axe check.

Proof is browser DOM assertions and axe checks, not just screenshots. All 12 passed on 2026-11-02. The Panel view calls an allow-listed `engine_call` command, which the bridge serves the same way.

## Native-only gaps

The bridge does not verify native Open/Save dialogs, Tauri event-stream behavior, OS-keychain integration, installer permissions, signing/notarization or full screen-reader behavior. Check those in a native app/build before claiming desktop release readiness. Run `npm run tauri dev` from `apps/desktop` for manual native work.
