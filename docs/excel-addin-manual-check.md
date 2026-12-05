# Excel add-in: manual check in real Excel

CI tests the task pane headlessly (`integrations/excel/taskpane.test.mjs`, CI job `excel`): the real `taskpane.js` against a real `8ball serve` and a mock Office/Excel object model. No harness runs the add-in inside Excel headlessly:

- **office-addin-mock** (Microsoft) is also a mock: it checks that properties are loaded and synced before use, but has no cell grid, sheet names, workbook names or selection, so it would not test more than the current mock does.
- **Excel on the web** (with Playwright) needs a signed-in Microsoft 365 account and sideloading through the web UI; not something CI can run without credentials.
- **Script Lab** and **office-addin-debugging** run inside desktop or web Excel.

So before a release that changes the add-in, a person runs this checklist in desktop Excel. Record the date, Excel version and platform with the result.

## Setup

1. Build or install the `8ball` CLI of the release under test.
2. `npx office-addin-dev-certs install` (once per machine); accept the trust prompt.
3. `8ball serve` — it prints `https://localhost:4888/taskpane.html` and a token. Keep it running.
4. Sideload `integrations/excel/manifest.xml` as in [the add-in README](../integrations/excel/README.md#3-sideload-the-manifest) and restart Excel.

## Checklist

- [ ] **Loads.** New blank workbook → **Home → Add-ins** → **8ball**: the task pane opens with the 8ball form, no certificate or "add-in error" message.
- [ ] **Wrong token.** Type `nope` as the token, the full path of `templates/futura-apartments.8ball.yaml` as the model, click **Run simulation**: the status reads `Error: missing or wrong token`; nothing is written.
- [ ] **Run from a cell.** Paste the real token. Type `600` in `Sheet1!C4`, inputs `rent_per_unit = Sheet1!C4`, seed `3`, select `E2`, **Run simulation**: status `Done: 1 output(s), 1000 trials.`; `E2:K2` holds `output, mean, std, P5, P50, P95, certainty` and row 3 holds `profit` with a mean near 6000 and certainty above 0.95.
- [ ] **Explicit target and a quoted sheet.** Add a sheet `Q1 plan`; set **Write statistics to** `'Q1 plan'!B2` and run: the table lands at `B2` on that sheet.
- [ ] **Workbook name and decision.** Paste the YAML model from the test *pasted YAML with a decision* (clear the path), define the name `Price` for a cell holding `7` (**Formulas → Define Name**), decisions `price = Price`, `unit_cost = A2` with `3` in `A2`: the `margin` mean is near 400 and the certainty cell is blank.
- [ ] **Range as a list.** A model with a list input (`units: [1, 1, 1]`, see the test *a quoted sheet name and a range*), `units = 'Q1 plan'!B2:B4` with 1, 2, 3 in those cells: the run succeeds with a mean near 60.
- [ ] **Errors from cells.** An empty mapped cell gives `Error: <name>: <ref> is empty`; text in a decision cell gives `must hold a number`; a line without `=` gives `mapping "…"`.
- [ ] **Remembered fields.** Close and reopen the task pane: every field (including the token) is filled in again.
- [ ] **Server stopped.** Stop `8ball serve` and run: the status shows an error (no hang, no partial table).
- [ ] **Accessibility.** With VoiceOver (Mac) or Narrator/NVDA (Windows), every field is announced with its label and the status line is read after a run.

Platforms: Excel for Mac and Excel for Windows (Microsoft 365 or 2021+, ExcelApi 1.4). Note any differences per platform.
