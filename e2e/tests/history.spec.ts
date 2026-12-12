import type { Page } from "@playwright/test";

import { type Handle, expect, fontsLoaded, logIn, test } from "../fixtures.ts";

function sessionPath(handle: Handle): string {
  const id = handle.sessions?.today;
  if (id === undefined) {
    throw new Error("the fixture has no today Session");
  }
  return `/sessions/${String(id)}`;
}

function sheet(page: Page) {
  return page.getByRole("dialog");
}

function section(page: Page, exercise: string) {
  return page
    .getByRole("main")
    .locator("section")
    .filter({ has: page.getByRole("heading", { level: 2, name: exercise }) });
}

function history(page: Page, exercise: string) {
  return section(page, exercise).locator("dl > div");
}

function box(page: Page, exercise: string, label: string) {
  return section(page, exercise).getByRole("button", { name: label, exact: true });
}

function value(page: Page, name: string) {
  return sheet(page)
    .getByRole("group", { name: "What was done" })
    .getByRole("button", { name: new RegExp(`^${name}`) });
}

function sameAsLast(page: Page) {
  return sheet(page).getByRole("button", { name: /^Same as last/ });
}

async function expectShown(page: Page, name: string, shown: string): Promise<void> {
  await expect
    .poll(async () => (await value(page, name).innerText()).replace(/\s+/g, " ").trim())
    .toBe(`${name} ${shown}`);
}

async function openToday(page: Page, handle: Handle): Promise<void> {
  await logIn(page, handle);
  await page.goto(sessionPath(handle));
  await expect(box(page, "Squat", "Set 1: empty")).toBeVisible();
}

test("each Exercise done before shows its Last Time and Best, and one never done shows neither", async ({
  page,
  fixture,
}) => {
  await openToday(page, await fixture("logging-with-history"));

  await expect(history(page, "Squat")).toHaveText([
    "Last time 2 Jan · Ad hoc Session: 150×3 @9 · 127.5×5 @8 · 127.5×5 @8 · 127.5×4 @8.5",
    "Best 150 × 1+ · ≈e1RM 172",
  ]);
  await expect(history(page, "Lat Pulldown")).toHaveText([
    "Last time 2 Jan · Ad hoc Session: 60×14 @9 +5,4,4",
    "Best 60 × 12+",
  ]);
  await expect(box(page, "Deadlift", "Set 1: empty")).toBeVisible();
  await expect(history(page, "Deadlift")).toHaveCount(0);
});

test("Same as last fills the draft from the Set at the same position in Last Time", async ({ page, fixture }) => {
  await openToday(page, await fixture("logging-with-history"));

  await box(page, "Squat", "Set 2, Backoff: empty").click();
  await expect(sheet(page).getByText("Best 150 × 1+ · ≈e1RM 172")).toBeVisible();
  await sameAsLast(page).click();
  await expectShown(page, "kg", "127.5");
  await expectShown(page, "Reps", "5");
  await expectShown(page, "RPE", "8");
  await sheet(page).getByRole("button", { name: "Save", exact: true }).click();
  await expect(box(page, "Squat", "Set 2, Backoff: 127.5 kg × 5 @8")).toBeVisible();

  await box(page, "Lat Pulldown", "Set 1, Myo-rep: empty").click();
  await expect(sameAsLast(page)).toHaveText("Same as last · 60×14 @9 +5,4,4");
  await sameAsLast(page).click();
  await expectShown(page, "Mini-sets", "+5,4,4");
  await sheet(page).getByRole("button", { name: "Save · next set" }).click();
  await expect(box(page, "Lat Pulldown", "Set 1, Myo-rep: 60 kg × 14 @9 + 5, 4, 4")).toBeVisible();

  await expect(sheet(page).getByRole("heading", { name: "Deadlift · Set 1" })).toBeVisible();
  await expect(sameAsLast(page)).toBeHidden();
  await expect(sheet(page).getByText(/^Best/)).toBeHidden();
});

test("an Exercise's name opens it, and Back returns to the Session", async ({ page, fixture }) => {
  const handle = await fixture("logging-with-history");
  await openToday(page, handle);

  await section(page, "Squat").getByRole("link", { name: "Squat" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Squat" })).toBeVisible();
  await page.getByRole("link", { name: "Back", exact: true }).click();

  await expect(page).toHaveURL(sessionPath(handle));
  await expect(box(page, "Squat", "Set 1: empty")).toBeVisible();
});

test("Last Time and Best on the Session page and in the sheet", { tag: "@visual" }, async ({ page, fixture }) => {
  await openToday(page, await fixture("logging-with-history", { user: "lin" }));
  await fontsLoaded(page);
  await expect.soft(page).toHaveScreenshot("logging-with-history.png", { fullPage: true });

  await box(page, "Squat", "Set 2, Backoff: empty").click();
  await expect(sameAsLast(page)).toBeVisible();
  await expect.soft(page).toHaveScreenshot("same-as-last-sheet.png");
});
