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

Playwright starts the bridge and Vite itself, with `EIGHTBALL_TEST_FRONTIER_DELAY_MS=10` so the bridge spaces frontier progress events 10 ms apart and the Cancel test catches a sweep mid-way on fast machines (an existing bridge reused outside CI needs the same variable). Browser installation is setup work, not needed on every run. CI also installs the required browser/system packages.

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

The 49 Playwright tests include:

- no serious/critical axe findings in the main authoring view;
- the first-launch welcome screen (three steps, opens the template gallery, shown once, reopened from **File**), with an axe check;
- the template gallery: search, category filter, descriptions from each template and opening one, with an axe check;
- plain-language problems that jump to the Sheet row (or focused formula cell) or the YAML line of a syntax error;
- the analysis tabs grouped by task (Results, Forecasting, Decisions, Data, History): arrow keys, Home/End, Tab into a group's views, remembered views, command palette names, with an axe check;
- Futura simulation/certainty (seed set in **Run settings**), results flagged after an edit until **Run again**, distribution editing and blocking YAML diagnostics;
- a text output's category frequencies in Results (values, counts, shares), with an axe check;
- the distribution gallery's Johnson SU, kernel density (values, data entry, bandwidth) and mixture (components) forms with live previews;
- forecast coverage in Results, per period and for sums and means over each backtest window (rolling windows and holdout);
- tornado, overlay/scatter views and history/result differences;
- **History → Compare runs**: two recorded runs of `futura-apartments` side by side, the rent change's mean difference flagged beyond Monte Carlo error and P95 not tested, with an axe check; **File** lists Export PDF… and Export workbook…;
- single-series forecasting, data profiles, events and forecast-backed assumptions;
- regression coefficients/driver selection (regression is pinned explicitly; unbiased holdout may select ARIMA instead);
- single/multi-objective optimization, applying a solution and the efficient-frontier sweep;
- assistant authoring/explanation through a scripted local-compatible endpoint;
- LAN sharing through the **File** menu: a second page opens a model shared by the first (the bridge shares on 127.0.0.1), rejects a wrong pairing code, follows a saved edit read-only and makes an editable copy;
- **Refresh data** on a fetch-backed data entry rewrites its snapshot from a scripted Prometheus-compatible server, then the forecast refits;
- the **Data sources…** catalog (Time series view → **Data → Data sources**) lists publisher, key need and licence, prefills a source's example request, previews the first rows fetched from a scripted loopback CSV server (`url` source) and adds a fetch-backed data entry whose snapshot it refreshes, with an axe check;
- the **Forecasting → Many series (panel)** view: long-format backtests, pooled coverage, per-series results and top-down reconciliation, with an axe check;
- the **Data → Classify (ABC/XYZ)** view: ABC/XYZ matrix counts, sorting and a CSV export byte-identical to `8ball classify --out` on `templates/data/store-sales.csv`, with an axe check;
- the **Data → Prepare** view on `shop-hierarchy-plan`'s `shops` entry: a filter (`in`), a descending sort and a select added with their forms, rows in → out per step, the preview's first row as computed from `templates/data/shop-sales.csv`, an error naming the step and column, reordering and removing steps, and **Save steps to model** writing `prepare:` to the YAML, with an axe check;
- the **Decisions → Decision table · 2D** view: cells and best cell of `inventory-order` and the 2D bands of `futura-apartments` as printed by `8ball decision-table` / `8ball sim2d`, with an axe check;
- the metrics (Prometheus-compatible) form in **Data sources** against a scripted loopback server: validation errors before any request, preview, **Save CSV…** identical to `8ball fetch prometheus --out`, and a fetch-backed entry, with an axe check;
- **File → Import Excel…** (the bridge takes the workbook path in a text field): the rebuilt Futura Apartments workbook's formula cells grouped by sheet with the default output ticked, the report summary, C7 and C5 made uncertain as `operating_costs` Normal(15000, 1000) and `units_rented` discrete uniform(30, 40), the model loaded unsaved and run with seed 1 giving the template's mean, standard deviation and P5, with axe checks; an unreadable workbook shows the error (also opened from the command palette);
- the **Data → Estimate** view: price elasticity of `templates/data/beauty-mascara-weekly-sales.csv` (with promotion, month seasonality and holidays) and promotion lift with the two-week dip of `beauty-serum-weekly-sales.csv`, as printed by `8ball estimate`, and the error for zero sales, with axe checks;
- the dark theme (`prefers-color-scheme: dark`): axe, including colour contrast, on the authoring view, File menu, welcome screen, gallery, results, each analysis group, the distribution editor and the YAML editor with problems, with a screenshot of each attached to the report;
- warnings shown next to errors: on a model whose formulas do not compile, the distribution and correlation lints (W104–W106) still run and the problems list reads `1 error blocks running · 1 warning` (aria snapshot);
- the **Decisions → Scenarios** view on `saas-dcf-scenarios`: the comparison with the base as `8ball scenarios --seed 1 --trials 2000` prints it (every scenario's mean flagged, P95 not tested), the reserved name `base` refused, a scenario added, renamed, described and given an input and a parameter override, a distribution replaced and reset, compared again with its overrides listed, and deleted, with axe checks (also in the dark theme);
- **History → Diff with…**: an unreadable path shows an error; `templates/saas-dcf.8ball.yaml` against the open `saas-dcf-scenarios` lists the six changes `8ball diff` prints, and an edit shows up in the next diff, with axe checks;
- the **Decisions → Optimize** view's **Islands** field: written to `optimize.islands` and used by Optimize and Frontier (results as `8ball optimize`/`frontier --islands`), with an axe check.

Proof is browser DOM assertions and axe checks, not just screenshots. All 49 passed on 2026-12-06. The Panel view calls an allow-listed `engine_call` command, which the bridge serves the same way.

- e46 (`e2e/never-lose-work.spec.ts`, 37 tests, light and dark axe): the "Save changes to …?" prompt on every replace path the bridge can reach (File → New blank model, gallery template and blank, palette New model and Open template, welcome New blank model, Import Excel Load, opening a shared model; each with Cancel and Don't save, Save writing the file, Esc and keyboard order); ⌘Z/⇧⌘Z after a Sheet edit, formula, new input, delete (with the Undo toast), distribution editor Apply, Add to model, a new tree and applying an optimization, with the YAML editor and text fields keeping their own undo; invalid numeric cells, assumption created on Apply, truncation bounds, forecast- and estimate-backed source panels; a refused save (read-only file, missing folder) with Details and Dismiss, the message table for open/save failures and "not an 8ball model", the error screen (Copy details, Try again); the plain-language error table, a failing data source (404, 500 with Retry, unreachable), an analysis view's missing file; and a stopped run marked partial in Results and Overlay & scatter.

## Native app checks (CI job `desktop-e2e`)

`apps/desktop/e2e-native` drives the real debug app over WebDriver (tauri-driver; Linux under Xvfb with WebKitWebDriver, Windows with an msedgedriver matching WebView2; macOS has no WKWebView driver): launch, open a template, run, save, export the HTML report and Import Excel on the Futura Apartments workbook, plus (e46) Open on a file that is not a model (the test dialog hook answers with the workbook), Save into a removed folder, and closing the window with unsaved changes (Cancel and Don't save; not run on macOS). Native dialogs are replaced by a debug-build-only hook: with `EIGHTBALL_TEST_DIALOG_PATH` set, Open returns that path and Save returns `EIGHTBALL_TEST_SAVE_DIR` joined with the suggested file name, so the real file commands run. Debug builds also pass `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` (msedgedriver's DevTools switches) to the window, since WebView2 ignores the variable when the app sets its own arguments. Release builds contain neither.

```sh
cd apps/desktop && npx tauri build --debug --no-bundle
cargo install tauri-driver --locked
cd e2e-native && npm ci && npm test   # Linux: xvfb-run -a npm test
```

## Native-only gaps

The bridge does not verify native Open/Save dialogs (the native job replaces them too), Tauri event-stream behavior, OS-keychain integration, installer permissions, signing/notarization or full screen-reader behavior. Check those in a native app/build before claiming desktop release readiness. Run `npm run tauri dev` from `apps/desktop` for manual native work.
