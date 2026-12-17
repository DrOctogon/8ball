import { copyFileSync, existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

const templates = fileURLToPath(new URL("../../../templates", import.meta.url));

// The welcome screen shows once per browser profile; tests other than its own start past it.
test.beforeEach(async ({ context }) => {
  await context.addInitScript(() => localStorage.setItem("8ball.welcomeDismissed", "1"));
});

async function open(page: Page, template?: string) {
  await page.goto("/");
  await expect(page.locator(".sheet table")).toBeVisible();
  if (template) {
    await page.getByRole("button", { name: "Templates", exact: true }).click();
    await page.locator(`.template-card[data-template="${template}"]`).click();
    await expect(page.locator(".model-name")).not.toHaveText("Futura Apartments");
  }
}

/** Show an analysis view: its task group tab, then (for groups with several views) the view tab. */
async function show(page: Page, group: string, view?: string) {
  await page.getByRole("tablist", { name: "Analysis" }).getByRole("tab", { name: group, exact: true }).click();
  if (view) await page.getByRole("tablist", { name: `${group} views` }).getByRole("tab", { name: view, exact: true }).click();
}

const serious = <V extends { impact?: string | null }>(r: { violations: V[] }) => r.violations.filter((v) => ["critical", "serious"].includes(v.impact ?? ""));

async function run(page: Page) {
  await page.getByRole("button", { name: "▶ Run" }).click();
  await expect(page.locator(".stats-grid")).toBeVisible({ timeout: 30_000 });
}

test("main authoring view has no serious automated accessibility violations", async ({ page }) => {
  await open(page);
  const results = await new AxeBuilder({ page }).analyze();
  expect(results.violations.filter((v) => ["critical", "serious"].includes(v.impact ?? ""))).toEqual([]);
});

test("runs Futura Apartments and reports the tutorial's ~90% chance of profit", async ({ page }) => {
  await open(page);
  await expect(page.locator(".sheet .name", { hasText: "units_rented" })).toBeVisible();
  await page.locator('input[placeholder="1000"]').fill("20000");
  await page.getByRole("button", { name: "Run settings" }).click();
  await page.getByRole("dialog", { name: "Run settings" }).getByLabel("Seed").fill("7");
  await run(page);
  // Certainty is computed after the statistics appear; wait for a number, not "…".
  await expect(page.locator(".certainty .big")).toHaveText(/\d/);
  const text = await page.locator(".certainty .big").innerText();
  const value = parseFloat(text);
  expect(value).toBeGreaterThan(88);
  expect(value).toBeLessThan(93);
  // Changing the certainty range recomputes over all trials.
  await page.getByLabel("Certainty range minimum").fill("4000");
  await expect(page.locator(".certainty .big")).not.toHaveText(text);
  await expect(page.locator(".panel h3", { hasText: "Sensitivity" })).toBeVisible();
  // Editing the model marks the shown results as out of date until the next run.
  const rent = page.locator(".sheet tr", { hasText: "rent_per_unit" }).locator("input.cell");
  await rent.fill("550");
  await rent.press("Enter");
  const stale = page.getByRole("status").filter({ hasText: "The model has changed since this run" });
  await expect(stale).toBeVisible();
  await stale.getByRole("button", { name: "Run again" }).click();
  await expect(stale).toHaveCount(0);
  await expect(page.locator(".certainty .big")).toHaveText(/\d/);
});

test("distribution gallery seeds parameters from the current distribution", async ({ page }) => {
  await open(page);
  await page.locator(".sheet tr.clickable", { hasText: "units_rented" }).click();
  await expect(page.locator(".drawer .preview canvas")).toBeVisible();
  await page.locator(".chip", { hasText: /^Triangular$/ }).click();
  await expect(page.locator(".param-grid input").nth(0)).toHaveValue("30");
  await expect(page.locator(".param-grid input").nth(2)).toHaveValue("40");
  await page.getByRole("button", { name: "Apply" }).click();
  await expect(page.locator(".sheet tr.clickable .dist").first()).toHaveText(/Triangular\(30, 35, 40\)/);
});

test("gallery offers Johnson SU, kernel density and mixtures with live previews", async ({ page }) => {
  await open(page);
  await page.locator(".sheet tr.clickable", { hasText: "units_rented" }).click();
  const drawer = page.locator(".drawer");
  await expect(drawer.locator(".preview canvas")).toBeVisible();
  await page.locator(".chip", { hasText: /^Johnson SU$/ }).click();
  await expect(drawer.locator(".param-grid > label.field")).toHaveCount(6); // 4 parameters + truncation
  await expect(drawer.locator(".preview canvas")).toBeVisible();
  // Kernel density from listed values previews; over a data entry it waits for the run.
  await page.locator(".chip", { hasText: /^Kernel density$/ }).click();
  await drawer.getByLabel("Values").fill("3, 4.5, 5, 7, 9.5");
  await drawer.getByLabel("Bandwidth").selectOption("silverman");
  await expect(drawer.locator(".preview canvas")).toBeVisible();
  await drawer.getByLabel("Or data entry").fill("delays");
  await expect(drawer.locator(".preview-empty")).toContainText("data entry is read during the run");
  await drawer.getByLabel("Or data entry").fill("");
  await expect(drawer.locator(".preview canvas")).toBeVisible();
  // Mixture: weighted components, each with its own form.
  await page.locator(".chip", { hasText: /^Mixture$/ }).click();
  await expect(drawer.locator(".mixture fieldset")).toHaveCount(2);
  await drawer.getByRole("button", { name: "Add component" }).click();
  const third = drawer.locator(".mixture fieldset").nth(2);
  await third.getByLabel("Distribution").selectOption("triangular");
  await expect(third.locator("label.field")).toHaveCount(5); // weight, type, min, mode, max
  await expect(drawer.locator(".preview canvas")).toBeVisible();
  await page.getByRole("button", { name: "Apply" }).click();
  await expect(page.locator(".sheet tr.clickable", { hasText: "units_rented" }).locator(".dist")).toHaveText(/Mixture \(3 components\)/);
});

test("YAML errors are reported together and block running", async ({ page }) => {
  await open(page);
  await page.getByRole("tab", { name: "YAML" }).click();
  const editor = page.locator(".cm-content");
  await editor.click();
  // Replace the whole document with a model that has a schema error and a formula error.
  await page.keyboard.press(process.platform === "darwin" ? "Meta+A" : "Control+A");
  await page.keyboard.insertText(
    "schema: 8ball/v0\nname: broken\nassumptions:\n  a:\n    dist: { type: normal, mean: 1, sd: -2 }\nformulas:\n  b: a + ghost\noutputs:\n  b: {}\n",
  );
  await expect(page.locator(".problems")).toContainText("E005");
  await expect(page.locator(".problems")).toContainText("E021");
  await expect(page.getByRole("button", { name: "▶ Run" })).toBeDisabled();
});

test("an output that declares risk shows VaR and CVaR", async ({ page }) => {
  await open(page);
  await page.getByRole("tab", { name: "YAML" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.press(process.platform === "darwin" ? "Meta+A" : "Control+A");
  await page.keyboard.insertText(
    "schema: 8ball/v0\nname: risky\nsettings: { trials: 20000, seed: 3 }\nassumptions:\n  z:\n    dist: { type: normal, mean: 100, sd: 20 }\noutputs:\n  z: { risk: { confidence: 0.95 } }\n",
  );
  await expect(page.locator(".model-name")).toHaveText("risky");
  await page.getByRole("button", { name: "▶ Run" }).click();
  const panel = page.locator(".panel", { has: page.locator("h3", { hasText: "Tail risk" }) });
  await expect(panel).toBeVisible({ timeout: 30_000 });
  // Normal(100, 20): 5% quantile ≈ 67.1, mean of the worst 5% ≈ 58.7.
  const stat = async (k: string) => parseFloat(await panel.locator(".stat", { has: page.getByText(k, { exact: true }) }).locator("dd").innerText());
  expect(Math.abs((await stat("VaR 95%")) - 67.1)).toBeLessThan(1.5);
  expect(Math.abs((await stat("CVaR 95%")) - 58.7)).toBeLessThan(1.5);
  await expect(panel).toContainText("at least the VaR");
});

test("a text output shows its category frequencies", async ({ page }) => {
  await open(page);
  await page.getByRole("tab", { name: "YAML" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.press(process.platform === "darwin" ? "Meta+A" : "Control+A");
  await page.keyboard.insertText(
    'schema: 8ball/v0\nname: banded\nsettings: { trials: 4000, seed: 3 }\nassumptions:\n  x:\n    dist: { type: uniform, min: 0, max: 1 }\nformulas:\n  band: IF(x < 0.25, "low", "high")\noutputs:\n  band: {}\n',
  );
  await expect(page.locator(".model-name")).toHaveText("banded");
  await page.getByRole("button", { name: "▶ Run" }).click();
  const table = page.getByRole("table", { name: "Text output frequencies" });
  await expect(table).toBeVisible({ timeout: 30_000 });
  const rows = table.locator("tbody tr");
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(0).locator("td").first()).toHaveText("high");
  const share = parseFloat(await rows.nth(0).locator("td").nth(2).innerText());
  expect(Math.abs(share - 75)).toBeLessThan(3);
  expect(serious(await new AxeBuilder({ page }).include(".text-frequencies").analyze())).toEqual([]);
});

test("a per-period output that declares risk shows max drawdown", async ({ page }) => {
  await open(page);
  await page.getByRole("tab", { name: "YAML" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.press(process.platform === "darwin" ? "Meta+A" : "Control+A");
  await page.keyboard.insertText(
    "schema: 8ball/v0\nname: hill\nsettings: { trials: 200, seed: 3 }\ntimeline: { periods: 5 }\nformulas:\n  hill: 10 - (PERIOD() - 3) ^ 2\noutputs:\n  hill: { risk: {} }\n",
  );
  await expect(page.locator(".model-name")).toHaveText("hill");
  await page.getByRole("button", { name: "▶ Run" }).click();
  const panel = page.locator(".panel", { has: page.locator("h3", { hasText: "Tail risk" }) });
  await expect(panel).toBeVisible({ timeout: 30_000 });
  // hill = 6, 9, 10, 9, 6 in every trial: peak 10, then down to 6.
  for (const k of ["Max drawdown (mean)", "Max drawdown P95", "Max drawdown P99"]) {
    await expect(panel.locator(".stat", { has: page.getByText(k, { exact: true }) }).locator("dd")).toHaveText("4.00");
  }
  await expect(panel).toContainText("largest fall from a peak");
});

test("a process assumption is described in the sheet and runs as a fan chart", async ({ page }) => {
  await open(page);
  await page.getByRole("tab", { name: "YAML" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.press(process.platform === "darwin" ? "Meta+A" : "Control+A");
  await page.keyboard.insertText(
    "schema: 8ball/v0\nname: walk\nsettings: { trials: 4000, seed: 3 }\ntimeline: { periods: 12 }\nassumptions:\n  price:\n    process: { type: gbm, start: 100, drift: 0.01, volatility: 0.05 }\noutputs:\n  price: {}\n",
  );
  await expect(page.locator(".model-name")).toHaveText("walk");
  await page.getByRole("tab", { name: "Sheet" }).click();
  const row = page.locator(".sheet tr", { has: page.locator(".name", { hasText: "price" }) }).first();
  await expect(row).toContainText("GBM process (start 100, drift 0.01, volatility 0.05)");
  await expect(row.locator(".tag")).toHaveText("per period");
  await run(page);
  // Final-period mean ≈ 100·e^0.12 = 112.7.
  const mean = parseFloat(await page.locator(".stat", { has: page.getByText("Mean", { exact: true }) }).locator("dd").first().innerText());
  expect(Math.abs(mean - 112.7)).toBeLessThan(1.5);
});

test("tornado, overlay and scatter views render for Vision Research", async ({ page }) => {
  await open(page, "vision-research");
  await run(page);
  await show(page, "Results", "Tornado");
  await expect(page.locator("table.sobol tbody tr").first()).toContainText("market_penetration");
  await show(page, "Results", "Overlay & scatter");
  await expect(page.locator(".panel h3", { hasText: "Scatter" })).toContainText("rank correlation");
});

test("history records runs and explains changes", async ({ page }) => {
  const dir = mkdtempSync(join(tmpdir(), "8ball-e2e-"));
  const file = join(dir, "futura.8ball.yaml");
  copyFileSync(join(templates, "futura-apartments.8ball.yaml"), file);
  await page.goto(`/?path=${encodeURIComponent(file)}`);
  await expect(page.locator(".sheet table")).toBeVisible();
  await run(page);
  // Change rent from 500 to 550 in the sheet.
  const rent = page.locator(".sheet tr", { hasText: "rent_per_unit" }).locator("input.cell");
  await rent.fill("550");
  await rent.press("Enter");
  await show(page, "History");
  await page.locator("ol.history li", { hasText: "run" }).first().click();
  await expect(page.locator("ul.changes")).toContainText("inputs.rent_per_unit");
  await page.getByRole("button", { name: "Explain the difference" }).click();
  // 50 more per unit × ~35 units ≈ +1,750 mean profit.
  await expect(page.locator(".lead-line")).toContainText("mean +$1,7");
});

test("history compares recorded runs and flags differences beyond Monte Carlo error", async ({ page }) => {
  const dir = mkdtempSync(join(tmpdir(), "8ball-e2e-"));
  const file = join(dir, "futura.8ball.yaml");
  copyFileSync(join(templates, "futura-apartments.8ball.yaml"), file);
  await page.goto(`/?path=${encodeURIComponent(file)}`);
  await expect(page.locator(".sheet table")).toBeVisible();
  await run(page);
  const rent = page.locator(".sheet tr", { hasText: "rent_per_unit" }).locator("input.cell");
  await rent.fill("550");
  await rent.press("Enter");
  await page.getByRole("button", { name: "▶ Run" }).click();
  await show(page, "History");
  const runs = page.locator("ol.history li", { hasText: "run" });
  await expect(runs).toHaveCount(2, { timeout: 30_000 });
  const compare = page.getByRole("button", { name: /^Compare/ });
  await expect(compare).toBeDisabled();
  await runs.nth(0).getByRole("checkbox").check();
  await runs.nth(1).getByRole("checkbox").check();
  await compare.click();
  const dialog = page.getByRole("dialog", { name: "Compare runs" });
  await expect(dialog.locator("ol.compare-runs li").first()).toContainText("baseline");
  // +50 rent × ~35 units ≈ +1,750 mean profit per month: far beyond Monte Carlo error.
  const mean = dialog.locator("table.compare-table").first().locator("tr", { hasText: "Mean" });
  await expect(mean.locator(".delta.beyond")).toContainText(/\(\+\$[12],\d{3}\)/);
  await expect(mean).toContainText("beyond Monte Carlo error");
  await expect(dialog.locator("tr", { hasText: "P95" }).first().locator(".delta.beyond")).toHaveCount(0);
  expect(serious(await new AxeBuilder({ page }).include(".compare").analyze())).toEqual([]);
  await dialog.getByRole("button", { name: "Close" }).click();
  await expect(dialog).toHaveCount(0);
  // The PDF and workbook exports sit next to the HTML report (native save dialogs: desktop only).
  await page.getByRole("button", { name: "File" }).click();
  for (const name of ["Export HTML report…", "Export PDF…", "Export workbook…"]) {
    await expect(page.getByRole("menuitem", { name })).toBeVisible();
  }
  await page.keyboard.press("Escape");
});

test("time series view ranks methods, charts the forecast and adds it to the model", async ({ page }) => {
  await open(page, "airline-capacity");
  await show(page, "Forecasting", "Time series");
  await expect(page.locator(".timeseries .lead-line")).toContainText("Holt-Winters multiplicative", { timeout: 30_000 });
  await expect(page.locator(".timeseries .lead-line")).toContainText("season 12");
  await expect(page.locator("table.methods tbody tr")).toHaveCount(12);
  // The model's forecast is already in the model; Use in model adds more assumptions from it.
  await expect(page.locator(".timeseries")).toContainText("is in the model");
  // Pinning a method re-fits with only that method.
  await page.locator("table.methods tbody tr", { hasText: "Single moving average" }).click();
  await expect(page.locator(".timeseries .lead-line")).toContainText("Single moving average");
  await expect(page.locator("table.methods tbody tr")).toHaveCount(1);
  await page.getByRole("button", { name: "Compare all methods" }).click();
  await expect(page.locator("table.methods tbody tr")).toHaveCount(12);
  // A simulation run uses the forecast-backed assumption.
  await show(page, "Results", "Distribution");
  await run(page);
  await expect(page.getByText("forecast 'demand': Holt-Winters multiplicative")).toBeVisible();
  // Holdout validation measures only the sum and mean over its one window; the panel says how
  // to measure per-period coverage.
  const forecasts = page.locator(".panel", { has: page.locator("h3", { hasText: "Forecasts" }) });
  await expect(forecasts.locator("tbody tr")).toHaveCount(1);
  await expect(forecasts.locator("tbody tr")).toContainText("not measured");
  await expect(forecasts.locator("tbody tr td").nth(6)).toHaveText(/^(0\.0|100\.0)%$/);
  await expect(forecasts).toContainText("kind: rolling_windows");

  // An ad-hoc data file can be analyzed and added as a new assumption.
  await open(page);
  await show(page, "Forecasting", "Time series");
  const input = page.getByLabel("Data file path");
  await input.fill(join(templates, "data/airline-passengers.csv"));
  await input.press("Enter");
  await expect(page.locator(".timeseries .lead-line")).toContainText(/Holt-Winters|ARIMA\(/, { timeout: 30_000 });
  await page.getByRole("button", { name: "Use in model" }).click();
  await page.getByRole("tab", { name: "YAML" }).click();
  await expect(page.locator(".cm-content")).toContainText("passengers_total");
  await expect(page.locator(".cm-content")).toContainText("from_forecast");
});

test("refresh data rewrites a fetch-backed snapshot from the time series view", async ({ page }) => {
  // A scripted Prometheus-compatible server stands in for the network source.
  const start = 1704067200;
  const values = Array.from({ length: 24 }, (_, t) => [start + t * 86400, String(100 + t + (t % 7) * 3)]);
  const body = JSON.stringify({ status: "success", data: { resultType: "matrix", result: [{ metric: { job: "shop" }, values }] } });
  let requests = 0;
  const server = createServer((_req, res) => {
    requests++;
    res.setHeader("Content-Type", "application/json");
    res.end(body);
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", () => r()));
  const port = (server.address() as { port: number }).port;
  const dir = mkdtempSync(join(tmpdir(), "8ball-e2e-refresh-"));
  const file = join(dir, "refresh.8ball.yaml");
  writeFileSync(
    file,
    `schema: 8ball/v0\nname: Refresh demo\nassumptions:\n  x: { dist: { type: normal, mean: 1, sd: 1 } }\noutputs: { x: {} }\n` +
      `data:\n  load:\n    source: load.csv\n    time: timestamp\n    value: value\n` +
      `    fetch: { source: prometheus, endpoint: 'http://127.0.0.1:${port}', query: up, start: ${start}, end: ${start + 23 * 86400}, step: 86400 }\n` +
      `forecasts:\n  load_forecast: { series: load, horizon: 3, methods: [single_moving_average] }\n`,
  );
  try {
    await page.goto(`/?path=${encodeURIComponent(file)}`);
    await expect(page.locator(".model-name")).toHaveText("Refresh demo");
    await show(page, "Forecasting", "Time series");
    await page.getByRole("button", { name: "Refresh data" }).click();
    await expect(page.locator(".timeseries [role=status]")).toContainText("load: 24 values");
    await expect(page.locator(".timeseries [role=status]")).toContainText("Prometheus");
    await expect(page.locator(".timeseries .lead-line")).toContainText("Single moving average", { timeout: 30_000 });
    expect(requests).toBe(1);
    expect(readFileSync(join(dir, "load.csv"), "utf8")).toContain("id,timestamp,value");
    expect(JSON.parse(readFileSync(join(dir, "load.csv.meta.json"), "utf8")).request.source).toBe("prometheus");
  } finally {
    server.close();
  }
});

test("data source catalog previews a request and adds it as a refreshed fetch-backed entry", async ({ page }) => {
  // A scripted CSV server stands in for the network: the generic `url` source reads it over loopback.
  const csv = "day,visits\n" + Array.from({ length: 20 }, (_, i) => `2024-01-${String(i + 1).padStart(2, "0")},${100 + i}`).join("\n") + "\n";
  let requests = 0;
  const server = createServer((_req, res) => {
    requests++;
    res.setHeader("Content-Type", "text/csv");
    res.end(csv);
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", () => r()));
  const port = (server.address() as { port: number }).port;
  const dir = mkdtempSync(join(tmpdir(), "8ball-e2e-sources-"));
  const file = join(dir, "sources.8ball.yaml");
  writeFileSync(file, `schema: 8ball/v0\nname: Sources demo\nassumptions:\n  x: { dist: { type: normal, mean: 1, sd: 1 } }\noutputs: { x: {} }\n`);
  try {
    await page.goto(`/?path=${encodeURIComponent(file)}`);
    await expect(page.locator(".model-name")).toHaveText("Sources demo");
    await show(page, "Forecasting", "Time series");
    await page.getByRole("button", { name: "Data sources…" }).click();
    const panel = page.locator(".data-sources");
    // Publisher, key need and licence for every admitted source.
    await expect(panel.locator("tr", { hasText: "nasa_power" })).toContainText("NASA Langley");
    await expect(panel.locator("tr", { hasText: "eia" }).first()).toContainText("required EIA_API_KEY");
    await expect(panel.locator("tr", { hasText: "open_meteo" })).toContainText("non-commercial");
    // The request form starts from the source's example.
    await page.getByRole("button", { name: "Use holidays_govuk" }).click();
    await expect(page.getByLabel("Request JSON")).toHaveValue(/"provider": "govuk"/);
    await page.getByRole("button", { name: "Use url" }).click();
    await page.getByLabel("Request JSON").fill(
      JSON.stringify({ source: "url", url: `http://127.0.0.1:${port}/visits.csv`, format: "csv", time: "day", value: "visits" }),
    );
    await page.getByRole("button", { name: "Preview" }).click();
    const rows = page.getByRole("table", { name: "Preview rows" }).locator("tbody tr");
    await expect(rows).toHaveCount(12);
    await expect(rows.first()).toContainText("2024-01-01");
    await expect(rows.first()).toContainText("100");
    await expect(panel).toContainText("first 12 of 20 values");
    expect(existsSync(join(dir, "data"))).toBe(false);
    const axe = await new AxeBuilder({ page }).include(".data-sources").analyze();
    expect(axe.violations.filter((v) => ["critical", "serious"].includes(v.impact ?? ""))).toEqual([]);
    // Add it as a fetch-backed entry and refresh the snapshot next to the model.
    await page.getByLabel("Data entry name").fill("visits");
    await page.getByLabel("Snapshot path").fill("data/visits.csv");
    await page.getByRole("button", { name: "Add to model and refresh" }).click();
    await expect(panel.locator("[role=status]")).toContainText("Added data entry visits: 20 values");
    expect(requests).toBe(2);
    expect(readFileSync(join(dir, "data/visits.csv"), "utf8")).toContain("date,visits\n2024-01-01,100");
    expect(JSON.parse(readFileSync(join(dir, "data/visits.csv.meta.json"), "utf8")).request.source).toBe("url");
    await page.getByRole("tab", { name: "YAML" }).click();
    await expect(page.locator(".cm-content")).toContainText("data/visits.csv");
    await expect(page.locator(".cm-content")).toContainText(`http://127.0.0.1:${port}/visits.csv`);
  } finally {
    server.close();
  }
});

test("metrics import previews a Prometheus query, saves the CLI's CSV and adds a fetch-backed entry", async ({ page }) => {
  // A scripted Prometheus-compatible server stands in for the network (loopback only).
  const start = 1704067200;
  const series = (instance: string, base: number) => ({
    metric: { __name__: "cpu", instance },
    values: Array.from({ length: 6 }, (_, t) => [start + t * 3600, String(base + t * 0.5)]),
  });
  const body = JSON.stringify({ status: "success", data: { resultType: "matrix", result: [series("a", 1), series("b", 10.25)] } });
  const queries: string[] = [];
  const server = createServer((req, res) => {
    queries.push(new URL(req.url ?? "", "http://x").searchParams.get("query") ?? "");
    res.setHeader("Content-Type", "application/json");
    res.end(body);
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", () => r()));
  const port = (server.address() as { port: number }).port;
  // Expected from `8ball fetch prometheus --endpoint http://127.0.0.1:PORT --query 'avg by (instance) (cpu)'
  // --start 1704067200 --end 1704085200 --step 3600 --out cpu.csv` against the same scripted response.
  const id = (i: string) => `"{""__name__"":""cpu"",""instance"":""${i}""}"`;
  const cliCsv =
    "id,timestamp,value\n" +
    [["a", 1], ["b", 10.25]].flatMap(([i, b]) => Array.from({ length: 6 }, (_, t) => `${id(i as string)},${start + t * 3600},${(b as number) + t * 0.5}\n`)).join("");
  const dir = mkdtempSync(join(tmpdir(), "8ball-e2e-metrics-"));
  const file = join(dir, "metrics.8ball.yaml");
  writeFileSync(file, `schema: 8ball/v0\nname: Metrics demo\nassumptions:\n  x: { dist: { type: normal, mean: 1, sd: 1 } }\noutputs: { x: {} }\n`);
  try {
    await page.goto(`/?path=${encodeURIComponent(file)}`);
    await expect(page.locator(".model-name")).toHaveText("Metrics demo");
    await show(page, "Forecasting", "Time series");
    await page.getByRole("button", { name: "Data sources…" }).click();
    await page.getByRole("button", { name: "Use prometheus" }).click();
    const panel = page.locator(".data-sources");
    // The form starts from the catalog example; there is no field for a token, only a credential name.
    await expect(page.getByLabel("PromQL query")).toHaveValue("up");
    await expect(page.getByLabel("Request JSON")).toHaveCount(0);
    await page.getByLabel("Endpoint").fill(`http://127.0.0.1:${port}`);
    await page.getByLabel("PromQL query").fill("avg by (instance) (cpu)");
    await page.getByLabel("Start (Unix seconds)").fill(String(start));
    await page.getByLabel("End (Unix seconds)").fill(String(start + 5 * 3600));
    await page.getByLabel("Step (seconds)").fill("3600");
    await expect(panel).toContainText("2024-01-01T05:00:00Z");
    // Validated like the CLI: a bad step and a token pasted as the credential name are refused before any request.
    await page.getByLabel("Step (seconds)").fill("0");
    await page.getByRole("button", { name: "Preview" }).click();
    await expect(panel.locator("[role=alert]")).toContainText("step must be finite positive seconds");
    await page.getByLabel("Step (seconds)").fill("3600");
    await page.getByLabel("Credential name").fill("Bearer abc.def");
    await page.getByRole("button", { name: "Preview" }).click();
    await expect(panel.locator("[role=alert]")).toContainText("environment/keychain identifier");
    expect(queries).toEqual([]);
    await page.getByLabel("Credential name").fill("");
    await page.getByRole("button", { name: "Preview" }).click();
    const rows = page.getByRole("table", { name: "Preview rows" }).locator("tbody tr");
    await expect(rows).toHaveCount(12);
    await expect(rows.first()).toContainText('{"__name__":"cpu","instance":"a"}');
    await expect(rows.first()).toContainText(String(start));
    await expect(rows.nth(6)).toContainText('"instance":"b"');
    await expect(rows.nth(6)).toContainText("10.25");
    const axe = await new AxeBuilder({ page }).include(".data-sources").analyze();
    expect(axe.violations.filter((v) => ["critical", "serious"].includes(v.impact ?? ""))).toEqual([]);
    // Save the long-format CSV: the same file the CLI writes.
    const out = join(dir, "cpu-export.csv");
    await page.getByLabel("CSV path").fill(out);
    await page.getByRole("button", { name: "Save CSV…" }).click();
    await expect(panel.locator("[role=status]")).toContainText("Saved 12 values (2 series)");
    expect(readFileSync(out, "utf8")).toBe(cliCsv);
    // Or add it as a fetch-backed data entry whose snapshot is refreshed next to the model.
    await page.getByLabel("Data entry name").fill("cpu");
    await page.getByLabel("Snapshot path").fill("data/cpu.csv");
    await page.getByRole("button", { name: "Add to model and refresh" }).click();
    await expect(panel.locator("[role=status]")).toContainText("Added data entry cpu: 12 values");
    expect(readFileSync(join(dir, "data/cpu.csv"), "utf8")).toBe(cliCsv);
    expect(queries).toEqual(Array(3).fill("avg by (instance) (cpu)"));
    await page.getByRole("tab", { name: "YAML" }).click();
    await expect(page.locator(".cm-content")).toContainText("source: prometheus");
    await expect(page.locator(".cm-content")).toContainText("time: timestamp");
    await expect(page.locator(".cm-content")).not.toContainText("bearer_token_env");
  } finally {
    server.close();
  }
});

test("rolling-window validation reports forecast interval coverage in Results", async ({ page }) => {
  await open(page);
  await page.getByRole("tab", { name: "YAML" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.press(process.platform === "darwin" ? "Meta+A" : "Control+A");
  await page.keyboard.insertText(
    "schema: 8ball/v0\nname: checked\nsettings: { trials: 2000, seed: 3 }\ndata:\n  passengers: { source: data/airline-passengers.csv, time: month, value: passengers }\nforecasts:\n  demand: { series: passengers, horizon: 12, methods: [holt_winters_multiplicative], validation: { kind: rolling_windows, size: 36, stride: 2 } }\nassumptions:\n  total: { from_forecast: { forecast: demand, aggregate: sum } }\noutputs:\n  total: {}\n",
  );
  await expect(page.locator(".model-name")).toHaveText("checked");
  await run(page);
  const row = page.locator(".panel", { has: page.locator("h3", { hasText: "Forecasts" }) }).locator("tbody tr");
  await expect(row).toHaveCount(1);
  const cells = row.locator("td");
  await expect(cells.nth(0)).toHaveText("demand");
  await expect(cells.nth(2)).toHaveText("144");
  await expect(cells.nth(3)).toHaveText(/^\d+% (model|conformal)$/);
  await expect(cells.nth(4)).toHaveText(/^\d+\.\d%$/);
  await expect(cells.nth(5)).toHaveText(/^\d+\.\d%$/);
  await expect(cells.nth(6)).toHaveText(/^\d+\.\d%$/); // sum over each window
  await expect(cells.nth(7)).toHaveText(/^\d+\.\d%$/); // mean over each window
  await expect(cells.nth(8)).toHaveText("—"); // local file: no vintages to switch to
  // The Time series view analyses the same forecast with its rolling-window settings.
  await show(page, "Forecasting", "Time series");
  await expect(page.getByLabel("Validation", { exact: true })).toHaveValue("rolling_windows");
  await expect(page.getByLabel("Validation stride")).toHaveValue("2");
  await expect(page.locator(".timeseries .lead-line")).toContainText("observations", { timeout: 30_000 });
  await expect(page.locator(".timeseries")).toContainText("rolling windows, 36");
});

test("GARCH volatility forecast shows volatility and backs an assumption", async ({ page }) => {
  await open(page);
  await show(page, "Forecasting", "Time series");
  const input = page.getByLabel("Data file path");
  await input.fill(join(templates, "data/garch-returns.csv"));
  await input.press("Enter");
  await expect(page.locator("table.methods tbody tr").first()).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Volatility (GARCH)" }).click();
  await expect(page.locator(".timeseries .lead-line")).toContainText("GARCH(1,1)", { timeout: 30_000 });
  await expect(page.locator(".timeseries")).toContainText("long-run volatility");
  await expect(page.locator("th", { hasText: "Volatility" })).toBeVisible();
  await page.getByRole("button", { name: "Use in model" }).click();
  await page.getByRole("tab", { name: "YAML" }).click();
  await expect(page.locator(".cm-content")).toContainText("garch");
  // The model accepts `methods: [garch]` (only the "unused assumption" hint is expected).
  await expect(page.locator(".problems")).not.toContainText(/E0\d\d/);
  await expect(page.locator(".problems")).toContainText("W101");
});

test("data test panel runs a correlation test with checks and a plain-language reading", async ({ page }) => {
  await open(page, "toledo-gas");
  await show(page, "Forecasting", "Time series");
  await expect(page.locator(".timeseries .lead-line")).toContainText("observations", { timeout: 30_000 });
  await page.locator(".stat-test summary").click();
  await page.getByLabel("Test kind").selectOption("pearson");
  await page.getByLabel("Test column").selectOption("usage_ft3");
  await page.getByLabel("Test second column").selectOption("avg_temperature_f");
  await page.getByRole("button", { name: "Run test" }).click();
  const result = page.locator(".stat-test-result");
  await expect(result).toContainText("Pearson correlation test", { timeout: 30_000 });
  await expect(result).toContainText("usage_ft3: n = 72");
  await expect(result.locator(".checks li")).toHaveCount(2);
  await expect(result.locator(".interpretation")).toContainText("negative association");
  // A grouped test without a group column explains what is missing.
  await page.getByLabel("Test kind").selectOption("anova");
  await page.getByRole("button", { name: "Run test" }).click();
  await expect(page.locator(".stat-test .banner")).toContainText("needs `group`");
});

test("a significant ANOVA offers Tukey HSD pairs; one-sided tests are labelled", async ({ page }) => {
  const dir = mkdtempSync(join(tmpdir(), "8ball-e2e-posthoc-"));
  const file = join(dir, "plants.csv");
  const rows = Array.from({ length: 36 }, (_, i) => {
    const plant = ["a", "b", "c"][i % 3];
    const month = `${2021 + Math.floor(i / 12)}-${String((i % 12) + 1).padStart(2, "0")}-01`;
    return `${month},${plant},${(100 + (plant === "b" ? 25 : 0) + ((i * 7) % 11)).toFixed(1)}`;
  });
  writeFileSync(file, `month,plant,output\n${rows.join("\n")}\n`);
  await open(page);
  await show(page, "Forecasting", "Time series");
  const input = page.getByLabel("Data file path");
  await input.fill(file);
  await input.press("Enter");
  await expect(page.locator(".timeseries .lead-line")).toContainText("observations", { timeout: 30_000 });
  await page.locator(".stat-test summary").click();
  await page.getByLabel("Test kind").selectOption("anova");
  await page.getByLabel("Test column").selectOption("output");
  await page.getByLabel("Test group column").selectOption("plant");
  await page.getByRole("button", { name: "Run test" }).click();
  const result = page.locator(".stat-test-result");
  await expect(result).toContainText("one-way ANOVA", { timeout: 30_000 });
  await result.getByRole("button", { name: "Which groups differ? (Tukey HSD)" }).click();
  const pairs = page.getByRole("table", { name: "Pairwise comparisons" }).locator("tbody tr");
  await expect(pairs).toHaveCount(3, { timeout: 30_000 });
  await expect(pairs.first()).toContainText("a vs b");
  await expect(pairs.first()).toContainText("*");
  await expect(result.locator(".interpretation")).toContainText("Tukey HSD: 2 of 3 pairs differ");
  expect(serious(await new AxeBuilder({ page }).include(".stat-test").analyze())).toEqual([]);
  // One-sided: the alternative is chosen next to the test and shown with the p-value.
  await page.getByLabel("Test kind").selectOption("one_sample_t");
  await page.getByLabel("Alternative hypothesis").selectOption("less");
  await page.getByRole("button", { name: "Run test" }).click();
  await expect(result).toContainText("one-sided, less", { timeout: 30_000 });
});

test("regression view fits least squares on data columns", async ({ page }) => {
  await open(page);
  await show(page, "Data", "Regression");
  await page.getByLabel("Regression data file").fill(join(templates, "data/toledo-gas.csv"));
  await page.getByLabel("Outcome column").fill("usage_ft3");
  await page.getByLabel("Predictor columns").fill("avg_temperature_f, permits");
  await page.getByRole("button", { name: "Fit", exact: true }).click();
  const coefs = page.getByRole("table", { name: "Regression coefficients" }).locator("tbody tr");
  await expect(coefs).toHaveCount(3, { timeout: 30_000 });
  await expect(coefs.nth(1)).toContainText("avg_temperature_f");
  await expect(page.locator(".regression-result")).toContainText("R² = ");
  await expect(page.locator(".regression-result .interpretation")).toContainText("Significant at the 5% level: avg_temperature_f");
  expect(serious(await new AxeBuilder({ page }).include('[data-testid="regression-view"]').analyze())).toEqual([]);
  // A non-binary outcome explains itself.
  await page.getByLabel("Logistic (binary outcome)").check();
  await page.getByRole("button", { name: "Fit", exact: true }).click();
  await expect(page.locator(".regression-view [role=alert]")).toContainText("binary outcome");
});

test("estimate view reports price elasticity and promotion lift", async ({ page }) => {
  await open(page);
  await show(page, "Data", "Estimate");
  const view = page.getByTestId("estimate-view");
  await page.getByLabel("Sales data file").fill(join(templates, "data/beauty-mascara-weekly-sales.csv"));
  await page.getByLabel("Promotion column").fill("promotion");
  await page.getByLabel("Seasonality").selectOption("month");
  await page.getByLabel("Holidays file").fill(join(templates, "data/us-retail-holidays.csv"));
  await page.getByRole("button", { name: "Estimate", exact: true }).click();
  // As `8ball estimate elasticity`: −2.84 (95% CI −3.15 to −2.54) on data generated with −2.8.
  await expect(view.locator(".estimate-result h3")).toContainText("Price elasticity −2.84", { timeout: 30_000 });
  await expect(view.locator(".estimate-result h3")).toContainText("95% CI −3.15 to −2.54");
  const terms = page.getByRole("table", { name: "Elasticity regression" }).locator("tbody tr");
  await expect(terms).toHaveCount(15);
  await expect(terms.last()).toContainText("holiday");
  await expect(view.locator(".interpretation")).toContainText("demand is elastic");
  expect(serious(await new AxeBuilder({ page }).include('[data-testid="estimate-view"]').analyze())).toEqual([]);

  await page.getByLabel("Estimate kind").selectOption("lift");
  await page.getByLabel("Sales data file").fill(join(templates, "data/beauty-serum-weekly-sales.csv"));
  await page.getByLabel("Holidays file").fill("");
  await page.getByLabel("Dip periods").fill("2");
  await page.getByRole("button", { name: "Estimate", exact: true }).click();
  const promos = page.getByRole("table", { name: "Promotions" }).locator("tbody tr");
  await expect(promos).toHaveCount(11, { timeout: 30_000 });
  await expect(promos.first()).toContainText("2024-02-19");
  await expect(view.locator(".estimate-result h3")).toContainText("Average lift 46.0%");
  await expect(view.locator(".estimate-result h3")).toContainText("dip −9.1%");
  await expect(page.getByRole("table", { name: "Baseline regression" }).locator("tbody tr").nth(1)).toContainText("trend");
  expect(serious(await new AxeBuilder({ page }).include('[data-testid="estimate-view"]').analyze())).toEqual([]);

  // Zero sales cannot be logged: the error names the period.
  await page.getByLabel("Estimate kind").selectOption("elasticity");
  await page.getByLabel("Units column").fill("promotion");
  await page.getByRole("button", { name: "Estimate", exact: true }).click();
  await expect(view.locator("[role=alert]")).toContainText("units must be > 0");
});

test("regression forecast for Toledo Gas shows coefficients and responds to regressor choices", async ({ page }) => {
  await open(page, "toledo-gas");
  await show(page, "Forecasting", "Time series");
  await expect(page.locator(".timeseries .lead-line")).toContainText("observations", { timeout: 30_000 });
  // Pin regression to inspect it; unbiased holdout is free to prefer a time-series method.
  await page.locator("table.methods tbody tr", { hasText: "Standard regression" }).click();
  await expect(page.locator(".timeseries .lead-line")).toContainText("Standard regression", { timeout: 30_000 });
  await expect(page.locator(".regression tbody tr")).toHaveCount(4);
  await expect(page.locator(".regression tbody tr", { hasText: "permits (lag 1)" })).toBeVisible();
  // The data profile lists every column with its type and statistics.
  await page.locator(".data-profile summary").click();
  await expect(page.locator(".data-profile")).toContainText("72 rows · 5 columns");
  await expect(page.locator(".data-profile tbody tr", { hasText: "avg_temperature_f" }).first()).toContainText("number");
  await expect(page.locator(".data-profile tbody tr", { hasText: "month" }).first()).toContainText("date");
  // Dropping temperature, the main driver, leaves a regression that no longer wins.
  await page.getByLabel("Regressor avg_temperature_f").uncheck();
  await expect(page.locator(".regression tbody tr")).toHaveCount(3);
  await page.getByRole("button", { name: "Compare all methods" }).click();
  await expect(page.locator(".timeseries .lead-line")).not.toContainText("regression");
});

test("events are marked, estimated and carried into the forecast", async ({ page }) => {
  await open(page, "airline-capacity");
  await show(page, "Forecasting", "Time series");
  await expect(page.locator(".timeseries .lead-line")).toContainText("observations", { timeout: 30_000 });
  await page.getByRole("button", { name: "+ Event" }).click();
  await page.getByLabel("Event 1 name").fill("summer");
  await page.getByLabel("Event 1 start").fill("1949-07");
  await page.getByLabel("Event 1 repeat").fill("12");
  await expect(page.locator(".event-row")).toContainText("in forecast ×1", { timeout: 30_000 });
  await expect(page.locator(".event-row")).toContainText("effect");
  // A date outside the data is reported without losing the view.
  await page.getByLabel("Event 1 start").fill("1890-01");
  await expect(page.locator(".banner.bad")).toContainText("no period matches");
  await expect(page.locator(".timeseries .lead-line")).toBeVisible();
});

test("holiday dates from a data entry become a forecast event", async ({ page }) => {
  const dir = mkdtempSync(join(tmpdir(), "8ball-e2e-events-from-"));
  const file = join(dir, "events.8ball.yaml");
  let sales = "month,sales\n";
  for (let i = 0; i < 48; i++) sales += `${2020 + Math.floor(i / 12)}-${String((i % 12) + 1).padStart(2, "0")}-01,${100 + i + (i % 12 === 11 ? 40 : 0)}\n`;
  writeFileSync(join(dir, "sales.csv"), sales);
  writeFileSync(join(dir, "xmas.csv"), "date,holiday\n" + [2020, 2021, 2022, 2023, 2024].map((y) => `${y}-12-25,1\n`).join(""));
  writeFileSync(
    file,
    `schema: 8ball/v0\nname: Events from data\nassumptions:\n  x: { dist: { type: normal, mean: 1, sd: 1 } }\noutputs: { x: {} }\n` +
      `data:\n  sales: { source: sales.csv, time: month, value: sales }\n  xmas: { source: xmas.csv, time: date, value: holiday }\n` +
      `forecasts:\n  sales_forecast: { series: sales, horizon: 12, events_from: xmas }\n`,
  );
  await page.goto(`/?path=${encodeURIComponent(file)}`);
  await expect(page.locator(".model-name")).toHaveText("Events from data");
  await show(page, "Forecasting", "Time series");
  const row = page.locator(".event-row", { hasText: "dates from xmas" });
  await expect(row).toContainText("4 past", { timeout: 30_000 });
  await expect(row).toContainText("in forecast ×1");
  // Removed, then added back from the model's data entries.
  await page.getByLabel("Remove events from xmas").click();
  await expect(row).toHaveCount(0);
  await page.getByLabel("Events from data").selectOption("xmas");
  await expect(row).toContainText("in forecast ×1", { timeout: 30_000 });
});

test("optimization finds a feasible plan and applies it to the model", async ({ page }) => {
  await open(page, "inventory-order");
  await show(page, "Decisions", "Optimize");
  await page.getByRole("button", { name: "▶ Optimize" }).click();
  await expect(page.locator(".optimize .lead-line")).toContainText("Every combination", { timeout: 60_000 });
  await expect(page.locator(".optimize .solution")).toContainText("Best solution");
  await expect(page.locator(".optimize .solution")).toContainText("with_express");
  await page.getByRole("button", { name: "Apply to model" }).click();
  await page.getByRole("tab", { name: "YAML" }).click();
  await expect(page.locator(".cm-content")).toContainText("initial: 2100");

  // Two objectives give a Pareto front.
  await open(page, "loan-process-improvement");
  await show(page, "Decisions", "Optimize");
  await page.getByRole("button", { name: "▶ Optimize" }).click();
  await expect(page.locator(".optimize .panel b", { hasText: "Pareto front" })).toBeVisible({ timeout: 60_000 });
  expect(await page.locator("table.solutions tbody tr").count()).toBeGreaterThanOrEqual(5);
  await page.locator("table.solutions tbody tr").nth(2).click();
  await expect(page.locator(".optimize .solution b")).toContainText("Solution #");
});


test("frontier sweeps the mean-CVaR trade-off of the allocation template", async ({ page }) => {
  await open(page, "cvar-allocation");
  await show(page, "Decisions", "Optimize");
  await page.getByLabel("Max candidates").fill("30");
  await page.getByLabel("Trials per candidate").fill("1000");
  await page.getByRole("button", { name: "Frontier", exact: true }).click();
  await expect(page.locator(".optimize .frontier b")).toContainText("Efficient frontier", { timeout: 60_000 });
  expect(await page.locator(".optimize .frontier tbody tr").count()).toBeGreaterThanOrEqual(4);
  await expect(page.locator(".optimize .frontier tbody tr").first()).toContainText("risky_share=");
});

test("frontier shows progress and Cancel keeps the finished points as a partial frontier", async ({ page }) => {
  await open(page, "cvar-allocation");
  await show(page, "Decisions", "Optimize");
  // The bridge spaces progress events 10 ms apart (playwright.config.ts), so each point takes ≥ 4 s here.
  await page.getByLabel("Max candidates").fill("400");
  await page.getByLabel("Trials per candidate").fill("4000");
  await page.getByRole("button", { name: "Frontier", exact: true }).click();
  const status = page.locator(".optimize [role=status]");
  await expect(status).toContainText(/Frontier point 1 of 8 · \d+ \/ 400 candidates/, { timeout: 60_000 });
  // Both ends are optimized first; cancel during the third point.
  await expect(status).toContainText(/Frontier point 3 of \d+ · [1-9]\d* \/ 400 candidates/, { timeout: 120_000 });
  await page.getByRole("button", { name: "■ Cancel" }).click();
  const panel = page.locator(".optimize .frontier");
  await expect(panel.locator("b")).toContainText("Partial efficient frontier", { timeout: 30_000 });
  await expect(panel).toContainText("Cancelled: showing only the points finished before Cancel");
  const rows = await panel.locator("tbody tr").count();
  expect(rows).toBeGreaterThanOrEqual(1);
  expect(rows).toBeLessThanOrEqual(2);
  await expect(page.getByRole("button", { name: "Frontier", exact: true })).toBeEnabled();
  const results = await new AxeBuilder({ page }).include(".optimize").analyze();
  expect(serious(results)).toEqual([]);
});

test("islands setting is written to the model and used by optimize and frontier runs", async ({ page }) => {
  // Expected from `8ball optimize templates/cvar-allocation.8ball.yaml --max-candidates 60 --trials 1000 --islands N`
  // (model seed 5): N=3 → best risky_share 0.61891, mean 8.0960; N=1 → 0.62015, 8.1021. And from
  // `8ball frontier … --points 8 --max-candidates 30 --trials 1000 --islands N`: second point risky_share 0.83013 (N=3), 0.87224 (N=1).
  await open(page, "cvar-allocation");
  await show(page, "Decisions", "Optimize");
  await expect(page.getByLabel("Islands", { exact: true })).toHaveValue("1");
  await page.getByLabel("Max candidates").fill("60");
  await page.getByLabel("Trials per candidate").fill("1000");
  await page.getByLabel("Islands", { exact: true }).fill("0");
  await expect(page.locator(".optimize [role=alert]")).toContainText("at least 1");
  await expect(page.getByRole("button", { name: "▶ Optimize" })).toBeDisabled();
  await page.getByLabel("Islands", { exact: true }).fill("3");
  await page.getByRole("tab", { name: "YAML" }).click();
  await expect(page.locator(".cm-content")).toContainText("islands: 3");
  await page.getByRole("button", { name: "▶ Optimize" }).click();
  const solution = page.locator(".optimize .solution");
  await expect(solution).toContainText("Best solution", { timeout: 60_000 });
  await expect(solution).toContainText("0.6189");
  await expect(solution).toContainText("8.10");
  await page.getByLabel("Max candidates").fill("30");
  await page.getByRole("button", { name: "Frontier", exact: true }).click();
  await expect(page.locator(".optimize .frontier tbody tr").nth(1)).toContainText("risky_share=0.8301", { timeout: 60_000 });
  // 1 = off: the key is removed and runs use a single population.
  await page.getByLabel("Islands", { exact: true }).fill("1");
  await expect(page.locator(".cm-content")).not.toContainText("islands:");
  await page.getByRole("button", { name: "Frontier", exact: true }).click();
  await expect(page.locator(".optimize .frontier tbody tr").nth(1)).toContainText("risky_share=0.8722", { timeout: 60_000 });
  await page.getByLabel("Max candidates").fill("60");
  await page.getByRole("button", { name: "▶ Optimize" }).click();
  await expect(solution).toContainText("0.6201", { timeout: 60_000 });
  const results = await new AxeBuilder({ page }).include(".optimize").analyze();
  expect(results.violations.filter((v) => ["critical", "serious"].includes(v.impact ?? ""))).toEqual([]);
});

test("assistant builds a model through a (mock) local LLM and the user adopts it", async ({ page }) => {
  // An OpenAI-compatible endpoint scripted like a local model server.
  const model = "schema: 8ball/v0\nname: Coffee shop\ninputs: { rent: 72000 }\nassumptions:\n  customers: { dist: { type: triangular, min: 150, mode: 220, max: 300 } }\n  spend: { dist: { type: normal, mean: 7, sd: 1 } }\nformulas:\n  profit: customers * spend * 360 * 0.35 - rent\noutputs:\n  profit: { certainty: { min: 0 } }\n";
  const replies = ["```yaml\n" + model + "```\nAssumed 360 trading days and a 35% margin.", "Profit is positive in most simulated years."];
  let n = 0;
  const server = createServer((req, res) => {
    let body = "";
    req.on("data", (c) => (body += c));
    req.on("end", () => {
      res.setHeader("Content-Type", "application/json");
      if (req.url?.endsWith("/models")) return res.end(JSON.stringify({ data: [{ id: "mock" }] }));
      res.end(JSON.stringify({ choices: [{ message: { role: "assistant", content: replies[Math.min(n++, replies.length - 1)] } }] }));
    });
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", () => r()));
  const port = (server.address() as { port: number }).port;
  try {
    await open(page);
    await page.getByRole("button", { name: "✦ Assistant" }).click();
    await page.getByLabel("LLM").fill(`http://127.0.0.1:${port}/v1#mock`);
    await page.getByLabel("Model request").fill("A coffee shop with uncertain customers and spend");
    await page.getByRole("button", { name: "New model" }).click();
    await expect(page.locator(".assistant .panel")).toContainText("Valid model");
    await page.getByRole("button", { name: "Use this model" }).click();
    await expect(page.locator(".model-name")).toHaveText("Coffee shop");
    await page.getByRole("button", { name: "Explain results" }).click();
    await expect(page.locator(".assistant .explanation")).toContainText("positive in most");
  } finally {
    server.close();
  }
});

test("panel view backtests many series, reports coverage and reconciles a hierarchy", async ({ page }) => {
  await open(page);
  await show(page, "Forecasting", "Many series (panel)");
  await page.getByLabel("Panel data file").fill(join(templates, "data/store-sales.csv"));
  await page.getByLabel("ID column").fill("store");
  // 24 windows give lead 6 nineteen errors, enough for a 95% conformal interval.
  await page.getByLabel("Backtest length").fill("24");
  await page.getByTestId("panel-run").click();
  const summary = page.getByTestId("panel-summary");
  await expect(summary).toContainText("Pooled sMAPE", { timeout: 60_000 });
  await expect(page.getByTestId("panel-coverage")).toContainText("80%");
  await expect(page.getByTestId("panel-series").locator("tbody tr")).toHaveCount(6);
  await expect(page.getByTestId("panel-series")).toContainText("conformal");
  await page.getByLabel("Hierarchy edges").fill("north,shop_a\nnorth,shop_b\nsouth,shop_c\nsouth,shop_d");
  // Point reconciliation of the forecasts above.
  await page.getByLabel("Forecast every level from the data").uncheck();
  await page.getByLabel("Reconciliation method").selectOption("top_down");
  await page.getByTestId("panel-reconcile").click();
  const table = page.getByTestId("panel-reconciled");
  await expect(table.locator("tbody tr")).toHaveCount(6);
  await expect(table).toContainText("north");
  // From the data: parents built from leaves (the file's own region rows are ignored), MinT, intervals.
  await page.getByLabel("Forecast every level from the data").check();
  await page.getByLabel("Reconciliation method").selectOption("mint_shrink");
  await page.getByTestId("panel-reconcile").click();
  await expect(table).toContainText("interval", { timeout: 60_000 });
  await expect(page.getByTestId("panel-view")).toContainText("same dates");
  await expect(page.getByTestId("panel-view")).toContainText("ignored");
  const results = await new AxeBuilder({ page }).include('[data-testid="panel-view"]').analyze();
  expect(results.violations.filter((v) => ["critical", "serious"].includes(v.impact ?? ""))).toEqual([]);
});

test("classify view shows the ABC/XYZ matrix, sorts items and exports the CLI's CSV", async ({ page }) => {
  // Expected from `8ball classify templates/data/store-sales.csv --id store --value sales --time month --x 0.18 --y 0.19 --out classes.csv`.
  const cliCsv = [
    "id,abc,xyz,total,share,cumulative_share,mean,cv,demand_class",
    "north,A,Y,12583.500000000004,0.3409423431234422,0.3409423431234422,262.15625000000006,0.18625031018220514,smooth",
    "shop_a,A,Z,7623.800000000001,0.20656226292402735,0.5475046060474695,158.82916666666668,0.1950682127511069,smooth",
    "south,A,X,5870.5,0.15905765687655793,0.7065622629240275,122.30208333333333,0.17030978208138128,smooth",
    "shop_b,A,Y,4959.700000000001,0.13438008019941478,0.8409423431234422,103.32708333333335,0.18490231993923964,smooth",
    "shop_c,B,X,3554.3999999999996,0.09630432426574183,0.937246667389184,74.05,0.16544667736389207,smooth",
    "shop_d,B,Z,2316.0999999999995,0.06275333261081607,1.0000000000000002,48.252083333333324,0.19112938463242424,smooth",
  ].join("\n") + "\n";
  await open(page);
  await show(page, "Data", "Classify (ABC/XYZ)");
  // The tool's defaults are prefilled.
  await expect(page.getByLabel("Cut-off a")).toHaveValue("0.8");
  await expect(page.getByLabel("Cut-off y")).toHaveValue("1");
  await page.getByLabel("Classification data file").fill(join(templates, "data/store-sales.csv"));
  await page.getByLabel("Item ID column").fill("store");
  await page.getByLabel("Value column").fill("sales");
  await page.getByLabel("Period column").fill("month");
  await page.getByLabel("Cut-off x").fill("0.18");
  await page.getByLabel("Cut-off y").fill("0.19");
  await page.getByRole("button", { name: "Classify", exact: true }).click();
  const matrix = page.getByRole("table", { name: "ABC/XYZ matrix" });
  const cell = (c: string) => matrix.locator(`[data-cell=${c}]`);
  await expect(cell("AX")).toHaveText("1");
  await expect(cell("AY")).toHaveText("2");
  await expect(cell("AZ")).toHaveText("1");
  await expect(cell("BX")).toHaveText("1");
  await expect(cell("BY")).toHaveText("0");
  await expect(cell("BZ")).toHaveText("1");
  await expect(cell("CX")).toHaveText("0");
  const items = page.getByRole("table", { name: "Item classes" }).locator("tbody tr");
  await expect(items).toHaveCount(6);
  await expect(items.first()).toContainText("north");
  await expect(items.first()).toContainText("34.1%");
  // Sort by CV, lowest first.
  await page.getByRole("button", { name: "CV" }).click();
  await page.getByRole("button", { name: /^CV/ }).click();
  await expect(items.first()).toContainText("shop_c");
  await expect(items.first()).toContainText("0.165");
  const out = join(mkdtempSync(join(tmpdir(), "8ball-e2e-classify-")), "classes.csv");
  await page.getByLabel("Export path").fill(out);
  await page.getByRole("button", { name: "Export CSV…" }).click();
  await expect(page.locator(".classify [role=status]")).toContainText("Exported 6 items");
  expect(readFileSync(out, "utf8")).toBe(cliCsv);
  const results = await new AxeBuilder({ page }).include('[data-testid="classify-view"]').analyze();
  expect(results.violations.filter((v) => ["critical", "serious"].includes(v.impact ?? ""))).toEqual([]);
});

test("prepare view edits a data entry's steps with a live preview and saves them to the model", async ({ page }) => {
  // Expected from templates/data/shop-sales.csv (store,month,sales): shops a and b, sorted by sales (stable).
  const rows = readFileSync(join(templates, "data/shop-sales.csv"), "utf8").trim().split("\n").slice(1).map((l) => l.split(","));
  const ab = rows.filter((r) => r[0] === "shop_a" || r[0] === "shop_b");
  const top = [...ab].sort((p, q) => Number(q[2]) - Number(p[2]))[0];
  await open(page, "shop-hierarchy-plan");
  await show(page, "Data", "Prepare");
  const view = page.getByTestId("prepare-view");
  await expect(page.getByLabel("Data to prepare")).toHaveValue("shops");
  const preview = view.getByRole("table", { name: "Prepared data preview" });
  await expect(preview.locator("tbody tr")).toHaveCount(20);
  await expect(view).toContainText("192 rows read");
  const add = async (kind: string) => {
    await page.getByLabel("Step kind").selectOption(kind);
    await page.getByRole("button", { name: "Add step" }).click();
  };
  const field = (n: number, label: string) => page.getByLabel(`Step ${n} ${label}`, { exact: true });

  await add("filter");
  await field(1, "Keep rows where").selectOption("in");
  await field(1, "Column").fill("store");
  await field(1, "Values").fill("shop_a, shop_b");
  await expect(page.getByTestId("step-1-rows")).toHaveText("192 → 96 rows");
  await add("sort");
  await field(2, "By columns").fill("sales");
  await field(2, "descending").check();
  await expect(preview.locator("tbody tr").first()).toContainText(`${top[0]}${top[1]}${Number(top[2])}`);
  await add("select");
  await field(3, "Keep columns").fill("store, sale");
  await expect(view.getByRole("alert")).toContainText("prepare step 3 (select): no column 'sale'");
  await field(3, "Keep columns").fill("store, sales");
  await expect(view.getByRole("alert")).toHaveCount(0);
  await expect(preview.locator("thead th")).toHaveText(["store", "sales"]);
  // Reorder: select before sort, then remove the sort.
  await page.getByRole("button", { name: "Move step 3 up" }).click();
  await expect(page.getByLabel("Step 2: select")).toBeVisible();
  await expect(page.getByTestId("step-2-rows")).toHaveText("96 → 96 rows");
  await page.getByRole("button", { name: "Remove step 3" }).click();
  await expect(preview.locator("tbody tr").first()).toContainText(`${ab[0][0]}${Number(ab[0][2])}`);
  expect(serious(await new AxeBuilder({ page }).include('[data-testid="prepare-view"]').analyze())).toEqual([]);

  await page.getByRole("button", { name: "Save steps to model" }).click();
  await expect(view.getByRole("status")).toContainText("Saved 2 steps to data entry 'shops'");
  await page.getByRole("tab", { name: "YAML" }).click();
  const yaml = page.locator(".cm-content");
  await expect(yaml).toContainText("prepare:");
  await expect(yaml).toContainText("shop_b");
  await expect(yaml).toContainText("select:");
});

test("decision table and 2D simulation match the CLI on shipped templates", async ({ page }) => {
  // Expected from `8ball decision-table templates/inventory-order.8ball.yaml --vars order_qty,express_option --output profit --points 4 --trials 1000`.
  await open(page, "inventory-order");
  await show(page, "Decisions", "Decision table · 2D");
  const view = page.getByTestId("whatif-view");
  await expect(view).toContainText("order_qty: 1000 … 4000 step 50");
  await page.getByLabel("Second decision").selectOption("express_option");
  await expect(view).toContainText("express_option: standard_only, with_express");
  await page.getByLabel("Values per decision").fill("4");
  await page.getByLabel("Decision table trials").fill("1000");
  await page.getByRole("button", { name: "Run table" }).click();
  const table = page.getByRole("table", { name: "Decision table" });
  const row = (v: string) => table.locator("tbody tr", { has: page.locator("th", { hasText: new RegExp(`^${v}$`) }) });
  await expect(table.locator("thead")).toContainText("with_express");
  await expect(row("1,000").locator("td").nth(0)).toHaveText("$18,000");
  await expect(row("1,000").locator("td").nth(1)).toHaveText("$23,370");
  await expect(row("3,000").locator("td").nth(1)).toHaveText("$30,793");
  await expect(row("4,000").locator("td").nth(0)).toHaveText("$20,343");
  // Best cell: order_qty 2000 with express, 34,929.93.
  await expect(table.locator("td.best")).toHaveCount(1);
  await expect(row("2,000").locator("td").nth(1)).toHaveClass(/best/);
  await expect(row("2,000").locator("td").nth(1)).toContainText("$34,930");
  await expect(page.getByTestId("decision-best")).toHaveText("$34,930");
  await expect(view.locator(".lead-line")).toContainText("express_option = with_express, order_qty = 2,000");

  // Expected from `8ball sim2d templates/futura-apartments.8ball.yaml --uncertain operating_costs --seed 42`
  // (50 outer draws × 1000 inner trials): mean 867.58 / 2709.66 / 4368.39, P5 -1709.42 / 132.66 / 1791.39, P95 3290.58 / 5132.66 / 6791.39.
  await open(page);
  await show(page, "Decisions", "Decision table · 2D");
  await expect(view).toContainText("no decision variables");
  await expect(page.getByLabel("Outer draws")).toHaveValue("50");
  await expect(page.getByLabel("Inner trials")).toHaveValue("1000");
  await page.getByRole("checkbox", { name: "operating_costs" }).check();
  await page.getByLabel("2D seed").fill("42");
  await page.getByRole("button", { name: "Run 2D" }).click();
  const twoD = page.getByRole("table", { name: "2D simulation" });
  const cells = (k: string) => twoD.locator(`tr[data-row="profit:${k}"] td.num`);
  await expect(cells("mean")).toHaveText(["$868", "$2,710", "$4,368"]);
  await expect(cells("inner_p05")).toHaveText(["−$1,709", "$133", "$1,791"]);
  await expect(cells("inner_p95")).toHaveText(["$3,291", "$5,133", "$6,791"]);
  const results = await new AxeBuilder({ page }).include('[data-testid="whatif-view"]').analyze();
  expect(results.violations.filter((v) => ["critical", "serious"].includes(v.impact ?? ""))).toEqual([]);
});

test("an encrypted model opens through the passphrase dialog and saves encrypted", async ({ page, request }) => {
  const bridge = "http://127.0.0.1:1430/invoke";
  const file = join(mkdtempSync(join(tmpdir(), "8ball-e2e-age-")), "futura.8ball.yaml.age");
  const text = readFileSync(join(templates, "futura-apartments.8ball.yaml"), "utf8");
  await request.post(`${bridge}/set_passphrase`, { data: { passphrase: "e2e secret" } });
  await request.post(`${bridge}/write_text`, { data: { path: file, text } });
  const sealed = () => readFileSync(file);
  expect(sealed().subarray(0, 21).toString()).toBe("age-encryption.org/v1");
  // A different session passphrase is wrong for this file, so the app asks.
  await request.post(`${bridge}/set_passphrase`, { data: { passphrase: "stale" } });
  await page.goto(`/?path=${encodeURIComponent(file)}`);
  const dialog = page.getByRole("dialog", { name: "Passphrase for futura.8ball.yaml.age" });
  await expect(dialog).toContainText("Wrong passphrase");
  await dialog.getByLabel("Passphrase").fill("e2e secret");
  await dialog.getByRole("button", { name: "Unlock" }).click();
  // Each decryption derives the key with scrypt (about a second by design).
  await expect(page.locator(".model-name")).toHaveText("Futura Apartments", { timeout: 30_000 });
  await expect(dialog).toBeHidden();
  await run(page);
  const rent = page.locator(".sheet tr", { hasText: "rent_per_unit" }).locator("input.cell");
  await rent.fill("550");
  await rent.press("Enter");
  const before = sealed();
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect.poll(() => sealed().equals(before), { timeout: 30_000 }).toBe(false);
  expect(sealed().subarray(0, 21).toString()).toBe("age-encryption.org/v1");
  expect(sealed().includes("rent_per_unit")).toBe(false);
  const saved = await (await request.post(`${bridge}/read_text`, { data: { path: file } })).json();
  expect(saved).toContain("550");
});

test("a model shared on the LAN opens read-only in a second window and follows saves", async ({ page, context }) => {
  const file = join(mkdtempSync(join(tmpdir(), "8ball-e2e-share-")), "futura.8ball.yaml");
  copyFileSync(join(templates, "futura-apartments.8ball.yaml"), file);
  await page.goto(`/?path=${encodeURIComponent(file)}`);
  await expect(page.locator(".sheet table")).toBeVisible();
  // The dev bridge shares on 127.0.0.1 (CI may have no LAN address); the app uses the LAN address.
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Share on LAN" }).click();
  await expect(page.locator(".share-code")).toHaveText(/^\d{6}$/);
  const url = await page.locator(".share-url").innerText();
  const code = await page.locator(".share-code").innerText();

  const follower = await context.newPage();
  await follower.goto("/");
  await expect(follower.locator(".sheet table")).toBeVisible();
  await follower.getByRole("button", { name: "File" }).click();
  await follower.getByRole("menuitem", { name: "Open shared model…" }).click();
  await follower.getByLabel("Share URL").fill(url);
  await follower.getByLabel("Pairing code").fill(code === "000000" ? "000001" : "000000");
  await follower.getByRole("dialog").getByRole("button", { name: "Open" }).click();
  await expect(follower.getByRole("alert")).toContainText("pairing code");
  await follower.getByLabel("Pairing code").fill(code);
  await follower.getByRole("dialog").getByRole("button", { name: "Open" }).click();
  await expect(follower.getByText(/Following 127\.0\.0\.1:\d+ — read-only/)).toBeVisible();
  await expect(follower.locator(".model-name")).toHaveText("Futura Apartments");
  await expect(follower.locator(".sheet tr", { hasText: "rent_per_unit" }).locator("input.cell")).toBeDisabled();

  // The sharer saves an edit; the follower sees it within seconds.
  writeFileSync(file, readFileSync(file, "utf8").replace(/^name: .*$/m, "name: Futura Shared"));
  await expect(follower.locator(".model-name")).toHaveText("Futura Shared", { timeout: 10_000 });

  // Editing starts from a copy, which stops following.
  await follower.getByRole("button", { name: "Make a copy" }).click();
  await expect(follower.getByText(/Following/)).toHaveCount(0);
  await expect(follower.locator(".sheet tr", { hasText: "rent_per_unit" }).locator("input.cell")).toBeEnabled();
  await page.getByRole("button", { name: "Stop sharing" }).click();
  await expect(page.locator(".share-code")).toHaveCount(0);
});

test("the welcome screen shows on first launch, opens the gallery and is not shown again", async ({ browser }) => {
  // A fresh profile without the beforeEach flag: a first launch.
  const context = await browser.newContext();
  const page = await context.newPage();
  try {
    await page.goto("/");
    const welcome = page.getByRole("dialog", { name: "Welcome to 8ball" });
    await expect(welcome).toBeVisible();
    await expect(welcome.locator("ol li")).toHaveCount(3);
    await expect(welcome).toContainText("Define uncertain inputs");
    expect(serious(await new AxeBuilder({ page }).include(".welcome").analyze())).toEqual([]);
    await welcome.getByRole("button", { name: "Browse templates" }).click();
    await expect(welcome).toBeHidden();
    await expect(page.getByRole("dialog", { name: "Templates" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog", { name: "Templates" })).toBeHidden();
    // Remembered: a reload goes straight to the model.
    await page.reload();
    await expect(page.locator(".sheet table")).toBeVisible();
    await expect(page.getByRole("dialog", { name: "Welcome to 8ball" })).toHaveCount(0);
    // Dismissing with "Explore …" also sticks, and the File menu brings it back.
    await page.evaluate(() => localStorage.clear());
    await page.reload();
    await page.getByRole("button", { name: "Explore Futura Apartments" }).click();
    await expect(page.getByRole("dialog", { name: "Welcome to 8ball" })).toHaveCount(0);
    await page.getByRole("button", { name: "File" }).click();
    await page.getByRole("menuitem", { name: "Welcome & how it works" }).click();
    await expect(page.getByRole("dialog", { name: "Welcome to 8ball" })).toBeVisible();
  } finally {
    await context.close();
  }
});

test("decision tree editor rolls back, highlights the optimal path and edits nodes", async ({ page }) => {
  // Expected from `8ball tree templates/product-launch-decision-tree.8ball.yaml`: 352.5, test first,
  // launch break-even 0.382031, EVPI of the launch-now market 254.25.
  await open(page, "product-launch-decision-tree");
  await show(page, "Decisions", "Tree");
  const view = page.getByTestId("tree-view");
  await expect(page.getByTestId("tree-value")).toHaveText("352.5");
  await expect(page.getByTestId("tree-policy")).toContainText("plan → test market first; after_positive → launch; after_negative → license");
  const outline = page.getByRole("list", { name: "Rolled-back tree" });
  await expect(outline.locator('li[data-node="market_if_positive"]').first()).toHaveClass(/on-path/);
  await expect(outline.locator('li[data-node="market"]').first()).not.toHaveClass(/on-path/);
  await expect(outline.locator('li[data-node="after_positive"]').first()).toContainText("★ launch");
  const sens = page.getByRole("table", { name: "Break-even probabilities" });
  await expect(sens.locator("tr", { hasText: "market → strong" })).toContainText("0.382");
  await expect(page.getByRole("table", { name: "EVPI" }).locator("tr", { hasText: /^market/ }).first()).toContainText("254.3");
  expect(serious(await new AxeBuilder({ page }).include('[data-testid="tree-view"]').analyze())).toEqual([]);
  // A better license fee changes the policy.
  const fee = page.getByLabel("licensed payoff");
  await expect(fee).toHaveValue("license_fee");
  await fee.fill("400");
  await fee.press("Enter");
  await expect(page.getByTestId("tree-value")).toHaveText("400.0");
  await expect(page.getByTestId("tree-policy")).toContainText("plan → license");

  // A new tree: add, link, re-weight and remove nodes.
  await open(page);
  await show(page, "Decisions", "Tree");
  await view.getByRole("button", { name: "Add a decision tree" }).click();
  // go: 0.5·100 − 0.5·50 = 25 beats stop (0).
  await expect(page.getByTestId("tree-value")).toHaveText("25.00");
  await page.getByLabel("New node name").fill("big");
  await page.getByLabel("New node type").selectOption("end");
  await view.getByRole("button", { name: "Add node", exact: true }).click();
  await page.getByLabel("big payoff").fill("300");
  await page.getByLabel("big payoff").press("Enter");
  await view.getByRole("button", { name: "Add option to choice" }).click();
  await page.getByLabel("choice option 3 leads to").selectOption("big");
  await expect(page.getByTestId("tree-value")).toHaveText("300.0");
  await expect(page.getByTestId("tree-policy")).toContainText("choice → option 3");
  await view.getByRole("button", { name: "Remove node big" }).click();
  await expect(page.getByTestId("tree-value")).toHaveText("25.00");
  // Probabilities 0.2 / 0.8: go is worth 20 − 40 = −20, so stop.
  await page.getByLabel("outcome branch 1 probability").fill("0.2");
  await page.getByLabel("outcome branch 1 probability").press("Enter");
  await page.getByLabel("outcome branch 2 probability").fill("0.8");
  await page.getByLabel("outcome branch 2 probability").press("Enter");
  await expect(page.getByTestId("tree-policy")).toContainText("choice → stop");
  await expect(page.getByTestId("tree-value")).toHaveText("0");
  await view.getByRole("button", { name: "Add branch to outcome" }).click();
  await view.getByRole("button", { name: "Remove branch 3 of outcome" }).click();
  await expect(page.getByTestId("tree-policy")).toContainText("choice → stop");
  expect(serious(await new AxeBuilder({ page }).include('[data-testid="tree-view"]').analyze())).toEqual([]);
});

test("scenarios view edits named scenarios and compares them with common random numbers", async ({ page }) => {
  // Expected from `8ball scenarios templates/saas-dcf-scenarios.8ball.yaml --seed 1 --trials 2000 --json`:
  // enterprise value mean 49.62 (base), 27.25 (bear, −22.36), every scenario's mean beyond Monte Carlo error.
  await open(page, "saas-dcf-scenarios");
  await page.locator('input[placeholder="10000"]').fill("2000");
  await page.getByRole("button", { name: "Run settings" }).click();
  await page.getByRole("dialog", { name: "Run settings" }).getByLabel("Seed").fill("1");
  await page.keyboard.press("Escape");
  await show(page, "Decisions", "Scenarios");
  const view = page.getByTestId("scenarios-view");
  const chips = view.getByRole("group", { name: "Scenarios" }).getByRole("button");
  await expect(chips).toHaveText(["bear", "bull", "higher_discount_rate"]);
  await view.getByRole("button", { name: "Compare scenarios" }).click();
  await expect(page.getByTestId("scenarios-seed")).toContainText("4 runs, 2,000 trials each, seed 1 for all");
  const ev = view.locator("table.compare-table", { has: page.locator("caption", { hasText: "Enterprise value" }) });
  await expect(ev.locator("thead th")).toHaveText(["Statistic", "base", "bear", "bull", "higher_discount_rate"]);
  const mean = ev.locator("tr", { hasText: "Mean" });
  await expect(mean.locator("td").nth(0)).toHaveText("$49.62");
  await expect(mean.locator("td").nth(1)).toContainText("$27.25 (−$22.36)");
  await expect(mean.locator(".delta.beyond")).toHaveCount(3);
  await expect(ev.locator("tr", { hasText: "P95" }).locator(".delta.beyond")).toHaveCount(0);
  await expect(view.locator("ul.scenario-overrides")).toContainText("input discount_rate: 0.1 → 0.12");
  expect(serious(await new AxeBuilder({ page }).include('[data-testid="scenarios-view"]').analyze())).toEqual([]);

  // Add a scenario, rename it, and override an input and an assumption parameter.
  await view.getByLabel("New scenario name").fill("base");
  await view.getByRole("button", { name: "Add scenario" }).click();
  await expect(view.getByRole("alert")).toContainText("“base” is the base model");
  await view.getByLabel("New scenario name").fill("slow_margin");
  await view.getByRole("button", { name: "Add scenario" }).click();
  await expect(chips).toHaveText(["bear", "bull", "higher_discount_rate", "slow_margin"]);
  await view.getByLabel("Scenario name", { exact: true }).fill("slower_margins");
  await view.getByLabel("Scenario name", { exact: true }).press("Enter");
  await expect(chips.last()).toHaveText("slower_margins");
  await view.getByLabel("discount_rate in slower_margins").fill("0.11");
  await view.getByLabel("discount_rate in slower_margins").press("Enter");
  const mode = view.getByLabel("margin_step mode in slower_margins");
  await expect(mode).toHaveAttribute("placeholder", "0.06");
  await mode.fill("0.04");
  await mode.press("Enter");
  await view.getByLabel("Scenario description").fill("Margins grow more slowly.");
  await view.getByLabel("Scenario description").press("Enter");
  // A replacement distribution through the distribution editor, then reset.
  await view.locator('tr[data-assumption="churn"]').getByRole("button", { name: "Replace distribution…" }).click();
  await page.locator(".chip", { hasText: /^Triangular$/ }).click();
  await page.getByRole("button", { name: "Apply" }).click();
  await expect(view.locator('tr[data-assumption="churn"]')).toContainText("replaced: Triangular");
  await view.getByRole("button", { name: "Reset churn in slower_margins" }).click();
  await expect(view.locator('tr[data-assumption="churn"]')).not.toContainText("replaced");
  // The engine reads the edited model text: the new scenario runs with its overrides.
  await view.getByRole("button", { name: "Compare scenarios" }).click();
  await expect(ev.locator("thead th").last()).toHaveText("slower_margins");
  await expect(view.locator("ul.scenario-overrides li", { hasText: "slower_margins" })).toHaveText(
    "slower_margins — Margins grow more slowly. input discount_rate: 0.1 → 0.11; assumption margin_step (triangular): mode 0.06 → 0.04",
  );
  await expect(page.getByTestId("scenarios-seed")).toContainText("5 runs");
  expect(serious(await new AxeBuilder({ page }).include('[data-testid="scenarios-view"]').analyze())).toEqual([]);
  await view.getByRole("button", { name: "Delete scenario" }).click();
  await expect(chips).toHaveText(["bear", "bull", "higher_discount_rate"]);
  await expect(view.getByRole("status")).toContainText("compare again");
});

test("History → Diff with… lists what changed from another model file", async ({ page }) => {
  await open(page, "saas-dcf-scenarios");
  await show(page, "History");
  await page.getByRole("button", { name: "Diff with…" }).click();
  const dialog = page.getByRole("dialog", { name: "Diff with another model" });
  expect(serious(await new AxeBuilder({ page }).include(".palette").analyze())).toEqual([]);
  await dialog.getByLabel("Model file path").fill(join(templates, "nope.8ball.yaml"));
  await dialog.getByRole("button", { name: "Diff" }).click();
  await expect(dialog.getByRole("alert")).toBeVisible();
  await dialog.getByLabel("Model file path").fill(join(templates, "saas-dcf.8ball.yaml"));
  await dialog.getByRole("button", { name: "Diff" }).click();
  await expect(dialog).toHaveCount(0);
  // As `8ball diff templates/saas-dcf.8ball.yaml templates/saas-dcf-scenarios.8ball.yaml`.
  const diff = page.getByRole("region", { name: "Model diff" });
  await expect(diff.locator("h3")).toContainText("Changes from saas-dcf.8ball.yaml to this model");
  await expect(diff.locator("h3")).toContainText("3 added · 0 removed · 3 changed");
  await expect(diff.locator("ul.changes li")).toHaveText([
    "~ changed: Model name: SaaS DCF → SaaS DCF scenarios",
    "~ changed: Description: Enterprise value of a SaaS company with uncertain yearly gr… → Enterprise value of a SaaS company in a base case, a bear c…",
    "~ changed: Metadata: tags.4: (added) scenarios",
    "+ added: New scenario bear (2 overrides)",
    "+ added: New scenario bull (2 overrides)",
    "+ added: New scenario higher_discount_rate (1 override)",
  ]);
  expect(serious(await new AxeBuilder({ page }).include(".model-diff").analyze())).toEqual([]);
  // An edit shows up in the next diff.
  await show(page, "Decisions", "Scenarios");
  await page.getByTestId("scenarios-view").getByRole("button", { name: "Delete scenario" }).click();
  await show(page, "History");
  await page.getByRole("button", { name: "Diff with…" }).click();
  await page.getByLabel("Model file path").fill(join(templates, "saas-dcf.8ball.yaml"));
  await page.getByRole("button", { name: "Diff", exact: true }).click();
  await expect(page.getByRole("region", { name: "Model diff" }).locator("h3")).toContainText("2 added · 0 removed · 3 changed");
});

test("template gallery searches, filters by category and opens a template", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Templates", exact: true }).click();
  const gallery = page.getByRole("dialog", { name: "Templates" });
  const cards = gallery.locator(".template-card");
  // Every bundled template, each with its category and the description from its YAML.
  const total = await cards.count();
  expect(total).toBeGreaterThanOrEqual(23);
  const futura = gallery.locator('.template-card[data-template="futura-apartments"]');
  await expect(futura).toContainText("Real estate");
  await expect(futura).toContainText("Should you buy the Futura Apartments complex?");
  await expect(gallery.locator('.template-card[data-template="nail-salon-unit-economics"]')).toContainText("Beauty & cosmetics");
  expect(serious(await new AxeBuilder({ page }).include(".gallery-dialog").analyze())).toEqual([]);
  // Wine: the winery and wine club templates and a link to the winery tutorial.
  await expect(gallery.getByRole("link", { name: "Tutorial" })).toHaveCount(0);
  await gallery.getByRole("group", { name: "Category" }).getByRole("button", { name: "Wine", exact: true }).click();
  await expect(cards).toHaveCount(11);
  await expect(gallery.locator('.template-card[data-template="winery-frost-yield-risk"]')).toContainText("Wine");
  await expect(gallery.getByRole("link", { name: "Tutorial" })).toHaveAttribute("href", /docs\/guide\/tutorial-winery\.md$/);
  expect(serious(await new AxeBuilder({ page }).include(".gallery-dialog").analyze())).toEqual([]);
  // Beverages: the functional beverage templates and their tutorial.
  await gallery.getByRole("group", { name: "Category" }).getByRole("button", { name: "Beverages", exact: true }).click();
  await expect(cards).toHaveCount(5);
  await expect(gallery.locator('.template-card[data-template="beverage-retail-launch"]')).toContainText("Beverages");
  await expect(gallery.getByRole("link", { name: "Tutorial" })).toHaveAttribute("href", /docs\/guide\/tutorial-beverage\.md$/);
  // Real estate: Futura Apartments and the re-* templates, with the real estate tutorials page.
  await gallery.getByRole("group", { name: "Category" }).getByRole("button", { name: "Real estate", exact: true }).click();
  await expect(cards).toHaveCount(11);
  await expect(gallery.locator('.template-card[data-template="futura-apartments"]')).toBeVisible();
  await expect(gallery.locator('.template-card[data-template="re-com-multi-tenant-acquisition"]')).toContainText("Real estate");
  await expect(gallery.locator('.template-card[data-template="re-res-single-family-rental"]')).toContainText("Real estate");
  await expect(gallery.locator('.template-card[data-template="re-res-rent-vs-buy"]')).toBeVisible();
  await expect(gallery.getByRole("link", { name: "Tutorial" })).toHaveAttribute("href", /docs\/guide\/tutorial-real-estate\.md$/);
  // Decision analysis: the two product-launch trees and the five da-* templates, with the index of the tutorials.
  await gallery.getByRole("group", { name: "Category" }).getByRole("button", { name: "Decision analysis", exact: true }).click();
  await expect(cards).toHaveCount(7);
  await expect(gallery.locator('.template-card[data-template="da-market-test-value"]')).toContainText("Decision analysis");
  await expect(gallery.locator('.template-card[data-template="da-sensitivity-and-scenarios"]')).toBeVisible();
  await expect(gallery.getByRole("link", { name: "Tutorial" })).toHaveAttribute("href", /docs\/guide\/decision-analysis\.md$/);
  expect(serious(await new AxeBuilder({ page }).include(".gallery-dialog").analyze())).toEqual([]);
  // Category filter.
  await gallery.getByRole("group", { name: "Category" }).getByRole("button", { name: "Pricing & revenue" }).click();
  await expect(gallery.getByRole("group", { name: "Category" }).getByRole("button", { name: "Pricing & revenue" })).toHaveAttribute("aria-pressed", "true");
  await expect(cards).toHaveCount(3);
  await expect(gallery.locator('.template-card[data-template="segment-pricing"]')).toBeVisible();
  // Search narrows within the category, then across all of them.
  await gallery.getByLabel("Search templates").fill("seat");
  await expect(cards).toHaveCount(1);
  await gallery.getByRole("button", { name: "All", exact: true }).click();
  await gallery.getByLabel("Search templates").fill("inventory");
  await expect(gallery.locator('.template-card[data-template="inventory-order"]')).toBeVisible();
  await expect(gallery.locator('.template-card[data-template="futura-apartments"]')).toHaveCount(0);
  await gallery.getByLabel("Search templates").fill("no such template xyz");
  await expect(gallery).toContainText("No template matches");
  // Opening a template loads it and closes the gallery.
  await gallery.getByLabel("Search templates").fill("vision");
  await gallery.locator('.template-card[data-template="vision-research"]').click();
  await expect(gallery).toBeHidden();
  await expect(page.locator(".model-name")).toHaveText("Vision Research — ClearView");
});

test("problems read in plain language and jump to the sheet row or the YAML line", async ({ page }) => {
  await open(page);
  await page.getByRole("tab", { name: "YAML" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.press(process.platform === "darwin" ? "Meta+A" : "Control+A");
  await page.keyboard.insertText(
    "schema: 8ball/v0\nname: broken\nassumptions:\n  customers:\n    dist: { type: normal, mean: 300, sd: -20 }\nformulas:\n  profit: customers * spend\noutputs:\n  profit: {}\n",
  );
  const problems = page.locator(".problems");
  await expect(problems).toContainText("2 errors block running");
  const sd = problems.getByRole("button", { name: /must be > 0/ });
  await expect(sd).toContainText("assumption customers (dist.sd)");
  await expect(sd.locator("code")).toHaveText("E005");
  // A distribution problem selects the assumption's row in the sheet.
  await sd.click();
  await expect(page.getByRole("tab", { name: "Sheet" })).toHaveAttribute("aria-selected", "true");
  // Its Edit button gets the focus, so Enter opens the distribution editor.
  await expect(page.getByRole("button", { name: /^Edit distribution of customers: / })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "Define assumption customers" })).toBeVisible();
  await page.keyboard.press("Escape");
  // A formula problem focuses the formula cell.
  await problems.getByRole("button", { name: /Unknown name 'spend'/ }).click();
  await expect(page.getByLabel("Formula profit")).toBeFocused();
  // A YAML syntax error goes to its line in the YAML tab.
  await page.getByRole("tab", { name: "YAML" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.press(process.platform === "darwin" ? "Meta+A" : "Control+A");
  await page.keyboard.insertText("schema: 8ball/v0\nname: broken\nassumptions:\n  a: [\n");
  await page.getByRole("tab", { name: "Sheet" }).click();
  await problems.getByRole("button", { name: /YAML line/ }).click();
  await expect(page.getByRole("tab", { name: "YAML" })).toHaveAttribute("aria-selected", "true");
  await expect(page.locator(".cm-editor")).toHaveClass(/cm-focused/);
});

test("analysis views are grouped by task and navigable by keyboard", async ({ page }) => {
  await open(page);
  const groups = page.getByRole("tablist", { name: "Analysis" });
  await expect(groups.getByRole("tab")).toHaveText(["Results", "Forecasting", "Decisions", "Data", "History"]);
  const results = groups.getByRole("tab", { name: "Results" });
  await expect(results).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("tablist", { name: "Results views" }).getByRole("tab")).toHaveText(["Distribution", "Tornado", "Overlay & scatter", "Fit to data", "Precision (bootstrap)"]);
  // Before a run, the results say what to do next and offer to run.
  await expect(page.locator(".chart-empty")).toContainText("Run the model");
  // Roving focus: one tab stop per tablist; arrows move and select.
  await expect(results).toHaveAttribute("tabindex", "0");
  await expect(groups.getByRole("tab", { name: "Decisions" })).toHaveAttribute("tabindex", "-1");
  await results.focus();
  await page.keyboard.press("ArrowRight");
  const forecasting = groups.getByRole("tab", { name: "Forecasting" });
  await expect(forecasting).toBeFocused();
  await expect(forecasting).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("tabpanel", { name: "Forecasting" })).toBeVisible();
  await expect(page.getByRole("tablist", { name: "Forecasting views" }).getByRole("tab")).toHaveText(["Time series", "Many series (panel)"]);
  await page.keyboard.press("End");
  await expect(groups.getByRole("tab", { name: "History" })).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(results).toBeFocused();
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  await expect(groups.getByRole("tab", { name: "Data" })).toHaveAttribute("aria-selected", "true");
  // Into the group's views: Tab reaches the selected view tab, arrows switch views.
  await page.keyboard.press("Tab");
  const views = page.getByRole("tablist", { name: "Data views" });
  await expect(views.getByRole("tab", { name: "Classify (ABC/XYZ)" })).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(views.getByRole("tab", { name: "Data sources" })).toHaveAttribute("aria-selected", "true");
  await expect(page.locator(".data-sources")).toBeVisible();
  // A group remembers its last view.
  await show(page, "Results");
  await show(page, "Data");
  await expect(views.getByRole("tab", { name: "Data sources" })).toHaveAttribute("aria-selected", "true");
  expect(serious(await new AxeBuilder({ page }).include(".pane.right").analyze())).toEqual([]);
  // The command palette uses the same names.
  await page.keyboard.press(process.platform === "darwin" ? "Meta+K" : "Control+K");
  await page.keyboard.type("decisions optimize");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("tablist", { name: "Decisions views" }).getByRole("tab", { name: "Optimize" })).toHaveAttribute("aria-selected", "true");
});

test("Import Excel imports a workbook, marks uncertain inputs and runs like the template", async ({ page }) => {
  const workbook = fileURLToPath(new URL("../../../specs/epics/e15-excel-model-import/spike/fixtures/futura-apartments.xlsx", import.meta.url));
  await open(page);
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Import Excel…" }).click();
  const dialog = page.getByRole("dialog", { name: /Import Excel/ });
  await dialog.getByLabel(/Workbook path/).fill(workbook);
  await dialog.getByRole("button", { name: "Open workbook" }).click();
  // Formula cells grouped by sheet; the default output (the unread formula cell) is ticked.
  const sheet = dialog.getByRole("group", { name: "Model" });
  await expect(sheet.getByRole("checkbox")).toHaveCount(2);
  await expect(sheet.getByRole("checkbox", { name: /^C9 / })).toBeChecked();
  await expect(sheet.getByRole("checkbox", { name: /^C6 / })).not.toBeChecked();
  expect(serious(await new AxeBuilder({ page }).include(".import-excel").analyze())).toEqual([]);
  await dialog.getByRole("button", { name: "Import" }).click();
  await expect(dialog.getByRole("status")).toHaveText("2 formula cells: 2 converted, 0 approximated, 0 folded, 0 presentation, 0 refused, 0 not imported");
  await expect(dialog).toContainText("Model: 3 inputs, 0 assumptions, 2 formulas, 1 output");
  expect(serious(await new AxeBuilder({ page }).include(".import-excel").analyze())).toEqual([]);

  // Mark C7 and C5 uncertain under the template's names (sampling streams are keyed by name).
  await dialog.getByRole("button", { name: "Make uncertain Model!C7" }).click();
  let editor = page.getByRole("dialog", { name: /Make .* uncertain/ });
  await editor.getByLabel("Assumption name").fill("operating_costs");
  await editor.getByLabel("Mean").fill("15000");
  await editor.getByLabel("Std. dev.").fill("1000");
  await editor.getByRole("button", { name: "Apply" }).click();
  await expect(dialog.locator('[data-cell="Model!C7"]')).toContainText("operating_costs");
  await expect(dialog.getByRole("button", { name: "Edit uncertain Model!C7" })).toBeFocused();
  await dialog.getByRole("button", { name: "Make uncertain Model!C5" }).click();
  editor = page.getByRole("dialog", { name: /Make .* uncertain/ });
  await editor.getByLabel("Assumption name").fill("units_rented");
  await editor.locator(".chip", { hasText: /^Discrete uniform$/ }).click();
  await editor.getByLabel("Minimum", { exact: true }).fill("30");
  await editor.getByLabel("Maximum", { exact: true }).fill("40");
  await editor.getByRole("button", { name: "Apply" }).click();
  await expect(dialog).toContainText("Model: 1 input, 2 assumptions, 2 formulas, 1 output");
  await dialog.getByRole("button", { name: "Load model" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.locator(".model-name")).toHaveText("futura-apartments");
  await expect(page.locator(".file")).toHaveText("unsaved");
  await expect(page.locator(".sheet .name", { hasText: "operating_costs" })).toBeVisible();

  // Seed 1: the same statistics as the template.
  await page.getByRole("button", { name: "Run settings" }).click();
  await page.getByRole("dialog", { name: "Run settings" }).getByLabel("Seed").fill("1");
  await page.keyboard.press("Escape");
  await run(page);
  // The template declares USD; the imported model has no units.
  const stat = async (k: string) =>
    (await page.locator(".stats-grid .stat", { has: page.getByText(k, { exact: true }) }).locator("dd").first().innerText()).replace("$", "");
  const imported = [await stat("Mean"), await stat("Std. dev."), await stat("P5")];
  await page.getByRole("button", { name: "Templates", exact: true }).click();
  await page.locator('.template-card[data-template="futura-apartments"]').click();
  await expect(page.locator(".model-name")).toHaveText("Futura Apartments");
  await run(page);
  expect([await stat("Mean"), await stat("Std. dev."), await stat("P5")]).toEqual(imported);
});

test("Import Excel shows an error for an unreadable workbook", async ({ page }) => {
  const file = join(mkdtempSync(join(tmpdir(), "8ball-import-")), "broken.xlsx");
  writeFileSync(file, "not a workbook");
  await open(page);
  await page.keyboard.press(process.platform === "darwin" ? "Meta+K" : "Control+K");
  await page.keyboard.type("import excel");
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: /Import Excel/ });
  await expect(dialog.getByLabel(/Workbook path/)).toBeFocused();
  await dialog.getByLabel(/Workbook path/).fill(file);
  await dialog.getByRole("button", { name: "Open workbook" }).click();
  await expect(dialog.getByRole("alert")).toContainText(`cannot read ${file}`);
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toBeHidden();
});

test("assumption rows open the distribution editor from the keyboard", async ({ page }) => {
  await open(page);
  // Keyboard only: Tab from the last input cell to the first assumption's Edit button.
  await page.getByLabel("Input rent_per_unit").focus();
  const edit = page.getByRole("button", { name: /^Edit distribution of units_rented: / });
  for (let i = 0; i < 10 && !(await edit.evaluate((el) => el === document.activeElement)); i++) await page.keyboard.press("Tab");
  await expect(edit).toBeFocused();
  await expect(edit).toContainText(/Discrete uniform|Uniform|Triangular|Normal/);
  await page.keyboard.press("Enter");
  const editor = page.getByRole("dialog", { name: "Define assumption units_rented" });
  await expect(editor).toBeVisible();
  await expect(editor).toHaveAttribute("aria-modal", "true");
  expect(await editor.evaluate((el) => el.contains(document.activeElement))).toBe(true);
  expect(serious(await new AxeBuilder({ page }).include(".sheet").include(".drawer").analyze())).toEqual([]);
  // Esc closes it and the focus returns to the row's Edit button; Space opens it again.
  await page.keyboard.press("Escape");
  await expect(editor).toBeHidden();
  await expect(edit).toBeFocused();
  await page.keyboard.press("Space");
  await expect(editor).toBeVisible();
  await editor.getByRole("button", { name: "Cancel" }).click();
  await expect(edit).toBeFocused();
});

/** Tab and Shift+Tab stay inside `dialog`; returns how many stops Tab cycles through. */
async function expectFocusTrapped(page: Page, dialog: ReturnType<Page["getByRole"]>) {
  const inside = () => dialog.evaluate((el) => el.closest(".overlay, .drawer")!.contains(document.activeElement));
  expect(await inside()).toBe(true);
  const seen = new Set<string>();
  for (let i = 0; i < 40; i++) {
    await page.keyboard.press("Tab");
    expect(await inside()).toBe(true);
    seen.add(await page.evaluate(() => document.activeElement!.outerHTML));
  }
  for (let i = 0; i < 5; i++) {
    await page.keyboard.press("Shift+Tab");
    expect(await inside()).toBe(true);
  }
  return seen.size;
}

test("modal dialogs trap focus, close on Esc and return focus to their opener", async ({ page }) => {
  await open(page);
  // Template gallery: Shift+Tab from the search box wraps to the last control, Tab wraps back.
  const templates = page.getByRole("button", { name: "Templates", exact: true });
  await templates.focus();
  await page.keyboard.press("Enter");
  const gallery = page.getByRole("dialog", { name: "Templates" });
  const search = gallery.getByLabel("Search templates");
  await expect(search).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(gallery.getByRole("button", { name: "Close" })).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(search).toBeFocused();
  expect(await expectFocusTrapped(page, gallery)).toBeGreaterThan(5);
  await page.keyboard.press("Escape");
  await expect(gallery).toBeHidden();
  await expect(templates).toBeFocused();

  // Open shared model (from the File menu): four stops, cycling.
  const file = page.getByRole("button", { name: "File" });
  await file.click();
  await page.getByRole("menuitem", { name: "Open shared model…" }).click();
  const follow = page.getByRole("dialog", { name: "Open shared model" });
  await expect(follow.getByLabel("Share URL")).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(follow.getByRole("button", { name: "Open" })).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(follow.getByLabel("Share URL")).toBeFocused();
  expect(await expectFocusTrapped(page, follow)).toBe(4);
  expect(serious(await new AxeBuilder({ page }).include(".overlay").analyze())).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(follow).toBeHidden();
  await expect(file).toBeFocused();

  // Welcome screen.
  await file.click();
  await page.getByRole("menuitem", { name: "Welcome & how it works" }).click();
  const welcome = page.getByRole("dialog", { name: "Welcome to 8ball" });
  await expect(welcome.getByRole("button", { name: "Browse templates" })).toBeFocused();
  await expectFocusTrapped(page, welcome);
  await page.keyboard.press("Escape");
  await expect(welcome).toBeHidden();
  await expect(file).toBeFocused();

  // Command palette, and a dialog opened from it: focus returns to the palette's opener.
  const paletteButton = page.getByRole("button", { name: "⌘K" });
  await paletteButton.focus();
  await page.keyboard.press("Enter");
  const palette = page.getByRole("dialog", { name: "Command palette" });
  await expect(palette).toHaveAttribute("aria-modal", "true");
  await expectFocusTrapped(page, palette);
  await page.keyboard.press("Escape");
  await expect(palette).toBeHidden();
  await expect(paletteButton).toBeFocused();
  await page.keyboard.press("Enter");
  await page.keyboard.type("import excel");
  await page.keyboard.press("Enter");
  const importer = page.getByRole("dialog", { name: /Import Excel/ });
  await expect(importer.getByLabel(/Workbook path/)).toBeFocused();
  await expectFocusTrapped(page, importer);
  await page.keyboard.press("Escape");
  await expect(importer).toBeHidden();
  await expect(paletteButton).toBeFocused();
});

test("header keeps Run and moves Templates, Open and Save into the File menu below 1000 px", async ({ page }) => {
  await open(page);
  const header = page.locator("header.bar");
  for (const width of [900, 760]) {
    await page.setViewportSize({ width, height: 800 });
    const run = header.getByRole("button", { name: "▶ Run" });
    await expect(run).toBeInViewport({ ratio: 1 });
    await expect(header.getByRole("button", { name: "Run settings" })).toBeInViewport({ ratio: 1 });
    await expect(header.getByLabel("Trials")).toBeInViewport({ ratio: 1 });
    await expect(header.getByRole("button", { name: "Templates", exact: true })).toBeHidden();
    await expect(header.getByRole("button", { name: "Save", exact: true })).toBeHidden();
    expect(await header.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
    await header.getByRole("button", { name: "File" }).click();
    const menu = page.getByRole("menu", { name: "File" });
    await expect(menu).toBeInViewport();
    // Menu item names include their shortcut ("Open… ⌘O").
    for (const item of [/^Templates…$/, /^Open…/, /^Save(?! as)/]) await expect(menu.getByRole("menuitem", { name: item })).toBeVisible();
    expect(serious(await new AxeBuilder({ page }).include("header.bar").analyze())).toEqual([]);
    await page.keyboard.press("Escape");
  }
  // The overflow menu still reaches the hidden commands.
  await header.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Templates…" }).click();
  await expect(page.getByRole("dialog", { name: "Templates" })).toBeVisible();
  await page.keyboard.press("Escape");
  await page.setViewportSize({ width: 1280, height: 860 });
  await expect(header.getByRole("button", { name: "Templates", exact: true })).toBeVisible();
});

test("warnings show alongside errors in the problems list", async ({ page }) => {
  await open(page);
  await page.getByRole("tab", { name: "YAML" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.press(process.platform === "darwin" ? "Meta+A" : "Control+A");
  // An unknown name stops the formula graph from compiling; the distribution lint still runs.
  await page.keyboard.insertText(
    "schema: 8ball/v0\nname: mixed\nassumptions:\n  units: { dist: { type: normal, mean: 1, sd: 2 } }\nformulas:\n  rev: units * price\noutputs:\n  rev: {}\n",
  );
  const problems = page.locator(".problems");
  await expect(problems.locator(".problems-title")).toContainText("1 error blocks running · 1 warning");
  await expect(problems.locator("li.error")).toContainText("Unknown name 'price'");
  await expect(problems.locator("li.warning")).toContainText("Units can go negative");
  await expect(problems.locator("li.warning code")).toHaveText("W104");
  // What a screen reader gets: the count, then each problem as a button that names its severity.
  await expect(problems).toMatchAriaSnapshot(`
    - paragraph: /1 error blocks running · 1 warning/
    - list:
      - listitem:
        - "button /^Error: Unknown name 'price'/"
      - listitem:
        - "button /^Warning: Units can go negative/"
  `);
  // The YAML editor and the problems list in the light theme (the dark theme is checked below).
  expect(serious(await new AxeBuilder({ page }).include(".pane.left").analyze())).toEqual([]);
});

test("fit to data ranks distributions for a column and puts the chosen fit into an assumption", async ({ page }) => {
  await open(page);
  await show(page, "Results", "Fit to data");
  const view = page.getByTestId("fit-view");
  await expect(view).toContainText("Have past data");
  await view.getByRole("button", { name: "What is distribution fitting?" }).click();
  await expect(view.getByRole("link", { name: "More in the guide" })).toHaveAttribute("href", /build-a-model\.md#fit-a-distribution-to-data$/);
  await page.keyboard.press("Escape");
  await page.getByLabel("Data file to fit").fill(join(templates, "data/chicago-temperature.csv"));
  await page.getByLabel("Column to fit").fill("temperature_c");
  await page.getByLabel("Column to fit").press("Tab");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  const table = page.getByRole("table", { name: "Distribution fits" });
  await expect(table.locator("tbody tr").first()).toBeVisible({ timeout: 30_000 });
  await expect(table).toContainText("not ranked");
  expect(serious(await new AxeBuilder({ page }).include('[data-testid="fit-view"]').analyze())).toEqual([]);
  await page.getByLabel("Assumption to replace").selectOption("units_rented");
  const label = (await view.getByLabel("What to use in the model").locator("option").first().textContent())!;
  await view.getByRole("button", { name: "Use in model" }).click();
  await expect(view.getByRole("status")).toContainText("units_rented now uses");
  await expect(page.locator(".sheet tr", { hasText: "units_rented" })).toContainText(label);
});

test("precision view bootstraps an output's statistics with standard errors and intervals", async ({ page }) => {
  await open(page);
  await show(page, "Results", "Precision (bootstrap)");
  const view = page.getByTestId("bootstrap-view");
  await expect(view).toContainText("Press Measure precision");
  await page.getByLabel("Bootstrap samples").fill("50");
  await page.getByLabel("Bootstrap method").focus();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await expect(view.getByRole("button", { name: "Measure precision" })).toBeFocused();
  await page.keyboard.press("Enter");
  const table = page.getByRole("table", { name: "Bootstrap precision" });
  await expect(table.locator("tbody tr")).toHaveCount(7, { timeout: 30_000 });
  await expect(table).toContainText("Standard deviation");
  await expect(view).toContainText("50 resamples of");
  expect(serious(await new AxeBuilder({ page }).include('[data-testid="bootstrap-view"]').analyze())).toEqual([]);
});

test("scenario discovery finds the assumption ranges where an outcome concentrates", async ({ page }) => {
  await open(page);
  await show(page, "Decisions", "Scenario discovery");
  const view = page.getByTestId("discover-view");
  await expect(view).toContainText("press Find scenarios");
  await page.getByLabel("Threshold").fill("4000");
  await page.getByLabel("Discovery trials").fill("2000");
  await page.getByLabel("Discovery trials").press("Tab");
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("discover-suggested")).toContainText("units_rented", { timeout: 30_000 });
  await expect(page.getByRole("table", { name: "Scenario discovery trajectory" })).toContainText("(suggested)");
  expect(serious(await new AxeBuilder({ page }).include('[data-testid="discover-view"]').analyze())).toEqual([]);
});

test("value of information ranks what to learn before deciding", async ({ page }) => {
  await open(page);
  await show(page, "Decisions", "Value of information");
  await expect(page.getByTestId("voi-view")).toContainText("this model has no decisions");
  await open(page, "inventory-order");
  await show(page, "Decisions", "Value of information");
  const view = page.getByTestId("voi-view");
  await expect(view).toContainText("Press Compute value of information");
  await page.getByLabel("Grid levels per continuous decision").fill("3");
  await page.getByLabel("Value of information trials").fill("1000");
  await page.getByLabel("Value of information trials").press("Tab");
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("voi-evpi")).toHaveText(/\d/, { timeout: 60_000 });
  await expect(page.getByRole("table", { name: "Value of information per assumption" })).toContainText("demand");
  await expect(page.getByRole("table", { name: "Decision alternatives" })).toContainText("(best without more information)");
  expect(serious(await new AxeBuilder({ page }).include('[data-testid="voi-view"]').analyze())).toEqual([]);
});

test("resample view turns a daily series into monthly totals", async ({ page }) => {
  await open(page);
  await show(page, "Data", "Resample");
  const view = page.getByTestId("resample-view");
  await expect(view).toContainText("press Resample");
  await page.getByLabel("Data file to resample").fill(join(templates, "data/daily-shop-sales.csv"));
  await page.getByLabel("Resample to").selectOption("weekly");
  await expect(page.getByLabel("Last day of the week")).toHaveValue("sun");
  await page.getByLabel("Resample to").selectOption("monthly");
  await expect(page.getByLabel("Last day of the week")).toHaveCount(0);
  await page.getByLabel("Combine values by").focus();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  const table = page.getByRole("table", { name: "Resampled series" });
  await expect(table.locator("tbody tr").first()).toContainText("2024-01-01", { timeout: 30_000 });
  await expect(view.locator("h3")).toContainText("units by month");
  expect(serious(await new AxeBuilder({ page }).include('[data-testid="resample-view"]').analyze())).toEqual([]);
});

test("assistant turns expert judgement into a distribution for an assumption", async ({ page }) => {
  // A local OpenAI-compatible server scripted to read the judgement as numbers.
  const server = createServer((req, res) => {
    req.resume();
    req.on("end", () => {
      res.setHeader("Content-Type", "application/json");
      if (req.url?.endsWith("/models")) return res.end(JSON.stringify({ data: [{ id: "mock" }] }));
      res.end(JSON.stringify({ choices: [{ message: { role: "assistant", content: '{"low": 30, "likely": 36, "high": 40}' } }] }));
    });
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", () => r()));
  const port = (server.address() as { port: number }).port;
  try {
    await open(page);
    await page.getByRole("button", { name: "✦ Assistant" }).click();
    const drawer = page.locator(".assistant");
    await page.getByLabel("LLM").fill("nosuch");
    await drawer.getByRole("radio", { name: "In words" }).click();
    await expect(drawer.getByRole("note").filter({ hasText: "none is connected" })).toBeVisible();
    await expect(drawer.getByRole("button", { name: "Make distribution" })).toBeDisabled();
    // Low, likely and high need no LLM.
    await drawer.getByRole("radio", { name: "Low · likely · high" }).click();
    await page.getByLabel("Low (P10)").fill("28");
    await page.getByLabel("Most likely (P50)").fill("34");
    await page.getByLabel("High (P90)").fill("39");
    await drawer.getByRole("button", { name: "Make distribution" }).click();
    await expect(page.getByTestId("elicited")).toContainText("P50 34");
    expect(serious(await new AxeBuilder({ page }).include(".assistant").analyze())).toEqual([]);
    // Words through the (mock) local LLM, then into an assumption.
    await page.getByLabel("LLM").fill(`http://127.0.0.1:${port}/v1#mock`);
    await drawer.getByRole("radio", { name: "In words" }).click();
    await page.getByLabel("Judgement in words").fill("Most likely 36 units rented, between 30 and 40.");
    await expect(drawer.getByRole("button", { name: "Make distribution" })).toBeEnabled();
    await drawer.getByRole("button", { name: "Make distribution" }).click();
    await expect(page.getByTestId("elicited")).toContainText("P50 36");
    await page.getByLabel("Assumption for the elicited distribution").selectOption("units_rented");
    await page.getByTestId("elicited").getByRole("button", { name: "Use", exact: true }).click();
    await expect(page.getByTestId("elicited").getByRole("status")).toContainText("units_rented now uses Metalog");
    await expect(page.locator(".sheet tr", { hasText: "units_rented" })).toContainText("Metalog");
  } finally {
    server.close();
  }
});

test.describe("dark theme", () => {
  test.use({ colorScheme: "dark" });

  test("has no serious axe findings (including color contrast) across the main surfaces", async ({ page }) => {
    const check = async (name: string, include?: string) => {
      const axe = new AxeBuilder({ page });
      if (include) axe.include(include);
      // One line per finding; soft, so one run lists every surface's findings.
      const found = serious(await axe.analyze()).flatMap((v) => v.nodes.map((n) => `${v.id} ${n.target.join(" ")}: ${n.any[0]?.message ?? n.failureSummary}`));
      expect.soft(found, name).toEqual([]);
      await test.info().attach(`dark: ${name}`, { body: await page.screenshot(), contentType: "image/png" });
    };
    await open(page);
    expect(await page.evaluate(() => matchMedia("(prefers-color-scheme: dark)").matches)).toBe(true);
    await check("authoring view");
    await page.getByRole("button", { name: "File" }).click();
    await check("File menu", ".menu");
    await page.getByRole("menuitem", { name: "Welcome & how it works" }).click();
    await check("welcome", ".welcome");
    await page.getByRole("button", { name: "Browse templates" }).click();
    await check("template gallery", ".gallery-dialog");
    await page.keyboard.press("Escape");
    await run(page);
    await expect(page.locator(".certainty .big")).toHaveText(/\d/);
    await check("results");
    for (const group of ["Forecasting", "Decisions", "Data", "History"]) {
      await show(page, group);
      await check(`${group} group`, ".pane.right");
    }
    await show(page, "Decisions", "Scenarios");
    await page.getByLabel("New scenario name").fill("downturn");
    await page.getByRole("button", { name: "Add scenario" }).click();
    await check("Decisions → Scenarios", '[data-testid="scenarios-view"]');
    await show(page, "Results", "Fit to data");
    await check("Results → Fit to data", '[data-testid="fit-view"]');
    await page.getByRole("button", { name: "✦ Assistant" }).click();
    await check("Assistant with expert judgement", ".assistant");
    await page.getByRole("button", { name: "Close assistant" }).click();
    await show(page, "Data", "Resample");
    await check("Data → Resample", '[data-testid="resample-view"]');
    await show(page, "Decisions", "Value of information");
    await check("Decisions → Value of information", '[data-testid="voi-view"]');
    await show(page, "Decisions", "Scenario discovery");
    await check("Decisions → Scenario discovery", '[data-testid="discover-view"]');
    await show(page, "Results", "Precision (bootstrap)");
    await check("Results → Precision (bootstrap)", '[data-testid="bootstrap-view"]');
    await page.locator(".sheet tr.clickable", { hasText: "units_rented" }).click();
    await expect(page.locator(".drawer .preview canvas")).toBeVisible();
    await check("distribution editor", ".drawer");
    await page.keyboard.press("Escape");
    await page.getByRole("tab", { name: "YAML" }).click();
    await page.locator(".cm-content").click();
    await page.keyboard.press(process.platform === "darwin" ? "Meta+A" : "Control+A");
    await page.keyboard.insertText(
      "schema: 8ball/v0\nname: mixed\nassumptions:\n  units: { dist: { type: normal, mean: 1, sd: 2 } }\nformulas:\n  rev: units * price\noutputs:\n  rev: {}\n",
    );
    await expect(page.locator(".problems li.warning")).toBeVisible();
    await check("YAML editor and problems with errors and warnings");
  });
});

test("time series: automatic held-back validation, coverage panel, regression with ARIMA errors (e50)", async ({ page }) => {
  test.setTimeout(300_000); // the engine fits every method on each change
  await open(page);
  await show(page, "Forecasting", "Time series");
  const input = page.getByLabel("Data file path");
  await input.fill(join(templates, "data/promo-price-demand.csv"));
  await input.press("Enter");
  await expect(page.locator(".timeseries .lead-line")).toBeVisible({ timeout: 30_000 });
  // 72 observations: the last quarter (12 periods) is held back, and the ranking says so.
  await expect(page.getByLabel("Validation", { exact: true })).toHaveValue("auto");
  await expect(page.locator(".timeseries")).toContainText("holdout, 12");
  await expect(page.getByLabel("Interval coverage")).toContainText("Not measured");
  await page.getByLabel("Value column").selectOption("units");
  await expect(page.getByLabel("Interval coverage")).toContainText("Not measured", { timeout: 120_000 });
  await page.getByLabel("Validation", { exact: true }).selectOption("rolling_windows");
  await page.getByLabel("Validation stride").fill("6");
  await expect(page.getByLabel("Interval coverage")).toContainText("Conformal", { timeout: 150_000 });
  await page.getByLabel("Validation", { exact: true }).selectOption("auto");
  await page.getByLabel("Regressor price").check();
  await page.getByLabel("Regression with ARIMA errors").check();
  await expect(page.locator("table.methods")).toContainText(/Regression with ARIMA\(.*errors/, { timeout: 120_000 });
  await page.getByLabel("What to use in the model").selectOption("each");
  await page.getByRole("button", { name: "Use in model" }).click();
  await expect(page.getByRole("status").filter({ hasText: "one per period" })).toBeVisible();
  for (const scheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme: scheme });
    const found = serious(await new AxeBuilder({ page }).include(".timeseries").analyze()).flatMap((v) => v.nodes.map((n) => `${v.id} ${n.target.join(" ")}: ${n.any[0]?.message ?? n.failureSummary}`));
    expect(found, scheme).toEqual([]);
  }
});
