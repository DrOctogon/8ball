# v9 UX audit: task journeys in the desktop app

Lane: task journeys. I did five real analyst tasks end to end in the desktop UI, following the repo's own docs. Method: the shared running app (Vite on :1420 with `VITE_BRIDGE=1`, dev bridge on :1430) driven by scratch Playwright scripts in bundled headless Chromium. Viewport 1280×860, with checks at 1024×700 in light and dark. Scripts and screenshots are in `/tmp/8ball-ux-v9/journeys/` (`a*` winery, `b*` forecast, `c*` decision analysis, `d*` Excel, `e*` report, `s*` small window and dark).

Not re-reported (already in `specs/ux/AUDIT-2026-12.md` or `specs/parity.yaml`): welcome screen, template gallery, grouped tabs, plain-language problems, stale-results banner, empty states, jargon help, header overflow, keyboard access to the distribution editor, dialog focus traps. Visual and accessibility polish belongs to other lanes. The only exception is where it blocks a task.

Bridge limits: native Open, Save, Save as and Export are disabled or do nothing outside Tauri (`App.tsx:308, 329, 380, 594-596`). For the report journey I read the code and looked at a shipped report (`analyses/mushroom-beverage/model-report.html`) instead of exporting. The bridge is shared with other auditors and keeps one global "last result" and cancel flag. One odd result I saw (a "model has changed" banner right after a run) did not come back on a clean re-run, so I left it out.

## Journey log (steps, divergence, time)

| Journey | Scripted clicks / time | Did it finish in the UI? | Where it left the UI or diverged from the docs |
|---|---|---|---|
| (a) `tutorial-winery.md`: blank model, inputs, assumptions, formula, run, tornado, template | 19 clicks plus typing, about 14 s scripted (about 10 min for a person) | Yes. Mean 32,043, P5 −16,536, P95 103,631, tornado 98,391: all match the doc | Step 4 sends you to the **YAML** tab for the output label, currency format and certainty. Without it certainty shows **100.00%** (range −∞…+∞) and the model stays "Untitled model" (`a08-run.png`). The row **×** shows only on hover (`App.css:153-154`). Cancelling a new assumption leaves `Normal(0,1)` in the model (`a09-cancel-leaves-normal.png`). The template step matches the doc: 92.46%, Tutorial link present (`a21-gallery-wine.png`, `a22-template-run.png`) |
| (b) Forecast with a driver and an event, backtest, read intervals, turn it into an assumption (Toledo gas data, Tropical shampoo template) | 8 clicks to a forecast-backed assumption | Partly. Forecast, regressor, event and "Add to model" work. Backtested intervals for a forecast with drivers are not possible | `forecast.md` has no desktop steps at all (CLI and Python only). Default validation is In-sample. Rolling windows plus a regressor gives an engine error and leaves old numbers relabelled. The coverage table tells you to edit YAML. "Add to model" always creates a 12-period **sum**. Editing the resulting assumption turns it into a Normal |
| (c) Decision tree, `tutorial-da-decision-trees.md` step 1 built by hand, then the template; plus portfolio optimization | Tree: 17 clicks, about 11 s scripted. Template plus Optimize: 6 clicks | Tree: yes. Value 200, EVPI 600, break-even 0.3333 and template value 370 all match. Optimize: only from a template | The doc names the template "…(decision tree, EVPI)" but the gallery shows "…(beverage launch)". You cannot set up an optimization without YAML (`c05-optimize-empty.png`). Infeasible candidates do not say which requirement failed (`c08-portfolio-optimized.png`) |
| (d) File → Import Excel… (`futura-apartments.xlsx`, `vision-research.xlsx`), make an input uncertain, load, run | 10 clicks, about 23 s scripted | Yes, smoothly. 2/2 and 5/5 cells converted | The output picker lists only `C9 =C6 −…` with no row label (`d02-cells.png`), though the import later names nodes from those labels. After loading, the workbook link is gone (no re-import or refresh) |
| (e) A report for a manager | File → Export HTML/PDF/workbook (2 clicks; disabled in the bridge, `e01-file-menu.png`) | Not verifiable live. From the code: the export does not use the run on screen | The export runs the model again: with no seed set it gives different numbers, and it ignores the Run settings sampling. A certainty range typed in Results is not saved. There is no success message. There is no field for the analyst's conclusion. Tree, optimization and forecast-view results cannot be exported. The report ends with a CLI `8ball replay` line (`e03-sample-report-full.png`) |

## Findings, ranked by impact on a first-time analyst

### 1. Editing a forecast-backed assumption silently breaks it
- **Evidence:** `b13-from-forecast-editor.png`, `b15-after-apply.png`. Clicking `units_rest_of_year` (shown in the sheet as "from forecast") in the Tropical shampoo template opens the distribution editor with **Normal, mean 100, sd 10** pre-selected and Apply enabled. Applying blocks the run with `Set exactly one of 'dist', 'from_forecast', 'from_estimate' or 'process' — assumption units_rest_of_year E006`, which can only be fixed in YAML. Code: `ModelSheet.tsx:155` opens the editor for any non-process assumption, and `DistEditor.tsx:231` falls back to "Custom definition…; edit it in YAML".
- **Who it hurts:** anyone with a forecast or estimate behind an assumption, which is the whole point of the forecasting journey. Clicking an assumption is the natural way to inspect it, and one Apply wrecks the model. There is no undo (finding 10). High.
- **Direction:** a forecast- or estimate-backed assumption should open a read-and-edit panel for its source: forecast, aggregate, horizon, a link to Forecasting → Time series, and an explicit "replace with a distribution" action. Never pre-fill Normal(100,10).
- **Size:** S

### 2. Setting up an optimization (OptQuest's core flow) needs YAML
- **Evidence:** `c05-optimize-empty.png`. Optimize's empty state says "Add decision variables and an `optimize` section in the YAML", with a YAML sample (`OptimizeView.tsx:55`). Value of information says "Add a decision … in the YAML tab" (`VoiView.tsx:49`). The sheet lists decisions read-only and has no **+ Decision** (`ModelSheet.tsx:203-207`). Decision table · 2D and Scenario discovery also need decisions. Running a ready template works well (`c08`).
- **Who it hurts:** OptQuest users, a named target group. They expect "Define decision → objective → requirements" dialogs. Today they hit a dead end on their own model, so four of the six Decisions views only work on templates. High.
- **Direction:** add **+ Decision** in the sheet (integer, continuous or list; min, max, step), and an objective-and-requirements form at the top of Optimize built from the model's outputs (maximize/minimize stat; requirement as stat, comparison, value).
- **Size:** M–L

### 3. The exported report can disagree with the results on screen
- **Evidence:** `App.tsx:379-391`. `exportReport` calls `export_report`, which runs the simulation again (`src-tauri/src/lib.rs:1105-1134`). It passes trials and seed, but **not sampling** (the run passes `sampling`, `App.tsx:287-292`). When the seed is unset (the default "random") it passes nothing, so the report gets a **new random seed**. The run on screen reported seed `8274640298866207000` (`d1` output), which is never reused. The certainty range typed on Results is local state only (`Results.tsx:99-107, 166-173`), so a report from the winery model shows no certainty unless it was set in YAML. After a successful export nothing is shown: no "Saved to …" and no Open (`App.tsx:386-391`).
- **Who it hurts:** every analyst handing results to a manager. Numbers in the PDF that differ from the screen erode trust in the whole tool. High.
- **Direction:** export the run on screen (its seed, sampling and trials, or the stored result). Offer to save the Results certainty range into the model, or write it into the report. Confirm success with the path and Open / Reveal.
- **Size:** M

### 4. Output label, currency format, certainty target and model name need YAML
- **Evidence:** `tutorial-winery.md` step 4 ("Open the **YAML** tab … Add a label, the currency format and the certainty range"). `a08-run.png` shows 100.00% certainty, bare numbers and "Untitled model". The header name is a plain span (`App.tsx:575`). The ◆ toggle only adds `outputs.X: {}`.
- **Who it hurts:** every first model built from scratch. These four fields are the report's headline: title, sentence and number format. Medium-high.
- **Direction:** clicking a tracked output's ◆ opens a small output panel (label, format, certainty from/to, saved to the model). Make the model name and description editable in place in the header.
- **Size:** M

### 5. Time series ranks methods by in-sample fit by default, but says it uses held-back data
- **Evidence:** `b02-toledo-loaded.png`. The empty state promises "8ball compares forecasting methods on held-back data and picks the best" (`TimeSeriesView.tsx:485`), but the default is `in_sample` (`TimeSeriesView.tsx:73`). The winner shows the over-fit tell `alpha 0.000, beta 0.000`. With Holdout, ARIMA wins instead (`b4` output).
- **Who it hurts:** Predictor users. They trust the starred method and the interval, and the default choice is the least honest one. Medium-high.
- **Direction:** default to holdout (or rolling origin) when the series is long enough, fall back to in-sample with a visible note, and make the empty-state wording match.
- **Size:** S

### 6. An invalid forecast setting shows an engine error and relabels the old results
- **Evidence:** `b04-rolling.png`. Choosing **Rolling windows** with a regressor shows `validation: rolling windows do not support regressors or events` in a red monospace box. Below it the previous in-sample table stays, now headed "ranked by RMSE (rolling windows, 12)". The header comes from the controls, not the result (`TimeSeriesView.tsx:513`), and the last good result is kept on error on purpose (`TimeSeriesView.tsx:178-183`).
- **Who it hurts:** anyone exploring validation options. They read in-sample numbers as backtested. Medium-high.
- **Direction:** disable incompatible options with the reason ("Rolling windows can't use drivers yet"). When a request fails, label the kept result with the settings it was computed with, or dim it.
- **Size:** S

### 7. A forecast with drivers can never show whether its intervals are calibrated
- **Evidence:** `b10b-run-results-full.png` (Results → Forecasts: "80% coverage: not measured … To measure it, validate the forecast with `validation: { kind: rolling_windows, size: N }`", `Results.tsx:410`). Rolling windows reject regressors and events (finding 6; `forecast.md` "Rolling windows do not support regressors, events…"). So the in-app advice is YAML-only, and for this forecast it is impossible.
- **Who it hurts:** analysts using drivers or events, the main use case of e44/e45. Medium.
- **Direction:** put the coverage readout and a "Measure coverage" action in the Time series view, where validation is chosen. Never point at YAML. Show "not available with drivers yet" until e44s02 lets regressors join backtests.
- **Size:** M (UI). The engine part is e44s02.

### 8. "Add to model as assumption" only creates a sum over the whole horizon
- **Evidence:** `TimeSeriesView.tsx` `addToModel` hard-codes `aggregate: "sum"` and the label "usage_ft3, next 12 periods (sum)". The YAML it writes for an unsaved model holds **absolute** data paths (`/Users/…/toledo-gas.csv`, b5 output). These break when the model is shared or moved.
- **Who it hurts:** analysts whose model needs monthly values, the mean, or one period (staffing, inventory). They must edit YAML, and with finding 1 that path is also unsafe. Medium.
- **Direction:** a small "Add to model" popover: name, what to use (total, average, each period, a given period), optional horizon. Ask to save the model first, or rewrite paths relative on first save.
- **Size:** S–M

### 9. Estimate (elasticity, lift) and Regression results cannot reach the model
- **Evidence:** `s03-data-Estimate-1280.png`, `s03-data-Regression-1280.png`. The empty states say "Same as `8ball estimate`; use it in a model with `estimates:` and `from_estimate`" (`EstimateView.tsx:130`) and "Same as `8ball regress`" (`RegressionView.tsx:60`). Neither view has "Add to model". Fit to data and Time series do have it.
- **Who it hurts:** pricing and promo analysts. e45s03 needs the same "effect → assumption" step, so the missing pattern will repeat. Medium.
- **Direction:** one shared "Use in model" action for analysis results (forecast, estimate, fit, later impact), writing `from_*` assumptions. Remove the CLI and YAML wording from empty states.
- **Size:** M

### 10. No undo for sheet, tree and form edits; delete is instant and hover-only
- **Evidence:** `App.tsx:414-426` handles only ⌘↵, ⌘K and Esc. Undo exists only inside the CodeMirror YAML editor. `ModelSheet.tsx:51-55` deletes a row and its output on one click of a hover-only × (`App.css:153-154`). The Tree editor and the "Add to model" actions also rewrite the model in place.
- **Who it hurts:** every user. Together with findings 1 and 11, mistakes are expensive and send people to YAML. Medium.
- **Direction:** model-level undo/redo (⌘Z / ⇧⌘Z) over the edits the app makes, with a toast after a delete ("Deleted crop_value · Undo").
- **Size:** M

### 11. Cancelling a new assumption leaves a hidden Normal(0,1) in the model
- **Evidence:** `a09-cancel-leaves-normal.png`. After **+ Assumption** → name → **Cancel**, `tmp_x: normal(0,1)` stays and shows up in the tornado (`a2` output). Cause: the row is created before the editor opens (`ModelSheet.tsx:64-67`).
- **Who it hurts:** first-time builders who back out. The junk assumption is unused, so it only shows as a warning and is easy to miss. Low-medium.
- **Direction:** create the assumption on Apply, or remove it on Cancel when it was just created.
- **Size:** S

### 12. The Excel import's output picker shows cell addresses, not labels
- **Evidence:** `d02-cells.png`. Rows read `C6 =C5 *…` and `C9 =C6 −…` with the checkbox far from its text. `ExcelCell` has only `cell`, `formula` and `default_output` (`api.ts:286`), but the import already derives names like `profit_or_loss_per_month` from the adjacent label cells.
- **Who it hurts:** Crystal Ball users importing a real workbook with dozens of formula cells. They cannot tell which cell is "NPV" without going back to Excel. Medium for this group.
- **Direction:** show the label (and current value) next to each formula cell, with search. Optionally offer "re-import from workbook" on a loaded model.
- **Size:** S–M

### 13. The manager handoff is limited to model outputs, with a CLI ending
- **Evidence:** `e03-sample-report-full.png`. The report has the name, the description (YAML-only), outputs, assumptions, forecasts, warnings, then "Replay with `8ball replay receipt.json --model <model file>`" (`crates/eightball-report/src/lib.rs:376-504`). The desktop never writes `receipt.json`. Tree, Optimize, Tornado and Time series have no export or copy-as-image (grep: only Classify and Resample export CSV; Scenarios exports PDF and workbook). Export lives only in the File menu; nothing near Results after a run.
- **Who it hurts:** the analyst whose actual deliverable is "here's the recommendation". They screenshot instead. Medium.
- **Direction:** an "Export report" action on the results area with a short summary/recommendation field saved as the model description. Include the active Decisions result (tree policy, best solution) when present. Move the CLI replay line to a technical appendix.
- **Size:** M

### 14. The docs do not cover the desktop forecasting path and use old names
- **Evidence:** `docs/guide/forecast.md` has no **Desktop** steps; every example is CLI or Python. `docs/guide/README.md:37,46,47` says "Panel tab"; the view is now **Forecasting → Many series (panel)**. There is no forecasting tutorial among the guide's tutorials, though there are wine, beverage, real estate and DA ones. `tutorial-da-decision-trees.md` step 3 names the template "…(decision tree, EVPI)"; the gallery shows "Decision analysis: is a market test worth it? (beverage launch)". The Tree empty state points at "Product launch decision tree templates" rather than the Decision analysis category.
- **Who it hurts:** a Predictor user looking for how to forecast in the app finds only command lines. Medium.
- **Direction:** a desktop-first forecasting tutorial (driver, event, holdout, reading the interval, "Add to model"). Ideally write it alongside the e44 template (e44s04). Fix the names.
- **Size:** S–M

### 15. In the Tree editor the result scrolls away while you edit
- **Evidence:** `c03-tree-built.png`, `s02-tree-1024-light.png`. The value, policy and outline sit at the top; node forms stack below, so the rolled-back value is off screen while you edit payoffs. Starter node names (`choice`, `outcome`, `win`…) cannot be renamed, so the tutorial's `plan`/`market` names cannot be reproduced. At 1024 px the Decisions sub-tabs wrap to two lines.
- **Who it hurts:** people building their own tree. Low-medium. The numbers are right and the workflow completes (17 clicks).
- **Direction:** a sticky value-and-policy bar, or a two-column layout with the outline next to the forms. Allow node renames.
- **Size:** S–M

## UI the v8 features will need, and where it should go

**e44: regression with ARIMA errors (forecasts with drivers, coefficient tables).** Home: **Forecasting → Time series**, which already has the Regressors row, lag fields and a "Regression" coefficient panel (shown only for Standard regression; `b03-regressor.png`).
- The method table gets a "Regression with ARIMA errors" row. The coefficient panel generalizes to β, SE, t, p per driver plus the ARIMA error order. It should show for whichever regression method is starred, not only plain regression.
- **Future driver values** are the new concept. Today each driver is forecast automatically ("permits forecast with Holt-Winters additive"). Planned drivers such as price or ad spend need a per-period values grid, or a link to an input or scenario. The UI must surface e44's "missing future value for <driver> at <period>" error next to the driver, in plain words.
- Validation controls must stop offering combinations the engine rejects (finding 6), and coverage must appear here (finding 7) once e44s02 puts regressors into backtests.
- "Add to model" must carry the method, drivers and their future-value source (finding 8). The HTML report's Forecasts table needs a coefficients sub-table.

**e45: event impact (actual vs counterfactual).** The spec puts it at **Data → Impact**. I recommend **Forecasting → Impact of a change** instead:
- It is a counterfactual forecast of one series. It reuses the Time series pickers (file, value, time, method, drivers and controls from e45s02) and that view's chart.
- Data already has six views and wraps at 1024 px.
- Time series already shows recurring-event effects ("effect +193.7 (17.5%) · in forecast ×2", `b14-shampoo-ts.png`). Putting the one-time-change view next to it makes the difference from recurring events (e24s02) clear.

Needs:
- a change-date picker (type it, or click the chart);
- an actual vs counterfactual chart with an interval band, plus a cumulative-effect chart;
- a headline sentence ("Sales were about +X (90% interval a–b) higher than expected; chance the effect is above zero: p"), with the assumptions stated ("no other change at the same time; controls unaffected");
- the pre-period fit warning shown before the result, not under it;
- **Use in model** writing the effect as an assumption (finding 9's shared action);
- an export or report section (finding 13).

A "Did something change here?" link from Time series, which pre-fills the series and date, would help people find it.

## Candidate epics

1. **Finish tasks without YAML** (findings 2, 4, 9, 8): + Decision and an objectives/requirements form for Optimize; an output panel (label, format, certainty) and an editable model name; one "Use in model" action for forecast, estimate, regression and impact results with an aggregate choice. Removes every YAML instruction met in the five journeys. M–L.
2. **Honest forecasting** (findings 5, 6, 7, 14, plus the e44 Time series UI above): default held-back validation; disable incompatible options with reasons; label kept results by their own settings; coverage in the Time series view; a desktop forecasting tutorial. Best shipped with e44s03/s04, before e45s03 builds on it. M.
3. **Safe editing** (findings 1, 10, 11, 15): a source-aware editor for forecast- and estimate-backed assumptions, model-level undo with a delete toast, creation on Apply, a sticky tree result. S–M.
4. **Report what you see** (findings 3, 13, 12 optional): export the run on screen (seed, sampling, certainty), confirm and open; a summary field; include the active decision result; move CLI replay text to an appendix; an Export action near the results. M.

## Deliberately not worth doing

- A drag-and-drop graphical decision-tree canvas. The outline plus forms already gets the right answer in 17 clicks; a sticky result and node renames fix most of the pain.
- Bulk "mark many inputs uncertain" (CLI `--mark FILE`) in the Excel import. Wait until the label fix in finding 12 shows whether people import large workbooks.
- Writing the Excel import report to a file from the desktop (the doc says it is not written); the in-dialog report is enough.
- Exposing ARIMA search mode (`fast`/`exact`), Chronos model sizes or reconciliation methods more prominently. These are expert settings and fine where they are.
- Getting Open/Save/Export working in the dev bridge just for auditing. CI's `desktop-e2e` already drives the native paths.
