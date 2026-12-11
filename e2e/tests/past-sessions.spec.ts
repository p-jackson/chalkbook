import type { Page } from "@playwright/test";

import { type Handle, expect, fontsLoaded, logIn, test } from "../fixtures.ts";

function sessionPath(handle: Handle, label: string): string {
  const id = handle.sessions?.[label];
  if (id === undefined) {
    throw new Error(`the fixture has no ${label} Session`);
  }
  return `/sessions/${String(id)}`;
}

function main(page: Page) {
  return page.getByRole("main");
}

function row(page: Page, name: string | RegExp) {
  return main(page).getByRole("link", { name });
}

function box(page: Page, label: string) {
  return main(page).getByRole("button", { name: label, exact: true });
}

async function submitCleared(page: Page, label: string): Promise<void> {
  await page.getByLabel(label).evaluate((input: HTMLInputElement) => {
    input.value = "";
    if (input.form !== null) {
      input.form.noValidate = true;
    }
  });
  await page.getByRole("button", { name: "Save" }).click();
}

function key(page: Page, name: string) {
  return page.getByRole("dialog").getByRole("group", { name: "Keypad" }).getByRole("button", { name, exact: true });
}

test("the Sessions tab lists Sessions by month with the unfinished one first", async ({ page, fixture }) => {
  const handle = await fixture("session-history");
  await logIn(page, handle);

  await page.getByRole("navigation", { name: "Tabs" }).getByRole("link", { name: /^Sessions/ }).click();

  await expect(main(page).getByRole("heading", { level: 2 })).toHaveText([
    "Unfinished",
    "January 2026",
    "December 2025",
  ]);
  await expect(main(page).getByRole("listitem")).toHaveText([
    /Ad hoc Session\s*0:30 · 1\/3 sets/,
    /Ad hoc Session\s*Sun 4 Jan · 21:00–21:45,\s*2 sets/,
    /Ad hoc Session\s*Fri 26 Dec · 20:30–21:30,\s*3 sets/,
  ]);
  await row(page, /Fri 26 Dec/).click();
  await expect(page).toHaveURL(sessionPath(handle, "last-month"));
  await expect(page.getByText("Finished Fri 26 Dec · 20:30–21:30 · 1:00 · 3 sets")).toBeVisible();
});

test("editing a finished Session's times, a set and when it was done", async ({ page, fixture }) => {
  const handle = await fixture("finished-session");
  await logIn(page, handle);
  await page.goto(sessionPath(handle, "yesterday"));
  await expect(page.getByText("Finished Sun 4 Jan · 21:00–21:45 · 0:45 · 2 sets")).toBeVisible();
  await expect(box(page, "Set 1: 100 kg × 5 @8")).toBeDisabled();

  await row(page, "Edit").click();
  await row(page, /^Times/).click();
  await expect(page.getByRole("heading", { level: 1, name: "Times" })).toBeVisible();
  await page.getByLabel("Ended").fill("2026-01-04T20:30");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("The end can’t be before the start")).toBeVisible();
  await submitCleared(page, "Started");
  await expect(page.getByText("Enter a date and time")).toBeVisible();
  await page.getByLabel("Started").fill("2026-01-04T20:15");
  await page.getByLabel("Ended").fill("2026-01-04T21:30");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(row(page, /^Times/)).toContainText("Sun 4 Jan · 20:15–21:30");

  await box(page, "Set 2: 100 kg × 5 @8.5").click();
  await key(page, "9").click();
  await key(page, "0").click();
  await page.getByRole("dialog").getByRole("button", { name: "Save", exact: true }).click();
  await expect(box(page, "Set 2: 90 kg × 5 @8.5")).toBeVisible();

  await row(page, /^Squat · Set 2/).click();
  await expect(page.getByRole("heading", { level: 1, name: "Squat · Set 2" })).toBeVisible();
  await submitCleared(page, "Done at");
  await expect(page.getByText("Enter a date and time")).toBeVisible();
  await page.getByLabel("Done at").fill("2026-01-04T20:20");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(row(page, /^Squat · Set 2/)).toContainText("20:20");

  await main(page).getByRole("link", { name: "Done" }).click();
  await expect(page.getByText("Finished Sun 4 Jan · 20:15–21:30 · 1:15 · 2 sets")).toBeVisible();
  await expect(box(page, "Set 2: 90 kg × 5 @8.5")).toBeDisabled();
});

test("a deleted Session disappears from the Sessions tab and from Today's Last Session", async ({
  page,
  fixture,
}) => {
  const handle = await fixture("finished-session");
  await logIn(page, handle);
  await expect(main(page).getByRole("heading", { name: "Last Session" })).toBeVisible();
  await row(page, /^Ad hoc Session/).click();

  await row(page, "Delete Session").click();
  await expect(page.getByRole("heading", { level: 1, name: "Delete Session?" })).toBeVisible();
  await expect(
    page.getByText("“Ad hoc Session” from Sun 4 Jan and its 2 sets will be gone from your history."),
  ).toBeVisible();
  await page.getByRole("button", { name: "Delete Session" }).click();

  await expect(page).toHaveURL("/sessions");
  await expect(page.getByText("No Sessions yet")).toBeVisible();
  await page.getByRole("navigation", { name: "Tabs" }).getByRole("link", { name: /^Today/ }).click();
  await expect(page.getByRole("button", { name: "Start an empty Session" })).toBeVisible();
  await expect(main(page).getByRole("heading", { name: "Last Session" })).toHaveCount(0);
  const response = await page.goto(sessionPath(handle, "yesterday"));
  expect(response?.status()).toBe(404);
});

test("another user's finished Session can't be edited or deleted", async ({ page, fixture }) => {
  const alice = await fixture("finished-session");
  await logIn(page, await fixture("finished-session"));
  const path = sessionPath(alice, "yesterday");

  for (const url of [`${path}?edit=true`, `${path}/times`, `${path}/delete`]) {
    const response = await page.goto(url);
    expect(response?.status()).toBe(404);
  }
  const deleting = await page.request.post(`${path}/delete`, { maxRedirects: 0 });
  expect(deleting.status()).toBe(404);
});

test("the Sessions tab and a finished Session", { tag: "@visual" }, async ({ page, fixture }) => {
  const handle = await fixture("session-history", { user: "mira" });
  await logIn(page, handle);
  await page.goto("/sessions");
  await fontsLoaded(page);
  await expect.soft(page).toHaveScreenshot("sessions-tab.png", { fullPage: true });

  const yesterday = sessionPath(handle, "yesterday");
  await page.goto(yesterday);
  await expect.soft(page).toHaveScreenshot("finished-session.png", { fullPage: true });

  await page.goto(`${yesterday}?edit=true`);
  await expect.soft(page).toHaveScreenshot("finished-session-editing.png", { fullPage: true });

  await page.goto(`${yesterday}/times`);
  await expect.soft(page).toHaveScreenshot("session-times.png");

  await page.goto(yesterday);
  await row(page, "Delete Session").click();
  await expect(page.getByRole("heading", { level: 1, name: "Delete Session?" })).toBeVisible();
  await expect.soft(page).toHaveScreenshot("delete-session.png");

  await page.goto(`${yesterday}?edit=true`);
  await row(page, /^Squat · Set 1/).click();
  await expect(page.getByRole("heading", { level: 1, name: "Squat · Set 1" })).toBeVisible();
  await expect.soft(page).toHaveScreenshot("set-done-at.png");
});
