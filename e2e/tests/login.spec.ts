import { expect, fontsLoaded, logIn, test } from "../fixtures.ts";

const INCORRECT = "Email or password is incorrect";

test("a logged-out visit is sent to log in and returned after", async ({ page, fixture }) => {
  const handle = await fixture("user");

  await page.goto("/?tab=sets");
  await expect(page).toHaveURL("/login?next=%2F%3Ftab%3Dsets");
  await page.getByLabel("Email").fill(handle.user.email);
  await page.getByLabel("Password", { exact: true }).fill(handle.user.password);
  await page.getByRole("button", { name: "Log in" }).click();

  await expect(page).toHaveURL("/?tab=sets");
  await expect(page.getByRole("heading", { level: 1, name: "Today" })).toBeVisible();
});

test("a next that leaves the site is ignored", async ({ page, fixture }) => {
  const handle = await fixture("user");

  await page.goto("/login?next=%2F%2Fevil.example");
  await page.getByLabel("Email").fill(handle.user.email);
  await page.getByLabel("Password", { exact: true }).fill(handle.user.password);
  await page.getByRole("button", { name: "Log in" }).click();

  await expect(page).toHaveURL("/");
});

test("a wrong password is refused", async ({ page, fixture }) => {
  const handle = await fixture("user");

  await page.goto("/login");
  await page.getByLabel("Email").fill(handle.user.email);
  await page.getByLabel("Password", { exact: true }).fill("not-the-password");
  await page.getByRole("button", { name: "Log in" }).click();

  await expect(page.getByRole("alert")).toHaveText(INCORRECT);
  await expect(page.getByLabel("Email")).toHaveValue(handle.user.email);
  await expect(page.getByLabel("Password", { exact: true })).toHaveValue("");
});

test("an unknown email gets the same message", async ({ page }) => {
  await page.goto("/login");
  await page.getByLabel("Email").fill("nobody@example.test");
  await page.getByLabel("Password", { exact: true }).fill("fixture-password");
  await page.getByRole("button", { name: "Log in" }).click();

  await expect(page.getByRole("alert")).toHaveText(INCORRECT);
});

test("the login page says how to reset a password", async ({ page }) => {
  await page.goto("/login");

  await expect(page.getByText("Forgot your password? Contact the admin to reset it.")).toBeVisible();
  await page.getByRole("link", { name: "Sign up" }).click();
  await expect(page).toHaveURL("/signup");
});

test("the password can be shown and hidden", async ({ page }) => {
  await page.goto("/login");
  const password = page.getByLabel("Password", { exact: true });
  await password.fill("secret words");

  await page.getByRole("button", { name: "Show" }).click();
  await expect(password).toHaveAttribute("type", "text");
  await page.getByRole("button", { name: "Hide" }).click();
  await expect(password).toHaveAttribute("type", "password");
  await expect(password).toHaveValue("secret words");
});

test("logging out ends the login", async ({ page, fixture }) => {
  await logIn(page, await fixture("user"));
  await page.getByRole("link", { name: "Account" }).click();

  await page.getByRole("button", { name: "Log out" }).click();

  await expect(page).toHaveURL("/login");
  await page.goto("/");
  await expect(page).toHaveURL("/login?next=%2F");
});

test("the login page's layout", { tag: "@visual" }, async ({ page }) => {
  await page.goto("/login");
  await fontsLoaded(page);

  await expect(page).toHaveScreenshot("login.png");
});

test("the login page with an error", { tag: "@visual" }, async ({ page }) => {
  await page.goto("/login");
  await page.getByLabel("Email").fill("jo@example.test");
  await page.getByLabel("Password", { exact: true }).fill("not-the-password");
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(page.getByRole("alert")).toBeVisible();
  await fontsLoaded(page);

  await expect(page).toHaveScreenshot("login-error.png");
});
