# Desktop app: screen-reader checklist (VoiceOver)

What the automated suite (`apps/desktop/e2e/app.spec.ts`, CI job `ui`) already proves, and what a person still checks with VoiceOver (macOS: ⌘F5) before a release. NVDA or Narrator on Windows follow the same list.

## Verified automatically

- **axe, light and dark theme**: no serious or critical findings (names, roles, labels, `dl` structure, colour contrast) on the authoring view, the File menu, the welcome screen, the template gallery, results after a run, each analysis group (Forecasting, Decisions, Data, History), the distribution editor, the YAML editor and the problems list (dark: test *dark theme*; light: the per-view axe checks). The dark run attaches a screenshot per surface to the test report.
- **Accessible names and roles** (Playwright role locators): the **Analysis** tablist and each group's views tablist with roving focus; dialogs by name (Templates, Welcome to 8ball, Run settings, Import Excel, Define assumption …, Open shared model) with focus trapped and returned; the File menu's menu items; each assumption's **Edit distribution of …** button; the out-of-date results banner and the Import Excel summary as `status`; errors as `alert`.
- **Aria snapshot** of the problems list (test *warnings show alongside errors*): the count line (`1 error blocks running · 1 warning`), then one button per problem whose name starts with its severity (`Error: …`, `Warning: …`).

## Check with VoiceOver

- [ ] Launch: VoiceOver reads the window title and the welcome dialog's heading; Tab reaches **Browse templates** first.
- [ ] Template gallery: the search field and category buttons are announced with their pressed state; opening a template announces the new model name.
- [ ] Sheet: rows are read with their name and value; an assumption's **Edit distribution of …** button opens the editor with Enter, and Esc returns to it.
- [ ] Run: after **▶ Run** (⌘↵) the statistics are reachable and read as term/value pairs (Mean, Median, …); the certainty value is read with its range.
- [ ] Problems: typing an error in the YAML tab announces nothing intrusive; the problems list reads the count, then each problem as "Error: …" or "Warning: …"; activating one moves focus to the row, formula cell or YAML line.
- [ ] Analysis groups: VO+arrow keys move between the Results, Forecasting, Decisions, Data and History tabs; the selected tab is announced as selected.
- [ ] Dialogs: Import Excel, Run settings and the command palette (⌘K) keep focus inside until Esc, then focus returns to the opener.
- [ ] Charts: each chart has a text alternative or a nearby table with the same numbers (charts are canvases; note any that are silent).

Record the date, macOS and VoiceOver version, and anything that reads wrongly.
