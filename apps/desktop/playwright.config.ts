import { defineConfig } from "@playwright/test";

// UI tests run the real frontend against the dev HTTP bridge (see e2e/README.md).
export default defineConfig({
  testDir: "e2e",
  timeout: 60_000,
  fullyParallel: false,
  workers: 1,
  reporter: process.env.CI ? [["github"], ["list"]] : "list",
  use: { baseURL: "http://localhost:1420", viewport: { width: 1280, height: 860 }, trace: "retain-on-failure" },
  webServer: [
    {
      command: "cargo run -q -p eightball-desktop --features dev-bridge --example dev-bridge",
      cwd: "../..",
      // Paces frontier sweeps (bridge only) so the Cancel test can catch one mid-sweep on any machine.
      env: { EIGHTBALL_TEST_FRONTIER_DELAY_MS: "10" },
      url: "http://127.0.0.1:1430/invoke/templates",
      reuseExistingServer: !process.env.CI,
      timeout: 600_000,
    },
    {
      command: "npx vite --port 1420 --strictPort",
      env: { VITE_BRIDGE: "1" },
      url: "http://localhost:1420",
      reuseExistingServer: !process.env.CI,
      timeout: 60_000,
    },
  ],
});
