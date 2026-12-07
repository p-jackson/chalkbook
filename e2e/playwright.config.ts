import { defineConfig, devices } from "@playwright/test";

const TIME_ZONE_AWAY_FROM_UTC = "Pacific/Auckland";

const browserAt = (wsEndpoint: string | undefined) =>
  wsEndpoint === undefined ? {} : { connectOptions: { wsEndpoint, exposeNetwork: "<loopback>" } };

export default defineConfig({
  testDir: "./tests",
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  retries: 0,
  workers: process.env.CI === undefined ? "50%" : Number(process.env.E2E_WORKERS),
  reporter: [["list"], ["html", { open: "never" }]],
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
    timezoneId: TIME_ZONE_AWAY_FROM_UTC,
    locale: "en-NZ",
  },
  projects: [
    {
      name: "functional",
      grepInvert: /@visual/,
      use: {
        ...devices["iPhone 15"],
        ...browserAt(process.env.CHALKBOOK_FUNCTIONAL_WS_ENDPOINT),
      },
    },
    {
      name: "visual",
      grep: /@visual/,
      use: {
        ...devices["iPhone 15"],
        colorScheme: "light",
        ...browserAt(process.env.CHALKBOOK_VISUAL_WS_ENDPOINT),
      },
    },
  ],
});
