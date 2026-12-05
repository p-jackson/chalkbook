import { defineConfig, devices } from "@playwright/test";

// Run through `cargo xtask e2e` (iterating) or `cargo xtask check` (the gate),
// which build `chalkbook`, bundle its assets and set CHALKBOOK_BIN. Each worker
// starts its own server and database (see fixtures.ts, ADR 0006).
export default defineConfig({
  testDir: "./tests",
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  retries: 0,
  reporter: [["list"], ["html", { open: "never" }]],
  use: {
    trace: "retain-on-failure",
    // A fixed zone away from UTC, so "local now" (ADR 0008) is exercised.
    timezoneId: "Pacific/Auckland",
    locale: "en-NZ",
  },
  projects: [
    {
      // Native headless WebKit. No Docker needed.
      name: "functional",
      grepInvert: /@visual/,
      use: { ...devices["iPhone 15"] },
    },
    {
      // Only @visual tests. Their browser moves into the pinned Playwright
      // container (ADR 0005) with the first visual baseline.
      name: "visual",
      grep: /@visual/,
      use: { ...devices["iPhone 15"] },
    },
  ],
});
