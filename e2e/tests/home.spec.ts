import { expect, test } from "../fixtures.ts";

test("the home page shows the app's name", async ({ page }) => {
  await page.goto("/");

  await expect(page).toHaveTitle("Chalkbook");
  await expect(page.getByRole("heading", { level: 1, name: "Chalkbook" })).toBeVisible();
});

test("healthz reports the database is up", async ({ request }) => {
  const response = await request.get("/healthz");

  expect(response.status()).toBe(200);
  expect(await response.text()).toBe("ok");
});

test("the home page's layout", { tag: "@visual" }, async ({ page }) => {
  await page.goto("/");
  await page.evaluate(async () => {
    await document.fonts.ready;
  });

  await expect(page).toHaveScreenshot("home.png");
});
