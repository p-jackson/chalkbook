import { randomUUID } from "node:crypto";

import type { Page } from "@playwright/test";

import { expect, fontsLoaded, test } from "../fixtures.ts";

const INVITE_INVALID = "That invite code isn't valid";

/** An address no other test uses, since every worker shares one database. */
function newEmail(): string {
  return `new-${randomUUID()}@example.test`;
}

async function signUp(
  page: Page,
  fields: { invite: string; email: string; password: string },
): Promise<void> {
  await page.goto("/signup");
  await page.getByLabel("Invite code").fill(fields.invite);
  await page.getByLabel("Email").fill(fields.email);
  await page.getByLabel("Password", { exact: true }).fill(fields.password);
  await page.getByRole("button", { name: "Sign up" }).click();
}

function invite(codes: Record<string, string> | undefined, label: string): string {
  const code = codes?.[label];
  if (code === undefined) {
    throw new Error(`the fixture has no ${label} invite`);
  }
  return code;
}

test("signing up logs the new user in", async ({ page, fixture }) => {
  const { invites } = await fixture("invites");
  const email = newEmail();

  await signUp(page, { invite: invite(invites, "unused"), email, password: "a long password" });

  await expect(page).toHaveURL("/");
  await expect(page.getByText(`Logged in as ${email}`)).toBeVisible();

  await page.getByRole("button", { name: "Log out" }).click();
  await page.getByLabel("Email").fill(email);
  await page.getByLabel("Password", { exact: true }).fill("a long password");
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(page).toHaveURL("/");
});

test("the invite link fills in the code", async ({ page, fixture }) => {
  const { invites } = await fixture("invites");
  const code = invite(invites, "unused");

  await page.goto(`/signup?invite=${code}`);

  await expect(page.getByLabel("Invite code")).toHaveValue(code);
});

const REFUSED_INVITES: { reason: string; code: (codes: Record<string, string> | undefined) => string }[] =
  [
    { reason: "a wrong", code: () => "ZZZZZZZZ" },
    { reason: "a used", code: (codes) => invite(codes, "used") },
    // The fixture's invite expired the day before the server's frozen "now".
    { reason: "an expired", code: (codes) => invite(codes, "expired") },
  ];

for (const { reason, code: pick } of REFUSED_INVITES) {
  test(`${reason} invite code is refused`, async ({ page, fixture }) => {
    const { invites } = await fixture("invites");
    const code = pick(invites);

    await signUp(page, { invite: code, email: newEmail(), password: "a long password" });

    await expect(page.getByLabel("Invite code")).toHaveAccessibleDescription(INVITE_INVALID);
    await expect(page.getByLabel("Invite code")).toHaveValue(code);
  });
}

test("a taken email is refused", async ({ page, fixture }) => {
  const { user, invites } = await fixture("invites");

  await signUp(page, {
    invite: invite(invites, "unused"),
    email: user.email.toUpperCase(),
    password: "a long password",
  });

  await expect(page.getByLabel("Email")).toHaveAccessibleDescription(
    "That email is already registered",
  );
});

test("a malformed email is refused", async ({ page, fixture }) => {
  const { invites } = await fixture("invites");

  await signUp(page, { invite: invite(invites, "unused"), email: "me@example", password: "a long password" });

  await expect(page.getByLabel("Email")).toHaveAccessibleDescription(
    "Enter an email address like name@example.com",
  );
});

test("an overlong email is refused", async ({ page, fixture }) => {
  const { invites } = await fixture("invites");

  await signUp(page, {
    invite: invite(invites, "unused"),
    email: `${"a".repeat(250)}@example.test`,
    password: "a long password",
  });

  await expect(page.getByLabel("Email")).toHaveAccessibleDescription(
    "That email address is too long",
  );
});

test("a too-short password is refused", async ({ page, fixture }) => {
  const { invites } = await fixture("invites");

  await signUp(page, { invite: invite(invites, "unused"), email: newEmail(), password: "1234567" });

  await expect(page.getByLabel("Password", { exact: true })).toHaveAccessibleDescription(
    "At least 8 characters. Password must be at least 8 characters",
  );
  await expect(page.getByLabel("Password", { exact: true })).toHaveValue("");
});

test("a too-long password is refused", async ({ page, fixture }) => {
  const { invites } = await fixture("invites");

  await signUp(page, { invite: invite(invites, "unused"), email: newEmail(), password: "x".repeat(129) });

  await expect(page.getByLabel("Password", { exact: true })).toHaveAccessibleDescription(
    "At least 8 characters. Password must be at most 128 characters",
  );
});

test("the sign-up page links to logging in", async ({ page }) => {
  await page.goto("/signup");

  await page.getByRole("link", { name: "Log in" }).click();

  await expect(page).toHaveURL("/login");
});

test("the sign-up page's layout", { tag: "@visual" }, async ({ page }) => {
  await page.goto("/signup?invite=ABCD2345");
  await fontsLoaded(page);

  await expect(page).toHaveScreenshot("signup.png");
});

test("the sign-up page with errors", { tag: "@visual" }, async ({ page }) => {
  await signUp(page, { invite: "ZZZZZZZZ", email: "jo@example", password: "short" });
  await expect(page.getByLabel("Invite code")).toHaveAccessibleDescription(INVITE_INVALID);
  await fontsLoaded(page);

  await expect(page).toHaveScreenshot("signup-errors.png");
});
