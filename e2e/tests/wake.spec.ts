import { expect, test } from "../fixtures.ts";

const isWake = (response: { url(): string }) => new URL(response.url()).pathname === "/wake";

test("opening a page wakes the server", async ({ page }) => {
  const wake = page.waitForResponse(isWake);

  await page.goto("/login");

  expect((await wake).status()).toBe(204);
});

test("showing the tab again wakes the server", async ({ page }) => {
  const wakeOnLoad = page.waitForResponse(isWake);
  await page.goto("/login");
  await wakeOnLoad;
  const wakeOnShow = page.waitForResponse(isWake);

  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));

  expect((await wakeOnShow).status()).toBe(204);
});
