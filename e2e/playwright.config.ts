import { defineConfig, devices } from "@playwright/test";

// Run through `cargo xtask e2e` (iterating) or `cargo xtask check` (the gate),
// which build `chalkbook`, bundle its assets and set CHALKBOOK_BIN. Each worker
// starts its own server and database (see fixtures.ts, ADR 0006).

// The `playwright run-server` in the pinned container that `cargo xtask e2e`
// starts for the visual project (ADR 0005). fixtures.ts refuses to run a
// visual test without it, so a baseline can't come from a native browser.
const visualBrowser = process.env.CHALKBOOK_VISUAL_WS_ENDPOINT;

export default defineConfig({
  testDir: "./tests",
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  retries: 0,
  reporter: [["list"], ["html", { open: "never" }]],
  // One set of baselines, all made in Linux, so no `{platform}` in the path.
  snapshotPathTemplate: "{testDir}/__screenshots__/{testFilePath}/{arg}{ext}",
  expect: {
    toHaveScreenshot: {
      maxDiffPixels: 0,
      animations: "disabled",
      caret: "hide",
      scale: "css",
    },
  },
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
      // Only @visual tests, with their browser in the pinned Playwright
      // container. The app stays on the host: `<loopback>` sends the browser's
      // requests for 127.0.0.1 back through the test runner.
      name: "visual",
      grep: /@visual/,
      use: {
        ...devices["iPhone 15"],
        colorScheme: "light",
        ...(visualBrowser === undefined
          ? {}
          : { connectOptions: { wsEndpoint: visualBrowser, exposeNetwork: "<loopback>" } }),
      },
    },
  ],
});
