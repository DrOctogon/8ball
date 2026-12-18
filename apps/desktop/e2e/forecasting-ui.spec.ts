import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

// Forecasting views (e50, e48s03): automatic validation, coverage, regression with ARIMA errors, Use in model.
const templates = fileURLToPath(new URL("../../../templates", import.meta.url));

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
async function show(page: Page, group: string, view?: string) {
  await page.getByRole("tablist", { name: "Analysis" }).getByRole("tab", { name: group, exact: true }).click();
  if (view) await page.getByRole("tablist", { name: `${group} views` }).getByRole("tab", { name: view, exact: true }).click();
}
const serious = <V extends { impact?: string | null }>(r: { violations: V[] }) => r.violations.filter((v) => ["critical", "serious"].includes(v.impact ?? ""));
async function axe(page: Page, include: string) {
  for (const scheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme: scheme });
    const found = serious(await new AxeBuilder({ page }).include(include).analyze()).flatMap((v) => v.nodes.map((n) => `${v.id} ${n.target.join(" ")}: ${n.any[0]?.message ?? n.failureSummary}`));
    expect(found, scheme).toEqual([]);
  }
}
async function openFile(page: Page, file: string) {
  await show(page, "Forecasting", "Time series");
  const input = page.getByLabel("Data file path");
  await input.fill(file);
  await input.press("Enter");
}
const yaml = async (page: Page) => {
  // The editor renders only the lines in view: a tall window shows the whole model.
  await page.setViewportSize({ width: 1400, height: 6000 });
  await page.getByRole("tab", { name: "YAML" }).click();
  return page.locator(".cm-content");
};
const slow = 150_000;

test("tutorial steps 1-2: automatic holdout, a driver, rolling windows with ARIMA errors, Use in model (e50)", async ({ page }) => {
  test.setTimeout(480_000);
  await open(page);
  await openFile(page, join(templates, "data/promo-price-demand.csv"));
  await page.getByLabel("Value column").selectOption("units");
  const validation = page.getByLabel("Validation", { exact: true });
  // 72 observations: the last quarter (12 periods) is held back, and the ranking says so.
  await expect(validation).toHaveValue("auto");
  await expect(page.locator(".timeseries")).toContainText("holdout, 12", { timeout: slow });
  await expect(page.getByLabel("Interval coverage")).toContainText("Choose Rolling windows");

  // A driver without ARIMA errors: rolling windows is disabled, with the reason.
  await page.getByLabel("Regressor price").check();
  const rolling = validation.locator("option[value=rolling_windows]");
  await expect(rolling).toHaveAttribute("disabled", "");
  await expect(rolling).toContainText("tick Regression with ARIMA errors");
  await page.getByLabel("Regression with ARIMA errors", { exact: true }).check();
  await expect(rolling).not.toHaveAttribute("disabled", "");
  // The ranking has both regressions; Holt-Winters is starred, and clicking a regression row shows its coefficients.
  await expect(page.locator("table.methods")).toContainText(/Regression with ARIMA\(.*errors/, { timeout: slow });
  await page.locator("table.methods tbody tr", { hasText: "Standard regression" }).click();
  await expect(page.getByRole("region", { name: "Coefficients, standard regression" })).toContainText("price", { timeout: slow });
  await page.getByRole("button", { name: "Compare all methods" }).click();

  // Rolling windows with a driver measures coverage (drivers ticked first, then the validation).
  await validation.selectOption("rolling_windows");
  await page.getByLabel("Validation stride").fill("6");
  await expect(page.getByLabel("Interval coverage")).toContainText("Months checked", { timeout: slow });
  await expect(page.getByLabel("Interval coverage")).toContainText("Conformal");
  await expect(page.getByLabel("Interval coverage")).not.toContainText("Not measured");
  await expect(page.getByLabel("Interval coverage").locator("tbody tr").first()).toContainText(/\d+\.\d%/);

  // Back to automatic, then Use in model: each period, with the validation and drivers in the model's format.
  await validation.selectOption("auto");
  await expect(page.locator(".timeseries")).toContainText("holdout, 12", { timeout: slow });
  await page.getByLabel("What to use in the model").selectOption("each");
  await page.getByRole("button", { name: "Use in model" }).click();
  await expect(page.getByRole("status").filter({ hasText: "one per period" })).toBeVisible();
  await axe(page, ".timeseries");
  const text = await yaml(page);
  await expect(text).toContainText("aggregate: period");
  await expect(text).toContainText("period: 6");
  await expect(text).toContainText("kind: holdout");
  await expect(text).toContainText("size: 12");
  await expect(text).toContainText("regression_arima");
  await expect(text).toContainText("multiple_linear_regression");
  await expect(page.locator(".problems")).not.toContainText(/E0\d\d/);
});

test("tutorial steps 3-5: the template's forecast with its fixed ARIMA order, coverage, Use in model as saved (e50 M4 M5)", async ({ page }) => {
  test.setTimeout(480_000);
  await open(page, "promo-price-demand");
  await show(page, "Forecasting", "Time series");
  const panel = page.getByRole("region", { name: "Coefficients, regression with ARIMA errors" });
  // The fixed AR(1) order with a constant gives the template's coefficient (as the command line).
  await expect(panel).toContainText(/−187\.1/, { timeout: slow });
  await expect(panel).toContainText("z");
  await expect(panel).toContainText("ARIMA(1,0,0)");
  await expect(page.getByRole("region", { name: "Interval coverage" })).toContainText("Months checked");
  await expect(page.getByRole("region", { name: "Interval coverage" })).not.toContainText("Not measured");
  // Raising the horizon box does not push period 7 into a six-period forecast.
  await page.getByLabel("Horizon").fill("9");
  await expect(page.locator(".timeseries")).toContainText("as saved in the model (6 periods)");
  await expect(page.getByLabel("What to use in the model").locator("option", { hasText: "Period 7 only" })).toHaveCount(0);
  await page.getByLabel("What to use in the model").selectOption("last");
  await page.getByRole("button", { name: "Use in model" }).click();
  await expect(page.getByRole("status").filter({ hasText: "last period" })).toBeVisible();
  await axe(page, ".timeseries");
  await expect(await yaml(page)).toContainText("aggregate: last");
  await expect(page.locator(".problems")).not.toContainText(/E0\d\d/);
});

test("short series: fallback note, disabled holdout with the reason, kept result labelled (e50 M1 minors)", async ({ page }) => {
  test.setTimeout(300_000);
  const dir = mkdtempSync(join(tmpdir(), "8ball-short-"));
  const file = join(dir, "short.csv");
  const rows = Array.from({ length: 18 }, (_, i) => `2023-${String((i % 12) + 1).padStart(2, "0")}-01,${100 + i * 3 + (i % 4) * 5}`);
  writeFileSync(file, `month,sales\n${rows.map((r, i) => (i < 12 ? r : r.replace("2023", "2024"))).join("\n")}\n`);
  await open(page);
  // Leave a manual rolling setting behind, then go automatic: the fallback is in-sample, not that setting.
  await openFile(page, join(templates, "data/promo-price-demand.csv"));
  await page.getByLabel("Validation", { exact: true }).selectOption("holdout");
  await page.getByLabel("Validation", { exact: true }).selectOption("auto");
  await page.getByLabel("Data file path").fill(file);
  await page.getByLabel("Data file path").press("Enter");
  await expect(page.getByLabel("Validation", { exact: true })).toHaveValue("auto");
  await expect(page.locator(".timeseries")).toContainText("Only 18 observations", { timeout: slow });
  await expect(page.locator(".timeseries")).toContainText("(in-sample)");
  const holdout = page.getByLabel("Validation", { exact: true }).locator("option[value=holdout]");
  await expect(holdout).toHaveAttribute("disabled", "");
  await expect(holdout).toContainText("needs at least 24 observations");
  // The leads rank in-sample and stay available.
  await expect(page.getByLabel("Validation", { exact: true }).locator("option[value=simple_lead]")).not.toHaveAttribute("disabled", "");
  await axe(page, ".timeseries");

  // A setting the engine rejects keeps the last result, labelled as such.
  await openFile(page, join(templates, "data/promo-price-demand.csv"));
  await page.getByLabel("Value column").selectOption("units");
  await expect(page.locator(".timeseries .lead-line")).toBeVisible({ timeout: slow });
  await page.getByLabel("Error measure").selectOption("mad");
  await expect(page.locator(".timeseries")).toContainText("ranked by MAD", { timeout: slow });
  await page.getByLabel("Validation", { exact: true }).selectOption("holdout");
  await page.getByLabel("Validation size").fill("200");
  await expect(page.locator(".timeseries")).toContainText("did not run", { timeout: slow });
  await expect(page.locator(".timeseries")).toContainText("ranked by MAD");
});

test("Use in model from Estimate and Regression adds valid assumptions (e48s03)", async ({ page }) => {
  test.setTimeout(240_000);
  await open(page);
  await show(page, "Data", "Estimate");
  const view = page.getByTestId("estimate-view");
  await page.getByLabel("Sales data file").fill(join(templates, "data/beauty-mascara-weekly-sales.csv"));
  await page.getByLabel("Promotion column").fill("promotion");
  await page.getByLabel("Seasonality").selectOption("month");
  await page.getByLabel("Holidays file").fill(join(templates, "data/us-retail-holidays.csv"));
  await page.getByRole("button", { name: "Estimate", exact: true }).click();
  await expect(view.locator(".estimate-result h3")).toContainText("Price elasticity", { timeout: 60_000 });
  await view.getByRole("button", { name: "Use in model" }).click();
  await expect(view.getByRole("status")).toContainText("elasticity");
  // Using it twice reuses the data and estimate entries.
  await view.getByRole("button", { name: "Use in model" }).click();
  await axe(page, '[data-testid="estimate-view"]');
  let text = await yaml(page);
  await expect(text).toContainText("from_estimate");
  await expect(text).toContainText("kind: elasticity");
  await expect(text).not.toContainText("estimates:elasticity_estimate_2");
  await expect(page.locator(".problems")).not.toContainText(/E0\d\d/);

  await show(page, "Data", "Regression");
  await page.getByLabel("Regression data file").fill(join(templates, "data/toledo-gas.csv"));
  await page.getByLabel("Outcome column").fill("usage_ft3");
  await page.getByLabel("Predictor columns").fill("avg_temperature_f, permits");
  await page.getByRole("button", { name: "Fit", exact: true }).click();
  const rv = page.getByTestId("regression-view");
  await expect(rv.getByRole("table", { name: "Regression coefficients" }).locator("tbody tr")).toHaveCount(3, { timeout: 30_000 });
  await rv.getByLabel("What to use in the model").selectOption({ index: 1 });
  await rv.getByRole("button", { name: "Use in model" }).click();
  await expect(rv.getByRole("status")).toContainText("Added");
  await axe(page, '[data-testid="regression-view"]');
  text = await yaml(page);
  await expect(text).toContainText("type: normal");
  await expect(page.locator(".problems")).not.toContainText(/E0\d\d/);
});
