import { expect, fontsLoaded, logIn, test } from "../fixtures.ts";

const TABS = [
  { name: "Today", path: "/", empty: "No Workouts yet" },
  { name: "Sessions", path: "/sessions", empty: "No Sessions yet" },
  { name: "Workouts", path: "/workouts", empty: "No Workouts yet" },
  { name: "Progress", path: "/progress", empty: "Nothing yet" },
] as const;

test("the tab bar reaches every tab root and marks the current one", async ({ page, fixture }) => {
  await logIn(page, await fixture("user"));
  const tabs = page.getByRole("navigation", { name: "Tabs" });

  for (const tab of [...TABS.slice(1), TABS[0]]) {
    await tabs.getByRole("link", { name: tab.name }).click();

    await expect(page).toHaveURL(tab.path);
    await expect(page.getByRole("heading", { level: 1, name: tab.name })).toBeVisible();
    await expect(page.getByRole("heading", { level: 2, name: tab.empty })).toBeVisible();
    await expect(tabs.getByRole("link", { name: tab.name })).toHaveAttribute("aria-current", "page");
    await expect(tabs.locator("[aria-current]")).toHaveCount(1);
    await expect(page.getByRole("link", { name: /^Back/ })).toHaveCount(0);
  }
});

test("the account page shows who's logged in and goes back to Today", async ({ page, fixture }) => {
  const handle = await fixture("user");
  await logIn(page, handle);
  await page.getByRole("navigation", { name: "Tabs" }).getByRole("link", { name: "Sessions" }).click();

  await page.getByRole("link", { name: "Account" }).click();

  await expect(page).toHaveURL("/account");
  await expect(page.getByRole("heading", { level: 1, name: "Account" })).toBeVisible();
  await expect(page.getByText(handle.user.email)).toBeVisible();
  await expect(page.getByRole("link", { name: "Account" })).toHaveCount(0);
  await expect(
    page.getByRole("navigation", { name: "Tabs" }).getByRole("link", { name: "Today" }),
  ).toHaveAttribute("aria-current", "page");

  await page.getByRole("link", { name: "Back to Today" }).click();
  await expect(page).toHaveURL("/");
});

test("back follows a local ?back= and ignores one that leaves the site", async ({ page, fixture }) => {
  await logIn(page, await fixture("user"));

  await page.goto("/account?back=%2Fprogress");
  await page.getByRole("link", { name: "Back", exact: true }).click();
  await expect(page).toHaveURL("/progress");

  await page.goto("/account?back=https%3A%2F%2Fevil.example");
  await page.getByRole("link", { name: "Back to Today" }).click();
  await expect(page).toHaveURL("/");
});

test("the tab bar floats at the bottom of the screen", async ({ page, fixture }) => {
  await logIn(page, await fixture("user"));

  // The gap between the tab bar's bottom edge and the viewport's.
  const gap = await page
    .getByRole("navigation", { name: "Tabs" })
    .evaluate((nav) => window.innerHeight - nav.getBoundingClientRect().bottom);

  expect(gap).toBeGreaterThanOrEqual(16);
  expect(gap).toBeLessThanOrEqual(48);
});

test("healthz reports the database is up", async ({ request }) => {
  const response = await request.get("/healthz");

  expect(response.status()).toBe(200);
  expect(await response.text()).toBe("ok");
});

for (const tab of TABS) {
  test(`the ${tab.name} tab's empty state`, { tag: "@visual" }, async ({ page, fixture }) => {
    await logIn(page, await fixture("user", { user: "jo" }));
    await page.goto(tab.path);
    await fontsLoaded(page);

    await expect(page).toHaveScreenshot(`${tab.name.toLowerCase()}.png`);
  });
}

test("the account page's layout", { tag: "@visual" }, async ({ page, fixture }) => {
  await logIn(page, await fixture("user", { user: "jo" }));
  await page.goto("/account");
  await fontsLoaded(page);

  await expect(page).toHaveScreenshot("account.png");
});
