// Native desktop end-to-end: the real debug app (`tauri build --debug --no-bundle`) driven over
// WebDriver by tauri-driver. Native Open/Save dialogs are replaced by the debug-only test hook in
// src-tauri/src/lib.rs (EIGHTBALL_TEST_DIALOG_PATH, EIGHTBALL_TEST_SAVE_DIR); the file commands are real.
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { Builder, By, until } from "selenium-webdriver";

const root = fileURLToPath(new URL("../../..", import.meta.url));
const application =
  process.env.EIGHTBALL_APP ?? join(root, "target", "debug", process.platform === "win32" ? "eightball-desktop.exe" : "eightball-desktop");
const workbook = join(root, "specs/epics/e15-excel-model-import/spike/fixtures/futura-apartments.xlsx");
const saveDir = mkdtempSync(join(tmpdir(), "8ball-native-"));
// Inherited by tauri-driver, the native WebDriver and the app it launches.
process.env.EIGHTBALL_TEST_DIALOG_PATH = workbook;
process.env.EIGHTBALL_TEST_SAVE_DIR = saveDir;

const WAIT = 60_000;
// Every hook and test fails instead of hanging the job (e.g. when the WebDriver session never starts).
const LIMIT = { timeout: 180_000 };
const log = (m) => console.error(`[e2e-native] ${m}`);
let tauriDriver;
let driver;

before(async () => {
  assert.ok(existsSync(application), `build the app first: ${application}`);
  const args = process.env.NATIVE_DRIVER ? ["--native-driver", process.env.NATIVE_DRIVER] : [];
  log(`tauri-driver ${args.join(" ")} → ${application}`);
  tauriDriver = spawn(process.env.TAURI_DRIVER ?? "tauri-driver", args, { stdio: "inherit" });
  tauriDriver.on("error", (e) => log(`tauri-driver: ${e.message}`));
  // tauri-driver needs a moment to listen on 4444.
  for (let attempt = 0; ; attempt++) {
    try {
      driver = await new Builder()
        .usingServer("http://127.0.0.1:4444/")
        .withCapabilities({ browserName: "wry", "tauri:options": { application } })
        .build();
      break;
    } catch (e) {
      log(`session attempt ${attempt}: ${e.message}`);
      if (attempt >= 20) throw e;
      await new Promise((r) => setTimeout(r, 1000));
    }
  }
}, LIMIT);

after(async () => {
  if (driver) {
    // Last screen, uploaded by CI when a step fails.
    const shots = join(fileURLToPath(new URL(".", import.meta.url)), "screenshots");
    mkdirSync(shots, { recursive: true });
    await driver.takeScreenshot().then((png) => writeFileSync(join(shots, "last.png"), png, "base64")).catch(() => {});
    await driver.quit().catch(() => {});
  }
  tauriDriver?.kill();
}, LIMIT);

const css = (selector) => driver.wait(until.elementLocated(By.css(selector)), WAIT, `no ${selector}`);
const button = (name, within = "") =>
  driver.wait(until.elementLocated(By.xpath(`${within}//button[normalize-space()="${name}"]`)), WAIT, `no button ${name}`);
const importer = '//*[contains(@class, "import-excel")]';
// textContent: WebKitWebDriver's getText returned "" for some header text.
const textOf = async (selector) => {
  await css(selector);
  return driver.executeScript("return document.querySelector(arguments[0]).textContent", selector);
};
async function waitFor(check, message) {
  await driver.wait(async () => Boolean(await check()), WAIT, message);
}
async function menu(item) {
  await (await button("File ▾")).click();
  await (await driver.wait(until.elementLocated(By.xpath(`//*[@role="menuitem"][normalize-space(span)="${item}"]`)), WAIT)).click();
}
const saved = (suffix) => readdirSync(saveDir).filter((f) => f.endsWith(suffix));

test("launches the app with the default model", LIMIT, async () => {
  await css(".sheet table");
  assert.equal(await textOf(".model-name"), "Futura Apartments");
});

test("opens a template from the gallery", LIMIT, async () => {
  // The welcome screen shows on first launch (a fresh profile in CI); either way, reach the gallery.
  const welcome = await driver.findElements(By.css(".welcome"));
  await (await button(welcome.length ? "Browse templates" : "Templates")).click();
  await (await css('.template-card[data-template="vision-research"]')).click();
  await waitFor(async () => (await textOf(".model-name")) === "Vision Research — ClearView", "template not loaded");
});

test("runs the simulation", LIMIT, async () => {
  await (await button("▶ Run")).click();
  const stats = await css(".stats-grid");
  await driver.wait(until.elementIsVisible(stats), WAIT);
  assert.match(await stats.getText(), /Mean/);
});

test("saves the model through the (test) save dialog", LIMIT, async () => {
  await (await button("Save")).click();
  await waitFor(() => saved(".8ball.yaml").length === 1, `no model saved in ${saveDir}`);
  const text = readFileSync(join(saveDir, saved(".8ball.yaml")[0]), "utf8");
  assert.match(text, /^name: Vision Research — ClearView$/m);
  await waitFor(async () => !(await textOf(".file")).includes("unsaved"), "file name not shown");
});

test("exports the HTML report", LIMIT, async () => {
  await menu("Export HTML report…");
  await waitFor(() => saved("-report.html").some((f) => readFileSync(join(saveDir, f), "utf8").includes("</html>")), `no report in ${saveDir}`);
  const html = readFileSync(join(saveDir, saved("-report.html")[0]), "utf8");
  assert.match(html, /Vision Research/);
});

test("Open on a file that is not an 8ball model says so and keeps the model", LIMIT, async () => {
  // The test dialog hook answers Open with the Excel workbook: read_text fails (not text) and the notice says what to do.
  const name = await textOf(".model-name");
  await (await button("Open")).click();
  await waitFor(async () => /isn't an 8ball model/.test(await textOf(".error-main")), "no 'not an 8ball model' notice");
  assert.match(await textOf(".error-next"), /Import Excel/);
  assert.equal(await textOf(".model-name"), name);
  await (await button("Dismiss", '//*[contains(@class, "error-banner")]')).click();
});

test("Save into a folder that is gone says why and keeps the changes", LIMIT, async () => {
  // The model was saved into saveDir above; with the folder removed the real write_text command fails.
  rmSync(saveDir, { recursive: true, force: true });
  try {
    await (await button("Save")).click();
    await waitFor(async () => /isn't there any more/.test(await textOf(".error-main")), "no save failure notice");
    assert.match(await textOf(".error-next"), /Save as/);
  } finally {
    mkdirSync(saveDir, { recursive: true });
  }
  await (await button("Dismiss", '//*[contains(@class, "error-banner")]')).click();
});

test("imports the Futura Apartments workbook", LIMIT, async () => {
  await menu("Import Excel…");
  await css(".import-excel fieldset.sheet-cells");
  await (await button("Import", importer)).click();
  await waitFor(
    async () =>
      (await textOf(".import-summary")) ===
      "2 formula cells: 2 converted, 0 approximated, 0 folded, 0 presentation, 0 refused, 0 not imported",
    "import summary",
  );
  await (await button("Load model", importer)).click();
  await waitFor(async () => (await textOf(".model-name")) === "futura-apartments", "imported model not loaded");
  assert.equal(await textOf(".file"), "unsaved");
});

// Last: it ends by closing the window. Closing with unsaved changes asks first (Tauri close-requested);
// the browser bridge cannot raise that event. (Not run on macOS: it has no WKWebView driver.)
test("closing the window with unsaved changes asks first", LIMIT, async () => {
  const cell = await css('input.cell[aria-label^="Input "]');
  await cell.clear();
  await cell.sendKeys("123456", "\uE007");
  await waitFor(async () => (await textOf(".file")).includes("•"), "edit not marked unsaved");
  await driver.close();
  const prompt = await css('[role="alertdialog"]');
  assert.match(await prompt.getText(), /Save changes to/);
  // Cancel keeps the window and the edit.
  await (await button("Cancel", '//*[@role="alertdialog"]')).click();
  await waitFor(async () => (await driver.findElements(By.css('[role="alertdialog"]'))).length === 0, "prompt still open");
  assert.match(await textOf(".file"), /•/);
  // Don't save closes it.
  await driver.close();
  await (await button("Don't save", '//*[@role="alertdialog"]')).click();
  await waitFor(async () => (await driver.getAllWindowHandles()).length === 0, "window still open").catch(() => {});
});
