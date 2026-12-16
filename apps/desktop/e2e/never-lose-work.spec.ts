// e46: unsaved-changes guard, undo, safe Sheet edits, open/save failures and plain-language errors.
import { chmodSync, copyFileSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

const templates = fileURLToPath(new URL("../../../templates", import.meta.url));
const workbook = fileURLToPath(new URL("../../../specs/epics/e15-excel-model-import/spike/fixtures/futura-apartments.xlsx", import.meta.url));

test.beforeEach(async ({ context }) => {
  await context.addInitScript(() => localStorage.setItem("8ball.welcomeDismissed", "1"));
});

const serious = <V extends { impact?: string | null }>(r: { violations: V[] }) => r.violations.filter((v) => ["critical", "serious"].includes(v.impact ?? ""));
const rentCell = (page: Page) => page.locator(".sheet tr", { hasText: "rent_per_unit" }).locator("input.cell");

async function open(page: Page, url = "/") {
  await page.goto(url);
  await expect(page.locator(".sheet table")).toBeVisible();
}

async function openTemplate(page: Page, template: string) {
  await open(page);
  await page.getByRole("button", { name: "Templates", exact: true }).click();
  await page.locator(`.template-card[data-template="${template}"]`).click();
  await expect(page.locator(".model-name")).not.toHaveText("Futura Apartments");
}

/** A copy of a template on disk, opened through the bridge's ?path= (so Save has somewhere to write). */
function savedCopy(template = "futura-apartments") {
  const file = join(mkdtempSync(join(tmpdir(), "8ball-e46-")), `${template}.8ball.yaml`);
  copyFileSync(join(templates, `${template}.8ball.yaml`), file);
  return file;
}

async function editRent(page: Page, value = "550") {
  await rentCell(page).fill(value);
  await rentCell(page).press("Enter");
  await expect(page.locator(".file")).toContainText("•");
}

const fileMenu = async (page: Page, item: string) => {
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: item }).click();
};
const palette = async (page: Page, command: string) => {
  await page.keyboard.press("Control+k");
  await page.getByRole("dialog").getByRole("textbox").fill(command);
  await page.keyboard.press("Enter");
};

/** The gallery or welcome screen stays open when its replacement is cancelled; open it only when it is not. */
const showDialog = async (page: Page, name: string, menuItem: string) => {
  if (!(await page.getByRole("dialog", { name }).isVisible())) await fileMenu(page, menuItem);
};

const prompt = (page: Page) => page.getByRole("alertdialog", { name: /^Save changes to / });

/** Every path that replaces the model: how to start it, and what the model is called afterwards. */
const replacePaths: { name: string; start: (page: Page) => Promise<void>; after: string | RegExp }[] = [
  { name: "File → New blank model", start: (p) => fileMenu(p, "New blank model"), after: "Untitled model" },
  {
    name: "gallery template card",
    start: async (p) => {
      await showDialog(p, "Templates", "Templates…");
      await p.locator('.template-card[data-template="saas-dcf"]').click();
    },
    after: /^(?!Futura Apartments$)./,
  },
  {
    name: "gallery start from a blank model",
    start: async (p) => {
      await showDialog(p, "Templates", "Templates…");
      await p.getByRole("button", { name: "Start from a blank model" }).click();
    },
    after: "Untitled model",
  },
  { name: "command palette New model", start: (p) => palette(p, "New model"), after: "Untitled model" },
  { name: "command palette Open template", start: (p) => palette(p, "Open template: SaaS"), after: /SaaS/ },
  {
    name: "welcome screen New blank model",
    start: async (p) => {
      await showDialog(p, "Welcome to 8ball", "Welcome & how it works");
      await p.getByRole("dialog", { name: "Welcome to 8ball" }).getByRole("button", { name: "New blank model" }).click();
    },
    after: "Untitled model",
  },
];

for (const replace of replacePaths) {
  test(`unsaved changes: ${replace.name} asks first`, async ({ page }) => {
    await open(page);
    await editRent(page);
    await replace.start(page);
    await expect(prompt(page)).toBeVisible();
    await expect(prompt(page)).toContainText("Futura Apartments");
    // Cancel keeps the model and the edit.
    await prompt(page).getByRole("button", { name: "Cancel" }).click();
    await expect(prompt(page)).toHaveCount(0);
    await expect(page.locator(".model-name")).toHaveText("Futura Apartments");
    await expect(rentCell(page)).toHaveValue("550");
    // Don't save replaces it.
    await replace.start(page);
    await prompt(page).getByRole("button", { name: "Don't save" }).click();
    await expect(page.locator(".model-name")).toHaveText(replace.after);
    await expect(prompt(page)).toHaveCount(0);
  });
}

test("unsaved changes: a model nobody changed is replaced without asking", async ({ page }) => {
  await open(page);
  await fileMenu(page, "New blank model");
  await expect(page.locator(".model-name")).toHaveText("Untitled model");
  await expect(prompt(page)).toHaveCount(0);
});

test("unsaved changes: Save writes the file, then replaces the model", async ({ page }) => {
  const file = savedCopy();
  await open(page, `/?path=${encodeURIComponent(file)}`);
  await editRent(page, "612");
  await fileMenu(page, "New blank model");
  await expect(prompt(page)).toContainText("futura-apartments.8ball.yaml");
  await prompt(page).getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.locator(".model-name")).toHaveText("Untitled model");
  expect(readFileSync(file, "utf8")).toContain("612");
});

test("unsaved changes: Escape cancels and keyboard reaches all three choices", async ({ page }) => {
  await open(page);
  await editRent(page);
  await fileMenu(page, "New blank model");
  await expect(prompt(page).getByRole("button", { name: "Save", exact: true })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(prompt(page)).toHaveCount(0);
  await expect(page.locator(".model-name")).toHaveText("Futura Apartments");
  await fileMenu(page, "New blank model");
  await page.keyboard.press("Shift+Tab");
  await expect(prompt(page).getByRole("button", { name: "Don't save" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.locator(".model-name")).toHaveText("Untitled model");
});

test("unsaved changes: Import Excel asks before loading the imported model", async ({ page }) => {
  await open(page);
  await editRent(page);
  await fileMenu(page, "Import Excel…");
  const dialog = page.getByRole("dialog", { name: /Import Excel/ });
  await dialog.getByLabel(/Workbook path/).fill(workbook);
  await dialog.getByRole("button", { name: "Open workbook" }).click();
  await dialog.getByRole("button", { name: "Import", exact: true }).click();
  await dialog.getByRole("button", { name: "Load model" }).click();
  await expect(prompt(page)).toBeVisible();
  await prompt(page).getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toBeVisible();
  await expect(page.locator(".model-name")).toHaveText("Futura Apartments");
  await dialog.getByRole("button", { name: "Load model" }).click();
  await prompt(page).getByRole("button", { name: "Don't save" }).click();
  await expect(page.locator(".model-name")).toHaveText("futura-apartments");
  await expect(dialog).toBeHidden();
});

test("unsaved changes: opening a shared model asks first", async ({ page, context }) => {
  const file = savedCopy();
  await open(page, `/?path=${encodeURIComponent(file)}`);
  await fileMenu(page, "Share on LAN");
  await expect(page.locator(".share-code")).toHaveText(/^\d{6}$/);
  const url = await page.locator(".share-url").innerText();
  const code = await page.locator(".share-code").innerText();
  const follower = await context.newPage();
  await open(follower);
  await editRent(follower);
  await fileMenu(follower, "Open shared model…");
  await follower.getByLabel("Share URL").fill(url);
  await follower.getByLabel("Pairing code").fill(code);
  await follower.getByRole("dialog", { name: "Open shared model" }).getByRole("button", { name: "Open" }).click();
  await expect(prompt(follower)).toBeVisible();
  await prompt(follower).getByRole("button", { name: "Cancel" }).click();
  await expect(follower.getByText(/Following/)).toHaveCount(0);
  await expect(rentCell(follower)).toHaveValue("550");
  await follower.getByRole("dialog", { name: "Open shared model" }).getByRole("button", { name: "Open" }).click();
  await prompt(follower).getByRole("button", { name: "Don't save" }).click();
  await expect(follower.getByText(/Following 127\.0\.0\.1:\d+ — read-only/)).toBeVisible();
  await page.getByRole("button", { name: "Stop sharing" }).click();
});

test("unsaved-changes prompt has no serious accessibility violations", async ({ page }) => {
  await open(page);
  await editRent(page);
  await fileMenu(page, "New blank model");
  await expect(prompt(page)).toBeVisible();
  expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
});

const undoKey = (page: Page) => page.keyboard.press("ControlOrMeta+z");
const redoKey = (page: Page) => page.keyboard.press("ControlOrMeta+Shift+z");
const yamlText = async (page: Page) => {
  await page.getByRole("tab", { name: "YAML" }).click();
  const text = await page.locator(".cm-content").innerText();
  await page.getByRole("tab", { name: "Sheet" }).click();
  return text;
};

test("undo and redo: ⌘Z restores a Sheet edit and ⇧⌘Z reapplies it", async ({ page }) => {
  await open(page);
  const original = await rentCell(page).inputValue();
  await editRent(page, "550");
  await undoKey(page);
  await expect(rentCell(page)).toHaveValue(original);
  await expect(page.locator(".file")).not.toContainText("•");
  await redoKey(page);
  await expect(rentCell(page)).toHaveValue("550");
  // The command palette offers both too.
  await palette(page, "Undo last model edit");
  await expect(rentCell(page)).toHaveValue(original);
});

test("undo and redo: a formula edit, a new input and an output toggle are undone one at a time", async ({ page }) => {
  await open(page);
  const formula = page.getByLabel("Formula revenue");
  const toggle = page.locator(".sheet tr", { hasText: "profit" }).locator("button.out-toggle");
  const before = await formula.inputValue();
  await expect(toggle).toHaveClass(/on/);
  await formula.fill("units_rented * rent_per_unit * 2");
  await formula.press("Enter");
  await page.getByRole("button", { name: "+ Input" }).click();
  await page.getByLabel("New input name").fill("tax_rate");
  await page.getByLabel("New input name").press("Enter");
  await expect(page.locator(".sheet .name", { hasText: "tax_rate" })).toBeVisible();
  await toggle.click();
  await expect(toggle).not.toHaveClass(/on/);
  await page.locator("body").click({ position: { x: 5, y: 5 } });
  await undoKey(page);
  await expect(toggle).toHaveClass(/on/);
  await expect(page.locator(".sheet .name", { hasText: "tax_rate" })).toBeVisible();
  await undoKey(page);
  await expect(page.locator(".sheet .name", { hasText: "tax_rate" })).toHaveCount(0);
  await expect(formula).toHaveValue("units_rented * rent_per_unit * 2");
  await undoKey(page);
  await expect(formula).toHaveValue(before);
});

test("undo and redo: a deleted row comes back from the toast or from ⌘Z", async ({ page }) => {
  await open(page);
  const row = page.locator(".sheet tr", { hasText: "rent_per_unit" });
  await row.hover();
  await row.getByRole("button", { name: "Delete rent_per_unit" }).click();
  await expect(page.locator(".sheet .name", { hasText: "rent_per_unit" })).toHaveCount(0);
  const toast = page.getByRole("status").filter({ hasText: "Deleted rent_per_unit" });
  await expect(toast).toBeVisible();
  expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
  await toast.getByRole("button", { name: "Undo" }).click();
  await expect(page.locator(".sheet .name", { hasText: "rent_per_unit" })).toBeVisible();
  await expect(toast).toHaveCount(0);
  // The keyboard does the same, and the toast goes once the text changes otherwise.
  await row.hover();
  await row.getByRole("button", { name: "Delete rent_per_unit" }).click();
  await expect(toast).toBeVisible();
  await undoKey(page);
  await expect(page.locator(".sheet .name", { hasText: "rent_per_unit" })).toBeVisible();
  await expect(toast).toHaveCount(0);
});

test("undo and redo: the distribution editor's Apply is undone", async ({ page }) => {
  await open(page);
  const row = page.locator(".sheet tr.clickable", { hasText: "units_rented" });
  const before = await row.locator(".dist").innerText();
  await row.click();
  await page.locator(".chip", { hasText: /^Triangular$/ }).click();
  await page.getByRole("button", { name: "Apply" }).click();
  await expect(row.locator(".dist")).not.toHaveText(before);
  await expect(page.locator(".file")).toContainText("•");
  await page.getByRole("tab", { name: "Sheet" }).focus();
  await undoKey(page);
  await expect(row.locator(".dist")).toHaveText(before);
});

test("undo and redo: Add to model and a new decision tree are undone", async ({ page }) => {
  // Add to model (time series): the new assumption goes away.
  await open(page);
  await page.getByRole("tablist", { name: "Analysis" }).getByRole("tab", { name: "Forecasting" }).click();
  await page.getByLabel("Data file path").fill(join(templates, "data/airline-passengers.csv"));
  await page.getByLabel("Data file path").press("Enter");
  await page.getByRole("button", { name: "Add to model as assumption" }).click({ timeout: 30_000 });
  await expect(page.locator(".sheet .name", { hasText: "passengers_total" })).toBeVisible();
  await expect(page.locator(".file")).toContainText("•");
  await undoKey(page);
  await expect(page.locator(".sheet .name", { hasText: "passengers_total" })).toHaveCount(0);
  await redoKey(page);
  await expect(page.locator(".sheet .name", { hasText: "passengers_total" })).toBeVisible();

  // A decision tree added from the Tree view.
  await page.getByRole("tablist", { name: "Analysis" }).getByRole("tab", { name: "Decisions" }).click();
  await page.getByRole("tablist", { name: "Decisions views" }).getByRole("tab", { name: "Tree", exact: true }).click();
  await page.getByTestId("tree-view").getByRole("button", { name: "Add a decision tree" }).click();
  await expect(page.getByTestId("tree-value")).toBeVisible();
  await page.getByRole("tab", { name: "Sheet" }).focus();
  await page.waitForTimeout(300);
  await undoKey(page);
  await expect(page.getByTestId("tree-view").getByRole("button", { name: "Add a decision tree" })).toBeVisible();

});

test("undo and redo: applying an optimization's solution is undone", async ({ page }) => {
  await openTemplate(page, "inventory-order");
  await show(page, "Decisions", "Optimize");
  await page.getByRole("button", { name: "▶ Optimize" }).click();
  await page.getByRole("button", { name: "Apply to model" }).click({ timeout: 60_000 });
  // The applied solution changes the text, so the model is unsaved; undoing it makes it identical to the saved one again.
  await expect(page.locator(".file")).toContainText("•");
  await page.getByRole("tab", { name: "Sheet" }).focus();
  await undoKey(page);
  await expect(page.locator(".file")).not.toContainText("•");
  await redoKey(page);
  await expect(page.locator(".file")).toContainText("•");
});

test("undo and redo: the YAML editor keeps its own history", async ({ page }) => {
  await open(page);
  await editRent(page, "550");
  await page.getByRole("tab", { name: "YAML" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.press("Control+End");
  await page.keyboard.insertText("\n# typed in the editor");
  await expect(page.locator(".cm-content")).toContainText("# typed in the editor");
  // Focus in the editor: ⌘Z is the editor's, and leaves the Sheet edit alone.
  await undoKey(page);
  await expect(page.locator(".cm-content")).not.toContainText("# typed in the editor");
  await expect(page.locator(".cm-content")).toContainText("rent_per_unit: 550");
  await page.getByRole("tab", { name: "Sheet" }).click();
  await expect(rentCell(page)).toHaveValue("550");
  // The app's own undo still reverts the Sheet edit.
  await undoKey(page);
  await expect(rentCell(page)).not.toHaveValue("550");
});

test("undo and redo: a text field keeps its own ⌘Z", async ({ page }) => {
  await open(page);
  await editRent(page, "550");
  const trials = page.getByLabel("Trials", { exact: true });
  await trials.fill("123");
  await undoKey(page);
  await expect(rentCell(page)).toHaveValue("550");
});

const inputCell = (page: Page, name: string) => page.getByLabel(`Input ${name}`);

test("safe Sheet edits: text that is not a number is shown invalid and never silently dropped", async ({ page }) => {
  await open(page);
  const original = await rentCell(page).inputValue();
  await rentCell(page).fill("abc");
  await rentCell(page).press("Enter");
  await expect(rentCell(page)).toHaveAttribute("aria-invalid", "true");
  await expect(page.getByRole("alert").filter({ hasText: "Not a number" })).toContainText(`the model still uses ${original}`);
  await expect(rentCell(page)).toHaveAccessibleDescription(/Not a number/);
  expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
  // The model is untouched: no unsaved mark, same YAML.
  await expect(page.locator(".file")).not.toContainText("•");
  expect(await yamlText(page)).toContain(`rent_per_unit: ${original}`);
  // An empty cell is not 0.
  await rentCell(page).fill("");
  await rentCell(page).press("Enter");
  await expect(rentCell(page)).toHaveAttribute("aria-invalid", "true");
  await expect(page.locator(".file")).not.toContainText("•");
  // A number clears the mark and is written.
  await rentCell(page).fill("640");
  await expect(rentCell(page)).not.toHaveAttribute("aria-invalid", "true");
  await rentCell(page).press("Enter");
  await expect(page.locator(".file")).toContainText("•");
  expect(await yamlText(page)).toContain("rent_per_unit: 640");
});

test("safe Sheet edits: a new assumption exists only after Apply", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "+ Assumption" }).click();
  await page.getByLabel("New assumption name").fill("tmp_x");
  await page.getByLabel("New assumption name").press("Enter");
  const editor = page.getByRole("dialog", { name: "Define assumption tmp_x" });
  await expect(editor).toBeVisible();
  // Nothing is in the model while the editor is open, and cancelling leaves nothing behind.
  await expect(page.locator(".sheet .name", { hasText: "tmp_x" })).toHaveCount(0);
  await editor.getByRole("button", { name: "Cancel" }).click();
  await expect(page.locator(".sheet .name", { hasText: "tmp_x" })).toHaveCount(0);
  await expect(page.locator(".file")).not.toContainText("•");
  expect(await yamlText(page)).not.toContain("tmp_x");
  // Applying adds it.
  await page.getByRole("button", { name: "+ Assumption" }).click();
  await page.getByLabel("New assumption name").fill("tmp_x");
  await page.getByLabel("New assumption name").press("Enter");
  await page.getByRole("dialog", { name: "Define assumption tmp_x" }).getByRole("button", { name: "Apply" }).click();
  await expect(page.locator(".sheet .name", { hasText: "tmp_x" })).toBeVisible();
  await expect(page.locator(".file")).toContainText("•");
});

test("safe Sheet edits: a truncation bound that is not a number is flagged and holds Apply", async ({ page }) => {
  await open(page);
  await page.locator(".sheet tr.clickable", { hasText: "units_rented" }).click();
  await page.getByLabel("Truncate min").fill("ten");
  await expect(page.getByLabel("Truncate min")).toHaveAttribute("aria-invalid", "true");
  await expect(page.getByRole("alert").filter({ hasText: "truncation bound" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Apply" })).toBeDisabled();
  await page.getByLabel("Truncate min").fill("10");
  await expect(page.getByRole("button", { name: "Apply" })).toBeEnabled();
});

test("safe Sheet edits: a forecast-backed assumption opens its source, never a prefilled Normal", async ({ page }) => {
  await openTemplate(page, "tropical-shampoo");
  const row = page.locator(".sheet tr.clickable", { hasText: "units_rest_of_year" });
  await expect(row.locator(".dist")).toContainText("forecast weekly_sales");
  await row.getByRole("button", { name: /^Show source of units_rest_of_year/ }).click();
  const panel = page.getByRole("dialog", { name: "Source of units_rest_of_year" });
  await expect(panel).toBeVisible();
  await expect(panel).toContainText("weekly_sales");
  await expect(panel).toContainText("sales");
  await expect(panel).toContainText("14 periods");
  await expect(panel).toContainText("the sum over the forecast horizon");
  await expect(page.getByRole("dialog", { name: /Define assumption/ })).toHaveCount(0);
  await page.mouse.move(0, 0); // a hovered row's muted label is 4.47:1 (existing, light theme)
  expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
  // Closing changes nothing.
  await page.keyboard.press("Escape");
  await expect(panel).toHaveCount(0);
  await expect(page.locator(".file")).not.toContainText("•");
  // The link goes to the forecast's view.
  await row.click();
  await panel.getByRole("button", { name: "Open in Time series" }).click();
  await expect(panel).toHaveCount(0);
  await expect(page.getByRole("tab", { name: "Time series", selected: true })).toBeVisible();
  // Replacing is explicit; Cancel leaves the source, Apply swaps it for the chosen distribution and ⌘Z brings it back.
  await row.click();
  await panel.getByRole("button", { name: "Replace with a distribution…" }).click();
  const editor = page.getByRole("dialog", { name: "Define assumption units_rest_of_year" });
  await editor.getByRole("button", { name: "Cancel" }).click();
  await expect(row.locator(".dist")).toContainText("forecast weekly_sales");
  await row.click();
  await panel.getByRole("button", { name: "Replace with a distribution…" }).click();
  await editor.getByRole("button", { name: "Apply" }).click();
  await expect(row.locator(".dist")).toContainText("Normal");
  expect(await yamlText(page)).not.toContain("from_forecast");
  await expect(page.locator(".file")).toContainText("•");
  await page.getByRole("tab", { name: "Sheet" }).focus();
  await undoKey(page);
  await expect(row.locator(".dist")).toContainText("forecast weekly_sales");
});

test("safe Sheet edits: an estimate-backed assumption opens its estimate", async ({ page }) => {
  await openTemplate(page, "beauty-product-launch-estimated");
  const row = page.locator(".sheet tr.clickable", { hasText: "promo_lift" });
  await expect(row.locator(".dist")).toContainText("estimate serum_promotions.average_lift");
  await row.click();
  const panel = page.getByRole("dialog", { name: "Source of promo_lift" });
  await expect(panel).toContainText("serum_promotions");
  await expect(panel).toContainText("average_lift");
  await expect(panel).toContainText("Student t");
  await panel.getByRole("button", { name: "Open in Estimate" }).click();
  await expect(page.getByRole("tab", { name: "Estimate", selected: true })).toBeVisible();
  await expect(page.locator(".file")).not.toContainText("•");
});

const failure = (page: Page) => page.getByRole("alert").filter({ has: page.locator(".error-main") });

test("open and save failures: a save the disk refuses says why and what to do, and keeps the changes", async ({ page }) => {
  const file = savedCopy();
  await open(page, `/?path=${encodeURIComponent(file)}`);
  await editRent(page, "612");
  chmodSync(file, 0o444);
  chmodSync(dirname(file), 0o555);
  try {
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await expect(failure(page)).toContainText("8ball isn't allowed to write futura-apartments.8ball.yaml");
    await expect(failure(page)).toContainText("Your changes are still in the app");
    await expect(failure(page).getByText("cannot write", { exact: false })).toBeHidden();
    await failure(page).getByText("Details").click();
    await expect(failure(page).getByText(/cannot write .*Permission denied/)).toBeVisible();
    expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
    await expect(page.locator(".file")).toContainText("•");
    // The same failure while saving before a replace keeps the model that was open.
    await fileMenu(page, "New blank model");
    await prompt(page).getByRole("button", { name: "Save", exact: true }).click();
    await expect(prompt(page)).toHaveCount(0);
    await expect(page.locator(".model-name")).toHaveText("Futura Apartments");
    await expect(rentCell(page)).toHaveValue("612");
  } finally {
    chmodSync(dirname(file), 0o755);
    chmodSync(file, 0o644);
  }
  // Once it can be written, saving works and the notice goes.
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(failure(page)).toHaveCount(0);
  await expect(page.locator(".file")).not.toContainText("•");
  expect(readFileSync(file, "utf8")).toContain("612");
});

test("open and save failures: a save that fails for a missing folder offers Save as, and Dismiss closes the notice", async ({ page }) => {
  const file = savedCopy();
  await open(page, `/?path=${encodeURIComponent(file)}`);
  await editRent(page, "612");
  await page.route("**/invoke/write_text", (route) =>
    route.fulfill({ status: 500, contentType: "application/json", body: JSON.stringify({ kind: "error", message: `cannot write ${file}: No such file or directory (os error 2)` }) }),
  );
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(failure(page)).toContainText("futura-apartments.8ball.yaml isn't there any more");
  await expect(failure(page)).toContainText("Save as");
  await failure(page).getByRole("button", { name: "Dismiss" }).click();
  await expect(failure(page)).toHaveCount(0);
});

test("open and save failures: messages name the cause and the next step, and 'not an 8ball model' is told apart", async ({ page }) => {
  await open(page);
  const explained = (op: string, file: string, raw: string) =>
    page.evaluate(async ([o, f, r]) => (await import("/src/errors.ts")).explainFileError(o as "open", f, r), [op, file, raw]);
  expect(await explained("open", "/m/a.8ball.yaml", "cannot read /m/a.8ball.yaml: stream did not contain valid UTF-8")).toMatchObject({ message: "a.8ball.yaml isn't an 8ball model." });
  expect(await explained("open", "/m/a.8ball.yaml", "cannot read /m/a.8ball.yaml: No such file or directory (os error 2)")).toMatchObject({ message: "a.8ball.yaml isn't there any more." });
  expect(await explained("open", "/m/a.8ball.yaml", "cannot read /m/a.8ball.yaml: Permission denied (os error 13)")).toMatchObject({ message: "8ball isn't allowed to read a.8ball.yaml." });
  expect(await explained("save", "/m/a.8ball.yaml", "cannot write /m/a.8ball.yaml: No space left on device (os error 28)")).toMatchObject({ message: "The disk is full." });
  expect(await explained("save", "/m/a.8ball.yaml", "cannot write /m/a.8ball.yaml: Read-only file system (os error 30)")).toMatchObject({ message: "a.8ball.yaml is in a read-only location." });
  const other = (await explained("save", "/m/a.8ball.yaml", "cannot write /m/a.8ball.yaml: something odd")) as { message: string; details: string };
  expect(other.message).toBe("Couldn't save a.8ball.yaml.");
  expect(other.details).toContain("something odd");
  const looks = (text: string) => page.evaluate(async (t) => (await import("/src/errors.ts")).looksLikeModel(t), text);
  expect(await looks("schema: 8ball/v0\nname: x\n")).toBe(true);
  expect(await looks('{"schema": "8ball/v0", "name": "x"}')).toBe(true);
  expect(await looks("name: not a model\nitems: [1, 2]\n")).toBe(false);
  expect(await looks("PK\u0003\u0004 binary")).toBe(false);
});

test("error screen: a render error keeps the model text, offers Copy details and Reload, and Try again restores it", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await open(page);
  await page.getByRole("tab", { name: "YAML" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.press("ControlOrMeta+End");
  await page.keyboard.insertText("\n# keep me");
  await expect(page.locator(".file")).toContainText("•");
  // The next validation answers with a model whose name is not text: drawing it throws.
  await page.route("**/invoke/validate_model", (route) =>
    route.fulfill({ contentType: "application/json", body: JSON.stringify({ ok: true, content_hash: null, parse_error: null, diagnostics: [], model: { schema: "8ball/v0", name: { oops: 1 } } }) }),
  );
  await page.keyboard.insertText("\n# trigger");
  const screen = page.getByRole("alert").filter({ hasText: "8ball hit a problem" });
  await expect(screen).toBeVisible();
  await expect(screen.getByLabel("Your model text")).toHaveValue(/# keep me/);
  expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
  await screen.getByRole("button", { name: "Copy model text" }).click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain("# keep me");
  await screen.getByRole("button", { name: "Copy details" }).click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toMatch(/React error #31|not valid as a React child/);
  await expect(screen.getByRole("button", { name: "Reload" })).toBeVisible();
  // Try again: the model that was open comes back, still unsaved.
  await page.unroute("**/invoke/validate_model");
  await screen.getByRole("button", { name: "Try again" }).click();
  await expect(page.locator(".model-name")).toHaveText("Futura Apartments");
  await expect(page.locator(".file")).toContainText("•");
  await page.getByRole("tab", { name: "YAML" }).click();
  await expect(page.locator(".cm-content")).toContainText("# keep me");
});

async function show(page: Page, group: string, view?: string) {
  await page.getByRole("tablist", { name: "Analysis" }).getByRole("tab", { name: group, exact: true }).click();
  if (view) await page.getByRole("tablist", { name: `${group} views` }).getByRole("tab", { name: view, exact: true }).click();
}

test("plain-language errors: codes, addresses and engine phrases are turned into a cause and a next step", async ({ page }) => {
  await open(page);
  const explain = (raw: string) => page.evaluate(async (r) => (await import("/src/errors.ts")).explainError(r), raw);
  const invalid = await explain("E005 assumptions.units.dist.sd: standard deviation must be positive\nE006 formulas.profit: unknown name 'cost'");
  expect(invalid.message).toBe("Assumption units (dist.sd): standard deviation must be positive\nFormula profit: unknown name 'cost'");
  expect(invalid.message).not.toMatch(/E00\d/);
  expect(invalid.details).toContain("E005");
  const url = "https://api.worldbank.org/v2/country/US/indicator/NOT.A.REAL.SERIES?format=json";
  const timeout = await explain(`request to ${url} failed: timeout: global`);
  expect(timeout).toMatchObject({ message: "The data source didn't answer in time.", retry: true });
  expect(timeout.message + timeout.next).not.toContain("worldbank");
  expect(timeout.details).toContain(url);
  expect(await explain(`request to ${url} failed: HTTP 404 Not Found: x`)).toMatchObject({ message: "The data source doesn't have what was asked for.", retry: false });
  expect(await explain(`request to ${url} failed: HTTP 403 Forbidden: x`)).toMatchObject({ message: "The data source didn't accept the request (not authorized).", retry: true });
  expect(await explain(`request to ${url} failed: HTTP 429 Too Many Requests: x`)).toMatchObject({ message: "The data source is limiting requests." });
  expect(await explain(`request to ${url} failed: HTTP 500 Internal Server Error: x`)).toMatchObject({ message: "The data source had a problem on its own side." });
  expect(await explain(`request to ${url} failed: io: Connection refused (os error 61)`)).toMatchObject({ message: "Couldn't reach the data source." });
  expect(await explain("FRED needs an API key: store FRED_API_KEY with `8ball credentials set fred` or set the environment variable (free key at https://fred.stlouisfed.org)")).toMatchObject({ message: "FRED needs an API key.", retry: true });
  expect(await explain("could not reach the model at http://localhost:11434/v1: Connection refused")).toMatchObject({ message: "Couldn't reach the AI model." });
  expect(await explain("http://192.168.1.20:4889: Connection refused (os error 61)")).toMatchObject({ message: "Couldn't reach the shared model." });
  expect(await explain("cannot read data/sales.csv: No such file or directory (os error 2)")).toMatchObject({ message: "sales.csv isn't there any more." });
  expect(await explain("Error: Error: line 1 column 1: unexpected character: '\\u{3}'")).toMatchObject({ message: "The model text isn't valid YAML." });
  // Already plain text is kept, without a code or an address.
  expect(await explain("step 2 (filter): no column named 'store'")).toEqual({ message: "step 2 (filter): no column named 'store'" });
});

test("plain-language errors: a failing data source shows cause and next step, Retry runs it again, raw text is under Details", async ({ page }) => {
  let status = 404;
  const csv = "day,visits\n" + Array.from({ length: 20 }, (_, i) => `2024-01-${String(i + 1).padStart(2, "0")},${100 + i}`).join("\n") + "\n";
  const server = createServer((_req, res) => {
    res.statusCode = status;
    res.setHeader("Content-Type", "text/csv");
    res.end(status === 200 ? csv : "nope");
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", () => r()));
  const port = (server.address() as { port: number }).port;
  const file = join(mkdtempSync(join(tmpdir(), "8ball-e46-src-")), "sources.8ball.yaml");
  writeFileSync(file, "schema: 8ball/v0\nname: Sources demo\nassumptions:\n  x: { dist: { type: normal, mean: 1, sd: 1 } }\noutputs: { x: {} }\n");
  try {
    await open(page, `/?path=${encodeURIComponent(file)}`);
    await show(page, "Forecasting", "Time series");
    await page.getByRole("button", { name: "Data sources…" }).click();
    const panel = page.locator(".data-sources");
    await page.getByRole("button", { name: "Use url" }).click();
    const address = `http://127.0.0.1:${port}/visits.csv`;
    await page.getByLabel("Request JSON").fill(JSON.stringify({ source: "url", url: address, format: "csv", time: "day", value: "visits" }));
    // 404: not found, nothing to retry.
    await page.getByRole("button", { name: "Preview" }).click();
    const banner = panel.getByRole("alert");
    await expect(banner.locator(".error-main")).toHaveText("The data source doesn't have what was asked for.");
    await expect(banner.locator(".error-main")).not.toContainText(String(port));
    await expect(banner.getByRole("button", { name: "Retry" })).toHaveCount(0);
    await expect(banner.getByText(address)).toBeHidden();
    await banner.getByText("Details").click();
    await expect(banner.getByText(`request to ${address} failed: HTTP 404`, { exact: false })).toBeVisible();
    expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
    // 500: the service's problem; Retry after it recovers.
    status = 500;
    await page.getByRole("button", { name: "Preview" }).click();
    await expect(banner.locator(".error-main")).toHaveText("The data source had a problem on its own side.");
    status = 200;
    await banner.getByRole("button", { name: "Retry" }).click();
    await expect(page.getByRole("table", { name: "Preview rows" }).locator("tbody tr")).toHaveCount(12);
    await expect(banner).toHaveCount(0);
    // Nothing listening: unreachable.
    server.close();
    await page.getByRole("button", { name: "Preview" }).click();
    await expect(banner.locator(".error-main")).toHaveText("Couldn't reach the data source.");
    await expect(banner.getByRole("button", { name: "Retry" })).toBeVisible();
    // The rest of the app still works.
    await expect(page.locator(".sheet table")).toBeVisible();
  } finally {
    server.close();
  }
});

test("plain-language errors: an analysis view's engine error is plain, with the raw text under Details", async ({ page }) => {
  await open(page);
  await show(page, "Forecasting", "Time series");
  await page.getByLabel("Data file path").fill("/nonexistent/sales.csv");
  await page.getByLabel("Data file path").press("Enter");
  const banner = page.getByRole("alert").filter({ has: page.locator(".error-main") });
  await expect(banner.locator(".error-main")).toHaveText("sales.csv isn't there any more.", { timeout: 15_000 });
  await expect(banner.locator(".error-next")).toContainText("Check the file path");
  await banner.getByText("Details").click();
  await expect(banner.locator("pre")).toContainText("/nonexistent/sales.csv");
  expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
});

test("partial runs: a stopped run is marked partial wherever its numbers show", async ({ page }) => {
  await open(page);
  await page.route("**/invoke/run_simulation", async (route) => {
    const response = await route.fetch();
    const body = await response.json();
    body.result.receipt.stop_reason = "cancelled";
    body.result.receipt.trials_run = 400;
    await route.fulfill({ response, json: body });
  });
  await page.getByRole("button", { name: "▶ Run" }).click();
  await expect(page.locator(".stats-grid")).toBeVisible({ timeout: 30_000 });
  const banner = page.getByRole("status").filter({ hasText: "Partial results" });
  await expect(banner).toContainText("stopped after 400 of 1,000 trials");
  await expect(page.locator(".receipt")).toContainText("stopped early (partial)");
  expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
  // The overlay and scatter view shows the same run, so it says so too.
  await show(page, "Results", "Overlay & scatter");
  await expect(banner).toBeVisible();
  // Running again in full clears it.
  await page.unroute("**/invoke/run_simulation");
  await banner.getByRole("button", { name: "Run again" }).click();
  await expect(banner).toHaveCount(0);
  await expect(page.locator(".receipt")).toHaveCount(0); // the overlay view has no receipt
  await show(page, "Results", "Distribution");
  await expect(page.locator(".receipt")).not.toContainText("partial");
});

// e46 review fixes.
const yamlEnd = async (page: Page) => {
  await page.getByRole("tab", { name: "YAML" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.press("ControlOrMeta+End");
  const text = await page.locator(".cm-content").innerText();
  await page.getByRole("tab", { name: "Sheet" }).click();
  return text;
};
const typeInYaml = async (page: Page, text: string) => {
  await page.getByRole("tab", { name: "YAML" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.press("ControlOrMeta+End");
  await page.keyboard.insertText(text);
  await expect(page.locator(".cm-content")).toContainText(text.trim());
  await page.getByRole("tab", { name: "Sheet" }).click();
};

test("review M2: a YAML typing burst is one app-undo step, and the Sheet edit before it survives", async ({ page }) => {
  await open(page);
  const original = await rentCell(page).inputValue();
  await editRent(page, "550");
  await typeInYaml(page, "\n# typed in yaml");
  await undoKey(page);
  expect(await yamlEnd(page)).not.toContain("# typed in yaml");
  await expect(rentCell(page)).toHaveValue("550");
  await undoKey(page);
  await expect(rentCell(page)).toHaveValue(original);
  await redoKey(page);
  await redoKey(page);
  await expect(rentCell(page)).toHaveValue("550");
  expect(await yamlEnd(page)).toContain("# typed in yaml");
});

test("review M2: typing in the YAML editor invalidates redo", async ({ page }) => {
  await open(page);
  const original = await rentCell(page).inputValue();
  await editRent(page, "550");
  await undoKey(page);
  await expect(rentCell(page)).toHaveValue(original);
  await typeInYaml(page, "\n# newer text");
  await redoKey(page);
  await expect(rentCell(page)).toHaveValue(original);
  expect(await yamlEnd(page)).toContain("# newer text");
});

test("review m2: an invalid-cell alert goes when undo changes the cell's value", async ({ page }) => {
  await open(page);
  await editRent(page, "550");
  await rentCell(page).fill("abc");
  await rentCell(page).press("Enter");
  await expect(page.getByRole("alert").filter({ hasText: "Not a number" })).toBeVisible();
  await undoKey(page);
  await expect(rentCell(page)).not.toHaveValue("550");
  await expect(page.getByRole("alert").filter({ hasText: "Not a number" })).toHaveCount(0);
});

test("review m4: a replace asks even while the last edit is still converting to YAML", async ({ page }) => {
  await open(page);
  await page.route("**/invoke/model_to_yaml", async (route) => {
    await new Promise((r) => setTimeout(r, 800));
    await route.continue();
  });
  await rentCell(page).fill("550");
  await rentCell(page).press("Enter");
  await fileMenu(page, "New blank model");
  await expect(prompt(page)).toBeVisible();
  await prompt(page).getByRole("button", { name: "Cancel" }).click();
  await expect(page.locator(".model-name")).toHaveText("Futura Apartments");
  await expect(rentCell(page)).toHaveValue("550");
});

test("review m5 m6: the error screen alerts on its message only and takes the focus; status regions exist before they speak", async ({ page }) => {
  await open(page);
  await expect(page.locator('[role="status"].live-region')).toHaveCount(2);
  await page.route("**/invoke/validate_model", (route) =>
    route.fulfill({ contentType: "application/json", body: JSON.stringify({ ok: true, content_hash: null, parse_error: null, diagnostics: [], model: { schema: "8ball/v0", name: { oops: 1 } } }) }),
  );
  await page.getByRole("tab", { name: "YAML" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.insertText("# x");
  const heading = page.getByRole("heading", { name: "8ball hit a problem" });
  await expect(heading).toBeFocused();
  await expect(page.getByRole("alert").filter({ has: page.locator("textarea") })).toHaveCount(0);
  await expect(page.getByRole("alert").filter({ hasText: "8ball hit a problem" })).toHaveCount(1);
});

test("review m7: error numbers that differ between platforms do not pick a cause", async ({ page }) => {
  await open(page);
  const explained = (raw: string) => page.evaluate(async (r) => (await import("/src/errors.ts")).explainFileError("save", "/m/a.8ball.yaml", r), raw);
  expect(await explained("cannot write /m/a.8ball.yaml: Input/output error (os error 5)")).toMatchObject({ message: "Couldn't save a.8ball.yaml." });
  expect(await explained("cannot write /m/a.8ball.yaml: Broken pipe (os error 32)")).toMatchObject({ message: "Couldn't save a.8ball.yaml." });
  expect(await explained("cannot write /m/a.8ball.yaml: No such device (os error 19)")).toMatchObject({ message: "Couldn't save a.8ball.yaml." });
  expect(await explained("cannot write /m/a.8ball.yaml: Access is denied. (os error 5)")).toMatchObject({ message: "8ball isn't allowed to write a.8ball.yaml." });
});

test("review m9: the Following banner shows the plain cause, not the raw address", async ({ page, context }) => {
  const file = savedCopy();
  await open(page, `/?path=${encodeURIComponent(file)}`);
  await fileMenu(page, "Share on LAN");
  await expect(page.locator(".share-code")).toHaveText(/^\d{6}$/);
  const url = await page.locator(".share-url").innerText();
  const code = await page.locator(".share-code").innerText();
  const follower = await context.newPage();
  await open(follower);
  await fileMenu(follower, "Open shared model…");
  await follower.getByLabel("Share URL").fill(url);
  await follower.getByLabel("Pairing code").fill(code);
  await follower.getByRole("dialog", { name: "Open shared model" }).getByRole("button", { name: "Open" }).click();
  await expect(follower.getByText(/Following 127\.0\.0\.1:\d+ — read-only/)).toBeVisible();
  await follower.route("**/invoke/share_fetch", (route) =>
    route.fulfill({ status: 500, contentType: "application/json", body: JSON.stringify({ kind: "error", message: `${url}: Connection refused (os error 61)` }) }),
  );
  const banner = follower.locator(".banner.share.warn");
  await expect(banner).toContainText("Couldn't reach the shared model.", { timeout: 10_000 });
  await expect(banner).not.toContainText("Connection refused");
  await page.getByRole("button", { name: "Stop sharing" }).click();
});

test("review m1: Retry after a failed Add to model and refresh runs the refresh again", async ({ page }) => {
  let status = 200;
  const csv = "day,visits\n" + Array.from({ length: 20 }, (_, i) => `2024-01-${String(i + 1).padStart(2, "0")},${100 + i}`).join("\n") + "\n";
  let requests = 0;
  const server = createServer((_req, res) => {
    requests++;
    res.statusCode = status;
    res.setHeader("Content-Type", "text/csv");
    res.end(status === 200 ? csv : "nope");
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", () => r()));
  const port = (server.address() as { port: number }).port;
  const dir = mkdtempSync(join(tmpdir(), "8ball-e46-retry-"));
  const file = join(dir, "sources.8ball.yaml");
  writeFileSync(file, "schema: 8ball/v0\nname: Sources demo\nassumptions:\n  x: { dist: { type: normal, mean: 1, sd: 1 } }\noutputs: { x: {} }\n");
  try {
    await open(page, `/?path=${encodeURIComponent(file)}`);
    await show(page, "Forecasting", "Time series");
    await page.getByRole("button", { name: "Data sources…" }).click();
    await page.getByRole("button", { name: "Use url" }).click();
    await page.getByLabel("Request JSON").fill(JSON.stringify({ source: "url", url: `http://127.0.0.1:${port}/visits.csv`, format: "csv", time: "day", value: "visits" }));
    await page.getByRole("button", { name: "Preview" }).click();
    await expect(page.getByRole("table", { name: "Preview rows" }).locator("tbody tr")).toHaveCount(12);
    await page.getByLabel("Data entry name").fill("visits");
    await page.getByLabel("Snapshot path").fill("data/visits.csv");
    status = 500;
    await page.getByRole("button", { name: "Add to model and refresh" }).click();
    const panel = page.locator(".data-sources");
    await expect(panel.locator(".error-main")).toHaveText("The data source had a problem on its own side.");
    status = 200;
    await panel.getByRole("button", { name: "Retry" }).click();
    // The refresh ran again (the snapshot is written); it was not a second preview.
    await expect(panel.locator("[role=status]")).toContainText("Added data entry visits: 20 values");
    expect(readFileSync(join(dir, "data/visits.csv"), "utf8")).toContain("2024-01-01,100");
  } finally {
    server.close();
  }
});

test.describe("dark theme", () => {
  test.use({ colorScheme: "dark" });
  test("invalid cell, undo toast and source panel have no serious accessibility violations", async ({ page }) => {
    await openTemplate(page, "tropical-shampoo");
    await page.getByLabel("Input margin_per_unit").fill("abc");
    await page.getByLabel("Input margin_per_unit").press("Enter");
    await expect(page.getByLabel("Input margin_per_unit")).toHaveAttribute("aria-invalid", "true");
    const row = page.locator(".sheet tr", { hasText: "extra_ad_spend" });
    await row.hover();
    await row.getByRole("button", { name: "Delete extra_ad_spend" }).click();
    await expect(page.getByRole("status").filter({ hasText: "Deleted extra_ad_spend" })).toBeVisible();
    expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
    await page.getByRole("button", { name: "Undo" }).click();
    await page.locator(".sheet tr.clickable", { hasText: "units_rest_of_year" }).click();
    await expect(page.getByRole("dialog", { name: "Source of units_rest_of_year" })).toBeVisible();
    expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
  });

  test("save failure notice and error screen have no serious accessibility violations", async ({ page }) => {
    const file = savedCopy();
    await open(page, `/?path=${encodeURIComponent(file)}`);
    await editRent(page, "612");
    await page.route("**/invoke/write_text", (route) =>
      route.fulfill({ status: 500, contentType: "application/json", body: JSON.stringify({ kind: "error", message: `cannot write ${file}: Permission denied (os error 13)` }) }),
    );
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await expect(failure(page)).toBeVisible();
    await failure(page).getByText("Details").click();
    expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
    await page.route("**/invoke/validate_model", (route) =>
      route.fulfill({ contentType: "application/json", body: JSON.stringify({ ok: true, content_hash: null, parse_error: null, diagnostics: [], model: { schema: "8ball/v0", name: { oops: 1 } } }) }),
    );
    await page.getByRole("tab", { name: "YAML" }).click();
    await page.locator(".cm-content").click();
    await page.keyboard.insertText("# x");
    await expect(page.getByRole("alert").filter({ hasText: "8ball hit a problem" })).toBeVisible();
    expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
  });

  test("partial-run banner and a data source failure have no serious accessibility violations", async ({ page }) => {
    await open(page);
    await page.route("**/invoke/run_simulation", async (route) => {
      const response = await route.fetch();
      const body = await response.json();
      body.result.receipt.stop_reason = "cancelled";
      body.result.receipt.trials_run = 400;
      await route.fulfill({ response, json: body });
    });
    await page.getByRole("button", { name: "▶ Run" }).click();
    await expect(page.getByRole("status").filter({ hasText: "Partial results" })).toBeVisible({ timeout: 30_000 });
    expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
    await show(page, "Forecasting", "Time series");
    await page.getByLabel("Data file path").fill("/nonexistent/sales.csv");
    await page.getByLabel("Data file path").press("Enter");
    await expect(page.locator(".error-main")).toBeVisible({ timeout: 15_000 });
    expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
  });

  test("unsaved-changes prompt has no serious accessibility violations", async ({ page }) => {
    await open(page);
    await editRent(page);
    await fileMenu(page, "New blank model");
    await expect(prompt(page)).toBeVisible();
    expect(await page.evaluate(() => matchMedia("(prefers-color-scheme: dark)").matches)).toBe(true);
    expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
  });
});
