// e46: unsaved-changes guard, undo, safe Sheet edits, open/save failures and plain-language errors.
import { copyFileSync, mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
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

test.describe("dark theme", () => {
  test.use({ colorScheme: "dark" });
  test("unsaved-changes prompt has no serious accessibility violations", async ({ page }) => {
    await open(page);
    await editRent(page);
    await fileMenu(page, "New blank model");
    await expect(prompt(page)).toBeVisible();
    expect(await page.evaluate(() => matchMedia("(prefers-color-scheme: dark)").matches)).toBe(true);
    expect(serious(await new AxeBuilder({ page }).analyze())).toEqual([]);
  });
});
