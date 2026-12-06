import { defineConfig, devices } from "@playwright/test";

const TIME_ZONE_AWAY_FROM_UTC = "Pacific/Auckland";

const pinnedContainerBrowser = process.env.CHALKBOOK_VISUAL_WS_ENDPOINT;

export default defineConfig({
  testDir: "./tests",
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  retries: 0,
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
      use: { ...devices["iPhone 15"] },
    },
    {
      name: "visual",
      grep: /@visual/,
      use: {
        ...devices["iPhone 15"],
        colorScheme: "light",
        ...(pinnedContainerBrowser === undefined
          ? {}
          : { connectOptions: { wsEndpoint: pinnedContainerBrowser, exposeNetwork: "<loopback>" } }),
      },
    },
  ],
});
