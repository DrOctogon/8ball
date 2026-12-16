# 8ball desktop — v9 quality audit (accessibility, responsiveness, perceived performance, error states, robustness)

Lane: a11y / quality. Read-only on the repo (`git status` clean at the end). Evidence lives under `/tmp/8ball-ux-v9/a11y-quality/` (screenshots, `audit1.json`, `perf.json`, `perf-prod.json`, `tab-order.json`, and the scripts `audit1.mjs`, `kbd.mjs`, `perf.mjs`, `perf-prod.mjs`, `robust.mjs`, `fail.mjs`, `focus.mjs`).

## Method

- Ran Playwright's bundled headless Chromium (`chromium_headless_shell-1255`) against the shared dev UI (`:1420`, bridge `:1430`) at 1280×860, in light and dark. Small-window checks used 1024×700, and 640×430 @2x to stand in for 200 % zoom of a 1280×860 window.
- Ran axe (`@axe-core/playwright`) at **all** impact levels on the authoring view and on each of the 20 analysis views, in both themes (42 scans).
- Walked the full Tab order after a run and checked each stop for a visible focus ring.
- Timed things with the Event Timing and Long Tasks APIs. The dev server's React dev build skews timings, so I also built a production bundle to `/tmp/…/dist` and served it with `vite preview` on a private port (`:4317`, stopped afterwards) against the same bridge. **All timings below are from that production build unless marked.**
- Caveat that applies to every number: the bridge is a debug Rust build shared with other auditors. Engine times are therefore pessimistic, while main-thread JS times are representative.
- I did not re-report anything from `specs/ux/AUDIT-2026-12.md` (welcome screen, gallery, grouped tabs, plain-language problems footer, stale-results banner, empty states, jargon help, header overflow under 1000 px, focus traps, keyboard distribution buttons). `specs/parity.yaml` has no a11y, robustness or responsive entries.

## What is already good (measured, no action needed)

- **First useful screen:** 1.04 s to a rendered sheet (FCP 648 ms) in the production build. The dev build took 0.45 s, with one 8.8 s outlier from bridge contention.
- **Template gallery:** 71 cards open in 246 ms; opening a template takes 160–200 ms. No virtualization is needed.
- **Typing in the Sheet** on the largest template: worst Event Timing 24 ms.
- **Focus:** all 22 Tab stops show a visible outline (`:focus-visible`, App.css:54). Focus stays on Run → Stop → Run during a keyboard-triggered run. Dialog traps work (Dec audit).
- **Reduced motion:** the only transition (progress bar) is disabled under `prefers-reduced-motion`, and every ECharts option sets `animation: false`.
- **Contrast:** dark theme passes on all 21 surfaces. Light theme passes everywhere except one button (finding 10).

## Findings, ranked by impact on a first-time analyst

### 1. Unsaved work is thrown away without asking, and nothing can be undone — **L impact, size M**
- **Evidence:**
  - `robust.mjs` changed `rent_per_unit` to 650, then opened another template. The model was replaced with 0 dialogs (`robust-unsaved-discarded.png`, result `unsaved.dialogs: 0`).
  - The `perf.mjs` run reproduced it: YAML typed into Wine club loyalty points was lost when Futura was opened (`perf-fail-futura-apartments.png`).
  - `grep` finds no `confirm`, `beforeunload` or `onCloseRequested` anywhere in `apps/desktop/src` or `src-tauri/src`. Closing the window, File → New blank model, Templates → open and Open… all discard edits.
  - The only "unsaved" signal is a " •" after the file name (App.tsx:576).
  - The Sheet's row delete (`×`, ModelSheet.tsx:148/175/198) acts immediately. There is no app-level undo, and Sheet edits are not in CodeMirror's history.
- **Who it hurts:** every analyst who explores templates while building their own model. Crystal Ball and Excel users expect a "Save changes?" prompt and ⌘Z. One lost afternoon destroys trust.
- **Direction:**
  - Add a dirty-check prompt (Save / Don't save / Cancel) on every replace-the-model path and on window close (Tauri close-requested).
  - Add a model-level undo/redo stack over `text`, which already holds the whole model as one value.
- **Size:** M.

### 2. Open and Save failures are silent in the native app — **H, size S**
- **Evidence:**
  - `openFile` (App.tsx:307-310) and `saveFile` (App.tsx:320-342) `await api.readText/writeText` with no `catch`.
  - These are called from `onClick`, so a failure (a non-UTF-8 or binary file, permission denied, a read-only or synced folder, a full disk) becomes an unhandled promise rejection.
  - There is no `unhandledrejection` handler and no React error boundary (grep: none), so a render exception blanks the whole window.
  - The Rust side does return good messages (`cannot read {path}: {e}`, lib.rs:132-141), but the UI never shows them.
  - Not exercisable through the bridge (it has no file dialogs), so this is code evidence.
- **Who it hurts:** an analyst who saves to a OneDrive or network folder, sees nothing happen, and assumes the save worked.
- **Direction:**
  - Catch the error and show it in the existing `banner bad`/`role="alert"` pattern, saying what to do (choose another folder, check permissions).
  - Add one top-level error boundary with "Copy details / Reload; your model text is kept".
- **Size:** S.

### 3. Every analysis view shows errors in engine language — **H, size M**
- **Evidence:**
  - `errorText` (api.ts:298-303) formats validation failures as `E005 assumptions.x.dist.sd: message` and passes other messages through raw. It feeds 52 call sites in 24 files, rendered as `<pre>` banners (App.tsx:708, OptimizeView.tsx:165, FitView.tsx:74, PanelView.tsx:165, …).
  - The Dec 2026 audit translated only the problems footer.
  - Measured examples:
    - A bad World Bank indicator spins "Fetching…" for **30.1 s**, then shows `request to https://api.worldbank.org/v2/country/US/indicator/NOT.A.REAL.SERIES?format=json&per_page=20000 failed: timeout: global` (`fail-source-preview.png`).
    - A binary or garbage file pasted as YAML shows `Error: Error: line 1 column 1: unexpected character: '\u{3}'`, with "Error:" doubled and no hint that this isn't an 8ball model (`robust-garbage-sheet.png`).
- **Who it hurts:** non-programmers on any failure path, especially data fetches (offline, a wrong series ID, a missing API key).
- **Direction:**
  - Run analysis-view errors through the same message translation the problems footer already uses.
  - Map common connector failures (timeout or offline, 404 or unknown series, 401 or missing key) to one-line causes with a next step and a Retry button. Keep the raw text under a "Details" disclosure.
  - Shorten or show the fetch timeout. Detect "this file is not YAML/an 8ball model" at Open.
- **Size:** M.

### 4. The YAML editor lags on every keystroke once results are on screen — **M, size M**
- **Evidence:** Event Timing for keyboard and input events, typing 18 characters with 60 ms spacing, production build:

  | Model and state | p90 | max |
  |---|---|---|
  | Wine club loyalty points (largest template), before a run | 88 ms | 152 ms |
  | Wine club loyalty points, after a run | 264 ms | 264 ms |
  | Futura Apartments (tiny), after a run | 96 ms | 232 ms |
  | Sheet input on the largest template | — | 24 ms |

  Latency barely depends on model size, but it grows when a results pane is mounted. That points to the whole `App` re-rendering on each keystroke: `editText` → `setText` at the root (App.tsx:394), with Results, ECharts and the stale-banner comparison `resultText !== text` re-evaluated each time. Above 200 ms counts as "poor" responsiveness (the INP threshold).
- **Who it hurts:** analysts who learn the YAML tab (the docs and the AI assistant both lead there). Fast typists see characters land late.
- **Direction:**
  - Profile one keystroke.
  - Keep the editor's text local and lift it to `App` on a short debounce, and/or memoise the right pane on `result` instead of `text`.
  - Add a simple keystroke-latency check to e2e.
- **Size:** M.

### 5. Long runs: no accessible progress, partial results not flagged, Stop untested — **M, size M**
- **Evidence:**
  - Run-to-first-chart times (debug engine), and the longest main-thread task when results arrive (production / dev build):

    | Template | Run-to-first-chart | Longest task (prod / dev) |
    |---|---|---|
    | `winery-club-loyalty-points` (5,000 trials × 60 months) | 5.6 s | 380 / 520 ms |
    | `re-com-multi-tenant-acquisition` | 3.6 s | 88 / 639 ms |
    | `portfolio-var` (20,000 trials) | 3.0 s | — |

  - The progress bar is an empty `div` with `aria-hidden` and no `role="progressbar"`, value or text (App.tsx:611-613). Screen readers hear nothing for the whole run.
  - Sighted users get a 2 px bar. In the bridge it sits at a fixed 8 % because the bridge has no events (`robust-run-in-progress.png`).
  - After Stop, the partial run's histogram and statistics look exactly like a finished run. Only the receipt footer at the bottom of a long scroll says "cancelled" (Results.tsx:63-65; `robust-run-cancelled.png` shows a 200,000-trial run that looks complete).
  - Neither `e2e/app.spec.ts` nor `e2e-native` tests Stop/Esc for a simulation; only the frontier Cancel is tested. The bridge cannot test it either, because it serves `run_simulation` and `cancel_simulation` on one thread (dev_bridge.rs:46). Esc took **56.9 s** to return to idle, because the cancel queued behind the run.
- **Who it hurts:** analysts on bigger models, screen-reader users (no feedback for seconds), and anyone who stops a run and then reads partial numbers as final.
- **Direction:**
  - Make the progress a real progressbar with "12,000 of 50,000 trials" text, and announce completion politely.
  - Show a status banner on cancelled runs ("Stopped after N of M trials; results are partial").
  - Run simulation commands on a worker thread in the bridge (as frontier already does), and add a Stop test.
- **Size:** M.

### 6. The main window has no headings, and its navigation landmarks have no names — **M, size S**
- **Evidence:**
  - axe at moderate impact fires `page-has-heading-one` and `landmark-unique` on all 42 scans (`audit1.json`).
  - The DOM has 0 headings outside dialogs. "Inputs / Assumptions / Formulas", "Sensitivity", "Variance analysis" and "Tail risk" are styled text.
  - 4 `<nav>`s have no `aria-label`.
  - The e2e axe checks filter to serious and critical only (app.spec.ts:33), so these can never fail CI.
- **Who it hurts:** screen-reader users, who cannot jump between Sheet sections or results panels (VoiceOver rotor / NVDA H key) and must arrow through everything.
- **Direction:**
  - Add a visually hidden `h1` (model name).
  - Use `h2` for the panes and Sheet sections, and `h3` for the result panels.
  - Label the navs ("Model", "Analysis", …).
  - Optionally gate moderate axe rules on one view.
- **Size:** S.

### 7. Some Sheet controls have the wrong name, hide their state, or cannot be reached by keyboard — **M, size S**
- **Evidence:**
  - The output toggle's accessible name is "◆", with no `aria-pressed` (ModelSheet.tsx:72-83; `robust.mjs` `outToggle`). Its tracked/untracked state exists only as colour and a `title`.
  - The palette button's accessible name is "⌘K" (App.tsx:647; Tab walk stop 3). The Dec audit listed this; it is still open.
  - The row delete `×` has `visibility: hidden` unless the row is hovered (App.css:153-154; all 5 report `hidden`). Keyboard-only users **cannot delete an input, assumption or formula from the Sheet at all**, and the name "Delete" doesn't say which row.
- **Who it hurts:** keyboard and screen-reader users, and to some degree everyone (the delete is undiscoverable without hovering).
- **Direction:**
  - Use `aria-label`s that include the row name, e.g. "Track profit as a forecast", with `aria-pressed`.
  - Name the palette button "Command palette".
  - Show the delete button on `:focus-within` and give it the label "Delete revenue". Pair this with undo (finding 1).
- **Size:** S.

### 8. Overlay & scatter and the histogram have no text alternative — **M, size S–M**
- **Evidence:**
  - The `Chart` wrapper renders a bare `div` + `canvas` with no `role` or label (Chart.tsx:51). After a run, `canvas` parents expose no label (`kbd.mjs`).
  - Tornado (`dark-view-Results-Tornado.png`), time series and optimize have data tables. Distribution has a statistics `dl`.
  - **Overlay & scatter** (ChartsView.tsx) has no table at all.
  - The screen-reader checklist's "Charts" item is still unchecked.
- **Who it hurts:** blind and low-vision analysts, who get nothing from the overlay comparison or the scatter view.
- **Direction:**
  - Give each chart `role="img"` and a generated one-sentence summary, e.g. "Histogram of Profit, 1,000 trials, P5 −$549 to P95 $5,527, 89.5 % above $0".
  - Add a "Show as table" toggle under Overlay & scatter (percentiles per forecast; correlation per assumption).
- **Size:** S–M.

### 9. Fixed split at small windows and 200 % zoom pushes Data and History off-screen — **M, size M**
- **Evidence:**
  - `.split` is `minmax(360px, 44%) 1fr` (App.css:95), with no splitter, collapse or focus mode.
  - At 640 CSS px (1280 at 200 %), the Sheet keeps 360 px and the results get **280 px**. The Data and History tabs end at x = 658 / 724 px, beyond the 640 px window. The tab bar doesn't scroll (overflow visible, 364/280), so they are reachable only by horizontally scrolling the whole results pane or by arrow keys.
  - Sub-tabs wrap one word per line ("Overlay / & / scatter") (`resp-zoom200-after-run.png`).
  - At 1024×700, formulas and distributions in the Sheet are cut mid-word with no ellipsis ("units_rented * rent", "Discrete uniforr") (`resp-1024x700.png`, `resp-zoom200.png`).
  - The header overflow fix from e21s04 works; the body does not adapt.
- **Who it hurts:** laptop users at 13", anyone using OS zoom or large text, and side-by-side work with Excel.
- **Direction:**
  - Add a draggable or collapsible splitter, stacking the panes under about 800 px.
  - Make tab bars scroll horizontally (or move overflow into a "More" menu).
  - Use ellipsis plus a full-value tooltip/`title` for truncated Sheet cells.
- **Size:** M.

### 10. Small state and contrast defects: a light-theme contrast fail, a silent catalog load, a buried catalog — **L, size S**
- **Evidence:**
  - axe **serious** colour-contrast failure, light theme: "Browse forecasting templates" in the Time series empty state is #667085 on #f1f3f6, ratio 4.47:1 (TimeSeriesView.tsx:487; `ts-empty-light.png`). CI misses it because the light Time series axe check runs with data loaded.
  - The Data sources catalog first renders as an empty table with headers and no "Loading…" (`robust-sources.png`). It then sits in a short inner scroll box that cuts the 4th row in half above a mostly empty pane (`light-view-Data-Data_sources.png`).
  - axe `empty-table-header` (minor) on the Use column.
- **Who it hurts:** low-vision users, and anyone who thinks the catalog is empty.
- **Direction:**
  - Darken muted text on `--raised` in the light theme.
  - Add loading text, and let the catalog table use the pane height.
  - Give the Use column a visually hidden header.
- **Size:** S.

### 11. Data source requests are typed as raw JSON — **M, size M**
- **Evidence:** Data → Data sources → **Use** fills a "Request JSON" textarea, e.g. `{"source":"world_bank","country":"US","indicator":"NY.GDP.MKTP.CD"}` (`fail-source-form.png`). A missing quote fails as a JSON error before any fetch.
- **Who it hurts:** non-programmer analysts, who are the main audience for "pull in a FRED/World Bank series".
- **Direction:** generate a small form from each source's parameters (country, indicator or series ID, date range), with the JSON as an "advanced" view. The Prometheus form already shows the pattern.
- **Size:** M.

### 12. Test and checklist gaps hide these issues — **M, size S–M**
- **Evidence:**
  - Every box in `docs/screen-reader-checklist.md` is unchecked ("not yet run").
  - axe in e2e gates only serious and critical.
  - No e2e coverage for:
    - simulation Stop/Esc or partial results;
    - widths under 760 px or 200 % zoom (app.spec.ts:1583 checks only the header at 900/760);
    - light-theme axe on empty Forecasting views;
    - unsaved-changes behaviour;
    - Open/Save error display;
    - keystroke latency;
    - a long History list (the bridge cannot save, so History always shows "Save the model to keep its history", `perf-history.png`; HistoryPanel has no paging, so a long list was not measured).
- **Who it hurts:** indirectly, everyone; regressions in findings 1–9 won't be caught.
- **Direction:**
  - Run the VoiceOver checklist once, and record the results.
  - Add tests: Stop, narrow/zoom layout, dirty-guard and Open/Save error display (bridge or native job), plus one moderate-axe "structure" check.
- **Size:** S–M.

## Candidate epics

1. **"Never lose work"** (findings 1, 2, and the partial-run banner from 5): dirty-check prompts and window-close guard, model-level undo/redo, Open/Save errors surfaced, top-level error boundary. *Highest trust payoff; mostly frontend; M.*
2. **"Failures in plain language"** (findings 3, 11, 10's loading states): one shared error-message layer for all views, connector failure mapping with Retry, "not an 8ball model" detection, a form-based data source request. *M.*
3. **"Screen reader and keyboard complete"** (findings 6, 7, 8, 12's checklist run and moderate axe gate): headings and landmark names, control names and state, chart summaries and tables, a VoiceOver pass recorded. *Mostly S items; good as one shippable batch.*
4. **"Responsive and snappy"** (findings 4, 5's progress, 9): decouple YAML keystrokes from root re-render, an accessible progressbar with trial counts, a resizable/collapsible split and scrollable tab bars, a latency budget test. *M.*

## Deliberately not worth doing

- Virtualizing the template gallery or Sheet: 71 cards open in 246 ms and the Sheet types at 24 ms.
- Code-splitting the 1.55 MB (493 KB gzip) single JS chunk: it loads from local disk in Tauri, and first screen is about 1 s.
- More reduced-motion work: the one transition is already disabled and charts don't animate.
- Restyling focus rings: all stops show a visible outline.
- Full WCAG 320 px reflow: this is a desktop modelling tool, and 640 px (200 %) is the realistic floor.
- Swapping ECharts canvas for SVG for accessibility: a summary sentence plus a table gives screen readers more than SVG nodes would.
- Faster engine work under this epic: run times were measured on a debug bridge build. Re-measure on a release build before acting.

---
Not checked or residual:
- Native-only paths: real Open/Save errors, Tauri progress events and native cancel latency, window-close behaviour.
- VoiceOver/NVDA by ear.
- History with many entries (the bridge cannot save).
- Engine timings are pessimistic: debug Rust build, shared bridge under load from other auditors.
- Latency was measured in headless Chromium without a GPU; WKWebView/WebView2 on real hardware may be faster.
