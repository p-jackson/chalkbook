import { expect, fontsLoaded, logIn, test } from "../fixtures.ts";

test("home shows who's logged in", async ({ page, fixture }) => {
  const handle = await fixture("user");
  await logIn(page, handle);

  await expect(page).toHaveTitle("Chalkbook");
  await expect(page.getByRole("heading", { level: 1, name: "Chalkbook" })).toBeVisible();
  await expect(page.getByText(`Logged in as ${handle.user.email}`)).toBeVisible();
});

test("healthz reports the database is up", async ({ request }) => {
  const response = await request.get("/healthz");

  expect(response.status()).toBe(200);
  expect(await response.text()).toBe("ok");
});

test("the home page's layout", { tag: "@visual" }, async ({ page, fixture }) => {
  await logIn(page, await fixture("user", { user: "jo" }));
  await fontsLoaded(page);

  await expect(page).toHaveScreenshot("home.png");
});
// a new comment to try the allow-comments label in CI
