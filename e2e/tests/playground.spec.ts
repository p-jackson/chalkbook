import { readdir } from "node:fs/promises";
import path from "node:path";

import { expect, test } from "../fixtures.ts";

// A baseline for every named example on /_playground (ADR 0005), found from the
// index so a new example can't be missed. Soft assertions report every changed
// example in one run.
test("every playground example matches its baseline", { tag: "@visual" }, async ({ page }, testInfo) => {
  await page.goto("/_playground");
  const hrefs = await page
    .getByRole("main")
    .getByRole("link")
    .evaluateAll((links) => links.map((link) => link.getAttribute("href") ?? ""));
  expect(hrefs.length).toBeGreaterThan(0);

  const baselines: string[] = [];
  for (const href of hrefs) {
    // `/_playground/stack/default` → `stack-default.png`
    const baseline = `${href.replace("/_playground/", "").replace("/", "-")}.png`;
    baselines.push(baseline);
    await page.goto(href);
    await page.evaluate(async () => {
      await document.fonts.ready;
    });
    await expect.soft(page.locator("[data-playground-example]")).toHaveScreenshot(baseline);
  }

  // A removed or renamed example leaves its old baseline behind.
  const directory = path.dirname(testInfo.snapshotPath("example.png"));
  const onDisk = (await readdir(directory).catch(() => [])).filter((file) => file.endsWith(".png"));
  const orphans = onDisk.filter((file) => !baselines.includes(file));
  expect(orphans, `baselines with no example: delete them from ${directory}`).toEqual([]);
});
