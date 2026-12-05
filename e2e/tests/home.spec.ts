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
