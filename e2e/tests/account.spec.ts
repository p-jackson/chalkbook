import type { Page } from "@playwright/test";

import { expect, fontsLoaded, logIn, test } from "../fixtures.ts";

const NEW_PASSWORD = "a brand new password";

async function changePassword(page: Page, current: string, next: string): Promise<void> {
  await page.getByLabel("Current password").fill(current);
  await page.getByLabel("New password").fill(next);
  await page.getByRole("button", { name: "Change password" }).click();
}

test("changing the password logs out other browsers and keeps this one", async ({
  page,
  fixture,
  browser,
  server,
}) => {
  const handle = await fixture("user");
  const otherBrowser = await browser.newContext({ baseURL: server.url });
  const otherPage = await otherBrowser.newPage();
  await logIn(otherPage, handle);
  await logIn(page, handle);
  await page.goto("/account");

  await changePassword(page, handle.user.password, NEW_PASSWORD);

  await expect(page.getByRole("status")).toHaveText(
    "Password changed. Any other browsers have been logged out.",
  );
  await page.goto("/");
  await expect(page).toHaveURL("/");
  await otherPage.goto("/");
  await expect(otherPage).toHaveURL("/login?next=%2F");
  await logIn(otherPage, { ...handle, user: { ...handle.user, password: NEW_PASSWORD } });
  await otherBrowser.close();
});

test("a wrong current password is refused", async ({ page, fixture }) => {
  await logIn(page, await fixture("user"));
  await page.goto("/account");

  await changePassword(page, "not-the-password", NEW_PASSWORD);

  await expect(page.getByLabel("Current password")).toHaveAccessibleDescription(
    "Current password is incorrect",
  );
  await expect(page.getByLabel("Current password")).toHaveValue("");
  await expect(page.getByLabel("New password")).toHaveValue("");
});

for (const { length, password, message } of [
  { length: "too-short", password: "1234567", message: "Password must be at least 8 characters" },
  { length: "too-long", password: "x".repeat(129), message: "Password must be at most 128 characters" },
]) {
  test(`a ${length} new password is refused`, async ({ page, fixture }) => {
    const { user } = await fixture("user");
    await page.goto("/login?next=%2Faccount");
    await page.getByLabel("Email").fill(user.email);
    await page.getByLabel("Password", { exact: true }).fill(user.password);
    await page.getByRole("button", { name: "Log in" }).click();

    await changePassword(page, user.password, password);

    await expect(page.getByLabel("New password")).toHaveAccessibleDescription(
      `At least 8 characters. ${message}`,
    );
  });
}

test("the account page with errors, then after a change", { tag: "@visual" }, async ({ page, fixture }) => {
  const { user } = await fixture("user", { user: "sam" });
  await page.goto("/login?next=%2Faccount");
  await page.getByLabel("Email").fill(user.email);
  await page.getByLabel("Password", { exact: true }).fill(user.password);
  await page.getByRole("button", { name: "Log in" }).click();

  await changePassword(page, "not-the-password", "short");
  await expect(page.getByLabel("Current password")).toHaveAccessibleDescription(
    "Current password is incorrect",
  );
  await fontsLoaded(page);
  await expect(page).toHaveScreenshot("account-errors.png", { fullPage: true });

  await changePassword(page, user.password, NEW_PASSWORD);
  await expect(page.getByRole("status")).toBeVisible();
  await fontsLoaded(page);
  await expect(page).toHaveScreenshot("account-password-changed.png", { fullPage: true });
});
