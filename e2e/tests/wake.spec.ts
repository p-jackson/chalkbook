import { expect, test } from "../fixtures.ts";

// The document shell fetches /wake when the tab is shown, so a suspended Fly
// Machine resumes before anything is tapped (ADR 0007).

test("opening a page wakes the server", async ({ page }) => {
  const wake = page.waitForResponse((response) => new URL(response.url()).pathname === "/wake");

  await page.goto("/login");

  expect((await wake).status()).toBe(204);
});

test("showing the tab again wakes the server", async ({ page }) => {
  // The load's own wake first, so the one below can only be the tab's.
  const loaded = page.waitForResponse((response) => new URL(response.url()).pathname === "/wake");
  await page.goto("/login");
  await loaded;
  const wake = page.waitForResponse((response) => new URL(response.url()).pathname === "/wake");

  // Playwright can't hide and show a tab, but the page is visible, so the
  // event it gets on unlock is enough.
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));

  expect((await wake).status()).toBe(204);
});
