# v9 UX audit: visual design and information architecture of the core model loop

Lane: design. Scope: welcome, template gallery, Sheet and YAML, distribution editor, Run, Results (Distribution, Tornado, Overlay & scatter), History, header, File and Run settings menus, command palette, dark theme.
Method: the shared app (Vite :1420 → dev bridge :1430), driven by Playwright with bundled Chromium (headless shell 1255), fresh profile. Light and dark at 1280×860 and 1024×700. Futura Apartments end to end, plus two real-size templates (`re-res-single-family-rental`, `winery-club-growth-ltv`). Code read: `App.tsx`, `App.css`, `format.ts`, `components/{ModelSheet,Results,TornadoView,ChartsView,Chart,DistEditor}.tsx`.
Screenshots: `/tmp/8ball-ux-v9/design/`, named `{light|dark}-{1280|1024}-NN-*.png` and `big-<template>-*.png`. Scripts: `shots.mjs`, `big.mjs` in the same folder.

I did not re-report anything already covered by `specs/ux/AUDIT-2026-12.md`: welcome, gallery, grouped tabs, clickable problems, header simplification, stale banner, empty states, jargon help, data sources, focus traps, narrow-header overflow, dark contrast. `specs/parity.yaml` lists no desktop gaps in this lane.

## Verdict

The Dec 2026 pass fixed the onboarding and navigation basics. The app now reads as a clean, calm tool. Light and dark themes are coherent and pass axe. What still separates it from Crystal Ball and Excel is **the numbers and the nouns**:

- The Sheet shows code identifiers and raw decimals.
- Number formatting changes from one cell to the next.
- Colours mean three things at once.
- A multi-output model's results turn into a wrapping wall of tabs.

An analyst trusts a tool whose numbers look the way their spreadsheet does. Right now 8ball looks like a well-made developer tool showing finance numbers. All of this is fixable with mostly small, contained changes.

## Findings, ranked by impact on a first-time analyst

### 1. The Sheet reads like code, not a spreadsheet
- **Evidence:** `big-re-res-single-family-rental-sheet.png`, `big-winery-club-growth-ltv-sheet.png`, `light-1024-07-results.png`.
  - Inputs are shown as truncated snake_case ids (`investor_rate_pre…`, `capital_gains_tax…`, `shelf_price_per_b…`).
  - Values are raw: `350000`, `0.0075`, `0.25` where the analyst means $350,000, 0.75% and 25%.
  - The table has no column headers. The 4th column is the last run's mean, unlabelled, unformatted (`2,490` in the Sheet next to `$2,490` in Results), and blank before a run.
  - Only assumptions show their `label`. Inputs and formulas never do.
  - A 25-input model pushes Assumptions and Formulas two screens down.
  - At 1024 px formulas are clipped (`units_rented * rent`).
  - Code: `ModelSheet.tsx:118-125` (colgroup: name 26%, value 110 px, no `<thead>`); `:127-148` (inputs render the `String(v)` value and `name`, never a label or format); `:86` (`Value` uses `fmt` with no format).
- **Who it hurts:** every analyst on every model larger than Futura. This is their main editing surface. **High.**
- **Direction:**
  - Add a real header row (Name / Value or distribution / Mean of last run).
  - Show the label first and the id second, as assumptions already do.
  - Render and accept values in the node's format (%, currency) while storing raw numbers.
  - Let sections collapse.
  - Give the formula column the free width and an ellipsis.
  - Optional: show the imported cell address (`grid.cells` is already in the YAML) for Excel/Crystal Ball users.
- **Size:** M.

### 2. Defining a forecast is a bare ◆ glyph, and its name, unit and target need YAML
- **Evidence:** `light-1280-03-futura-sheet.png`.
  - The only way to make a formula an output is a 12 px ◆ toggle with a tooltip (`ModelSheet.tsx:73-84`).
  - The Sheet has no Outputs section.
  - An output's `label`, `format` and default certainty range (`outputs.profit.label/format/certainty` in `dark-1280-11-yaml.png`) cannot be edited anywhere in the UI.
  - Crystal Ball's "Define Forecast" (name, units, target) has no equivalent.
  - The empty Results copy has to teach the glyph ("Mark a formula with ◆", `Results.tsx:33`).
- **Who it hurts:** first-time analysts building their own model. They can't name or format the number they care about without YAML. **High.**
- **Direction:** a visible "Forecast" toggle or label in the formula row, and a small Define-forecast drawer (label, format, certainty range) reusing the distribution-editor drawer pattern.
- **Size:** M.

### 3. Work can be lost without warning
- **Evidence:**
  - `App.tsx:268-276`: `loadText` (used by New blank model, a template card, a palette "Open template:", Open) replaces the model and clears results without checking `dirty`. The "unsaved •" marker is the only cue.
  - The row × deletes at once (`ModelSheet.tsx:146,166,190`).
  - There is no undo anywhere in the Sheet (`grep -i undo src` → only Import Excel).
  - Typing `abc` into a numeric input leaves `abc` on screen, but the model silently keeps 500 (`ModelSheet.tsx:138-141` ignores NaN). See `light-1280-13-error-state.png`: the problem list reports only the formula error.
- **Who it hurts:** anyone exploring templates mid-edit, which the gallery encourages. An analyst who loses an hour of edits once stops trusting the tool. **High.**
- **Direction:**
  - Ask "Save changes to X?" before replacing a dirty model.
  - Add ⌘Z/⇧⌘Z over model-text snapshots (the text is already a single string, so history is cheap).
  - Mark non-numeric input cells invalid instead of accepting and ignoring them.
- **Size:** M. Undo is the bulk of it; the dirty guard and invalid-cell state are S.

### 4. The headline number says "100.00% certainty" when no range is set
- **Evidence:** `big-re-res-single-family-rental-results.png`, `big-winery-club-growth-ltv-results.png`.
  - With the range at −∞…+∞, the biggest, bluest number in the app is a tautological 100.00%.
  - Two decimals also overstate precision at 1,000 trials (Monte Carlo error ≈ ±1 pt).
  - Code: `Results.tsx:166-179` (`pct(certainty, 2)`).
- **Who it hurts:** first-time readers, who are taught by the welcome screen to "read the certainty". **High** for trust.
- **Direction:** when the range is unbounded, swap the hero for a prompt ("Set a target range to see the chance of hitting it") or show the mean, and show one decimal.
- **Size:** S.

### 5. Number formatting is inconsistent within one screen
- **Evidence:**
  - `format.ts:2-11` picks decimals per value by magnitude. Same tornado table: `$500.0` next to `$4,500`; stats row `−$514.8` next to `$5,406` (`light-1280-08-tornado.png`, `light-1280-07-results.png`).
  - Integer inputs show as `31.00 → 39.00` and the scatter axis as `30.00` (`light-1280-09b-scatter.png`).
  - The percent path never swaps the hyphen for a proper minus: `-13.8%`, `-23.2%`, `-0.0%` next to `−0.436` and `−$2,541` (`big-re-res-…-results2.png`).
  - `$` is hard-coded even though models declare `units.currency` (`dark-1280-11-yaml.png` line 10). EUR and GBP users get dollars.
  - Values ≥1e9 become `1.200e+9`.
  - Axes print `$1,300,000` rather than `$1.3M`.
  - The overlay x-axis drops the currency entirely (`-1,775 … 6,584`, `light-1280-09-overlay.png`).
  - "Mean std. error 0.0%" for an IRR loses all its information.
- **Who it hurts:** every analyst. Inconsistent decimals read as sloppiness in a finance tool. **High.**
- **Direction:**
  - One formatter per output: fixed decimals per column or series, set from the output's format and the spread, not each value.
  - Proper minus everywhere.
  - Currency from the model.
  - Compact notation on axes.
  - Integer-aware for discrete assumptions.
- **Size:** S–M.

### 6. Multi-output models: the output picker wraps into a wall of tabs, with no overview
- **Evidence:**
  - `big-winery-club-growth-ltv-results.png`: 7 outputs with sentence-long labels wrap into 4 rows of underline tabs (~180 px). They sit under the Analysis tabs and the view pills, so the histogram starts at y≈365.
  - `big-re-res-…-results.png`: same pattern.
  - Code: `Results.tsx:39-44` (`tabs` with flex-wrap, no aria-label, no arrow-key handling, unlike `Tabs.tsx`).
  - The app never shows all outputs side by side (mean / P5 / P95 / certainty). Crystal Ball users get that from the forecast list and report.
- **Who it hurts:** every real template has 3–8 outputs. **Medium–high.**
- **Direction:** replace the wrapping tabs with an "All outputs" summary table (one row per output, click to drill in) plus a compact output select or list. Reuse `Tabs` semantics if tabs stay.
- **Size:** M.

### 7. Colours mean three different things
- **Evidence:**
  - Green is the assumption identity (`--assumption`: Sheet dots, distribution text, editor chips). It is also positive sensitivity (`Results.tsx:328`) and "At P90" in the tornado (`TornadoView.tsx:82-93`).
  - Red is errors (`--bad`), negative sensitivity, and "At P10".
  - In `light-1280-08-tornado.png`, the operating_costs bar shows the *favourable* outcome (low costs → $3,782) in red and the unfavourable one in green.
  - Blue (`--forecast`) is the brand dot, the primary button, the certainty hero, histogram bars and the focus ring.
- **Who it hurts:** analysts who read red/green as bad/good (all of them), and red-green colour-blind users. **Medium.**
- **Direction:**
  - Use a neutral two-tone (e.g. dark and light of one hue) for low/high input in tornado and spider.
  - Keep red and green for outcome direction or drop them.
  - Stop reusing `--assumption` for chart semantics.
  - Name semantic chart tokens separately from node-type tokens.
- **Size:** S.

### 8. Charts lack titles, landmarks and a way out
- **Evidence:**
  - The histogram has no x-axis title or unit, no y-axis meaning ("% of trials" only in the tooltip), and no mean / P5 / P95 markers.
  - You can set the certainty range by dragging on the chart (`Results.tsx:145` brush), but nothing on screen says so.
  - The `toolbox` is hidden, so there is no copy or save-image (`Results.tsx:146`). Analysts paste charts into decks.
  - Scatter: no y-axis title; selects show ids (`units_rented`, `profit`) while the overlay legend shows labels.
  - The overlay with one output is a second copy of the histogram, and its legend repeats the checkbox (`light-1280-09-overlay.png`).
  - Tornado axis ends are unformatted (`$300.0`, `$4,700`).
- **Who it hurts:** analysts presenting results. **Medium.**
- **Direction:**
  - Shared chart chrome: titled axes with units, optional percentile markers, and a one-line "drag to set the range" hint.
  - "Copy chart" / "Save PNG" via ECharts `getDataURL`.
  - Hide the overlay legend when it adds nothing.
- **Size:** M.

### 9. Ids and labels mix across surfaces
- **Evidence:** the same quantity appears as:
  - `profit` in the Sheet and the scatter select;
  - "Profit or loss per month" in the Results tab, the overlay and the tornado Output select;
  - `units_rented` in Sensitivity and the tornado y-axis, while the Sheet's subtitle says "Units rented per month".

  See `light-1280-07-results.png`, `light-1280-08-tornado.png`, `light-1280-09b-scatter.png`.
- **Who it hurts:** analysts matching a driver to the row they need to change. **Medium.**
- **Direction:** one display-name rule (label if present, else id) applied everywhere, with the id as secondary text or tooltip.
- **Size:** S. Pairs with #1.

### 10. The distribution editor hides its own preview and flattens 25 choices into text chips
- **Evidence:**
  - `light-1280-06-dist-editor.png`: at 1280×860 the preview chart is cut off below the fold.
  - `light-1024-06-dist-editor.png`: at 1024×700 it is entirely off-screen, so users edit parameters without seeing the shape.
  - 25 distributions are text-only chips in four groups. Crystal Ball's gallery shows shape thumbnails, which is how analysts pick.
  - Truncate min/max and the node's Label get the same weight as the core parameters.
  - Code: `DistEditor.tsx`, CSS `.drawer`, `.param-grid`.
- **Who it hurts:** every analyst defining an assumption, the core action of the product. **Medium.**
- **Direction:**
  - Put the preview at the top (or sticky) beside the parameters.
  - Add small shape glyphs to the Basic chips at least.
  - Move Truncate and "Draw again every period" into a collapsed "Advanced" section.
- **Size:** M.

### 11. Up to four tiers of navigation, styled three ways, and they scroll away
- **Evidence:**
  - Analysis tabs use underline. Group views use pills. Output tabs use underline again. Tornado/Spider is a segmented control.
  - All of this sits above the content (`light-1280-08-tornado.png`, `big-winery-…-results.png`).
  - The whole right pane scrolls, so the Analysis tabs slide off (`light-1280-07c-results-bottom.png`, `.pane.right { overflow: auto }`).
- **Who it hurts:** orientation in long results. **Medium–low.**
- **Direction:** make the Analysis and view tiers sticky and visually one bar (group label + view select). Resolve output selection through #6.
- **Size:** S–M.

### 12. Header: real model names are truncated, actions are duplicated, and reports are buried
- **Evidence:**
  - `.model-name { max-width: 200px }` (`App.css:73`) truncates real titles: "Real estate: single-family ren…", "Wine club growth and member…" (`big-*-results.png`). The Dec fix only covered Futura.
  - Templates, Open and Save appear both as buttons and in File.
  - Export HTML/PDF/workbook, the main deliverable for an analyst, are three disabled-looking items inside File with no reason shown (`light-1280-04-file-menu.png`; disabled in the browser bridge by design, `App.tsx:594-596`).
- **Who it hurts:** analysts at the end of the loop, looking for "Report". **Medium–low.**
- **Direction:**
  - Let the title flex (the space between File and Trials is free at 1280).
  - Promote one "Report ▾" (or "Share ▾") next to Run.
  - Drop the duplicate buttons at ≥1000 px or keep them and trim File.
- **Size:** S.

### 13. Engine-speak in the results chrome
- **Evidence:**
  - The receipt reads "1,000 trials · monte carlo · seed 2411242808791751000 · 1 ms · trials reached" (`Results.tsx:63-65`; `light-1280-07c-results-bottom.png`): a 19-digit seed and an internal stop reason.
  - Stat label "Mean std. error".
  - "Variance analysis · Sobol indices" with a bare "Analyse" button.
  - Run settings default "Model default (monte carlo)", lower case (`light-1280-05-run-settings.png`).
- **Who it hurts:** first-time analysts; it is noise rather than a blocker. **Low–medium.**
- **Direction:**
  - Receipt as "1,000 trials · Monte Carlo · 1 ms", with seed and run id behind a "Details" disclosure.
  - Rename to "Precision of mean (±)".
  - Write the Sobol button as a task ("Show which inputs interact").
- **Size:** S.

### 14. There is no design system beyond colour tokens, and v9 needs a small one
- **What exists today:**
  - One global `App.css` (395 lines). `:root` holds 16 colour variables plus `--mono`, with a light override via `prefers-color-scheme`.
  - No spacing, type, radius, elevation or z-index scales. The CSS uses 8 font sizes (10–26 px), 5 radii (3/4/6/8/10/12/999), 3 ad hoc box-shadows and hard-coded paddings.
  - 87 inline `style={{…}}` objects across components (TimeSeriesView 18, WhatIfView 11).
  - Component-scoped sections are appended per feature (`.timeseries …`, `.optimize …`, `.whatif …`).
  - Primitives (stat card, panel, banner, tabs, chip, menu, drawer) exist only as class names. Three tab styles and two card styles (`.stat` 8 px radius vs `.panel`/`.chart-box` 10 px) coexist.
  - `Inter` is requested but never loaded (no `@font-face`), so Windows renders Segoe UI and Linux renders whatever is installed.
  - Charts take colours from CSS at render time (`Chart.tsx:themeColors`), which is good, but each view hand-rolls its axis styling.
- **Why it matters:** findings 5, 7, 8 and 11 are all symptoms. Each new view (30+ now) re-decides spacing, card and chart styling. v9 will touch most of them.
- **Direction:**
  - Not a component library. A token layer: space 4/8/12/16/24, type 11/12/13/16/24, radius 4/8, two elevations, semantic chart colours.
  - About 8 house primitives: Panel, Stat, Tabs (one style), Banner, Field, Menu, Drawer, ChartFrame with shared axes, formatting and export.
  - Bundle Inter, or drop it for a declared system stack.
- **Size:** M (tokens S; migrating views to primitives is incremental).

### 15. Dark theme follows the OS only
- **Evidence:** `App.css:28`. The theme is only `prefers-color-scheme`. Dark is otherwise solid (`dark-1280-07-results.png`, `dark-1280-08-tornado.png`): good contrast, charts re-themed, YAML colours fixed in e22s04.
  - The accents are bright pastels (mint `#3ecf8e`, pink `#ff6b81`), and the red/green issue (#7) is louder in dark.
  - There is no in-app override for a user on a dark OS who wants a light sheet for screen sharing.
- **Who it hurts:** a few users. **Low.**
- **Direction:** mute the dark chart accents during #7. Add an in-app override only if asked.
- **Size:** S.

## Candidate epics

1. **"The Sheet speaks analyst"** (#1, #2, #9; M–L): a header row, labels first, values in their format, collapsible sections, a Define-forecast drawer, one display-name rule across Sheet, Results, tornado and scatter. This is the biggest gain in "feels like Crystal Ball/Excel".
2. **"Numbers you can trust"** (#4, #5, #7, #13, part of #8; S–M): a single formatter per output with currency from the model, proper minus, compact axes and integer awareness; a sensible certainty hero; red/green reserved; plain-language receipt.
3. **"Results at a glance"** (#6, #8, #11, #12; M): an all-outputs summary table, sticky single navigation bar, ChartFrame with titled axes, percentile markers and Copy/Save chart, a promoted Report menu, untruncated title.
4. **"Safe editing + foundations"** (#3, #10, #14; M): dirty-model guard, ⌘Z undo, invalid-cell state; distribution editor with the preview on top and shape glyphs; tokens and ~8 primitives so epics 1–3 land consistently. The tokens should come first because the other epics build on them.

## Deliberately not worth doing

- A full component library or framework migration (shadcn/MUI/Tailwind). Tokens plus a few house primitives are enough, and the a11y work already in `useDialog` and `Tabs` would have to be redone.
- Replacing ECharts. It already themes from CSS and supports brush, markers and image export. The gaps are configuration.
- An Excel-style ribbon or a left icon rail. The grouped tabs and palette already cover navigation; a rail adds a fifth tier.
- An in-app theme switcher beyond the OS setting, unless users ask.
- Re-skinning the 20+ secondary views (Forecasting, Data, Decisions) in v9. Let them adopt the primitives as they are touched.
- Showing two-decimal certainty "like Crystal Ball". One decimal with the Monte Carlo error is more honest.

## Residual risks and notes

- **Shared-bridge artefact, not reported as a finding:** in one session the certainty for the same histogram changed between screenshots (89.90% → 89.50% → 89.40%). `api.certainty` is computed on the backend against its last run (`Results.tsx:107`), and other auditors were running models on the same bridge. In the single-user desktop app this should not happen. Worth one check that certainty is keyed to the displayed run, e.g. when History shows an older run.
- I did not test the native Tauri window (file dialogs, report export), a screen reader, or History with saved runs (the bridge session was unsaved). Only Futura plus two large templates were run.
