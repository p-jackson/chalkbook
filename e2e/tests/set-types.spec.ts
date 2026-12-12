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

function key(page: Page, name: string) {
  return sheet(page).getByRole("group", { name: "Keypad" }).getByRole("button", { name, exact: true });
}

function value(page: Page, name: string) {
  return sheet(page)
    .getByRole("group", { name: "What was done" })
    .getByRole("button", { name: new RegExp(`^${name}`) });
}

function box(page: Page, exercise: string, label: string) {
  return page
    .getByRole("main")
    .locator("section")
    .filter({ has: page.getByRole("heading", { level: 2, name: exercise }) })
    .getByRole("button", { name: label, exact: true });
}

function rpe(page: Page, name: string) {
  return sheet(page).getByRole("group", { name: "RPE" }).getByRole("button", { name, exact: true });
}

function save(page: Page) {
  return sheet(page).getByRole("button", { name: "Save", exact: true });
}

async function type(page: Page, keys: string[]): Promise<void> {
  for (const name of keys) {
    await key(page, name).click();
  }
}

async function expectShown(page: Page, name: string, shown: string): Promise<void> {
  await expect
    .poll(async () => (await value(page, name).innerText()).replace(/\s+/g, " ").trim())
    .toBe(`${name} ${shown}`);
}

async function openToday(page: Page, handle: Handle): Promise<void> {
  await logIn(page, handle);
  await page.goto(sessionPath(handle));
  await expect(box(page, "Squat", "Set 1: 150 kg × 3 @9")).toBeVisible();
}

test("a Backoff's suggested Load fills the Load, and follows its reference", async ({ page, fixture }) => {
  await openToday(page, await fixture("set-types-session"));
  await expect(box(page, "Squat", "Set 1: 150 kg × 3 @9")).toContainText("@9 ≈172");

  await box(page, "Squat", "Set 2, Backoff: empty").click();
  const hint = sheet(page).getByRole("button", { name: "Suggested 146.25 kg (85% of ≈172) · Use" });
  await hint.click();
  await expectShown(page, "kg", "146.25");
  await type(page, ["Next", "5"]);
  await save(page).click();
  await expect(box(page, "Squat", "Set 2, Backoff: 146.25 kg × 5")).toBeVisible();

  await box(page, "Squat", "Set 1: 150 kg × 3 @9").click();
  await expect(sheet(page).getByText("e1RM ≈172")).toBeVisible();
  await type(page, ["1", "4", "0"]);
  await expect(sheet(page).getByText("e1RM ≈172")).toBeHidden();
  await save(page).click();
  await expect(box(page, "Squat", "Set 1: 140 kg × 3 @9")).toContainText("≈161");
  await box(page, "Squat", "Set 3, Backoff: empty").click();
  await expect(sheet(page).getByRole("button", { name: "Suggested 136.25 kg (85% of ≈161) · Use" })).toBeVisible();

  await sheet(page).getByRole("button", { name: "Close" }).click();
  await box(page, "Squat", "Set 1: 140 kg × 3 @9").click();
  await value(page, "RPE").click();
  await rpe(page, "9").click();
  await save(page).click();
  await expect(box(page, "Squat", "Set 1: 140 kg × 3")).toBeVisible();
  await box(page, "Squat", "Set 3, Backoff: empty").click();
  await expect(sheet(page).getByRole("button", { name: /^Suggested/ })).toBeHidden();
});

test("a Myo-rep Set takes kg, Activation, RPE, then Mini-sets one after another", async ({ page, fixture }) => {
  await openToday(page, await fixture("set-types-session"));

  await box(page, "Lat Pulldown", "Set 1, Myo-rep: empty").click();
  await type(page, ["6", "0", "Next", "1", "4", "Next"]);
  await rpe(page, "9").click();
  await expect(value(page, "Mini-sets")).toHaveAttribute("aria-pressed", "true");
  await type(page, ["5", "Add mini-set", "4", "Add mini-set", "3"]);
  await expectShown(page, "Mini-sets", "+5,4,3");
  await type(page, ["Delete", "Delete"]);
  await expectShown(page, "Mini-sets", "+5");
  await type(page, ["4", "Add mini-set"]);
  await expect(key(page, "Add mini-set")).toBeDisabled();
  await type(page, ["4"]);
  await save(page).click();

  const saved = box(page, "Lat Pulldown", "Set 1, Myo-rep: 60 kg × 14 @9 + 5, 4, 4");
  await expect(saved).toBeVisible();
  await expect(saved).toContainText("@9 +5,4,4");
});

test("a To Failure Set takes kg, full reps and Partials, with no RPE", async ({ page, fixture }) => {
  await openToday(page, await fixture("set-types-session"));

  await box(page, "Leg Curl", "Set 1, To Failure: empty").click();
  await expect(value(page, "RPE")).toBeHidden();
  await type(page, ["4", "0", "Next", "8", "Next"]);
  await expect(value(page, "Partials")).toHaveAttribute("aria-pressed", "true");
  await expect(key(page, "Next")).toBeDisabled();
  await type(page, ["3"]);
  await expectShown(page, "Full reps", "8");
  await expectShown(page, "Partials", "3");
  await save(page).click();

  const saved = box(page, "Leg Curl", "Set 1, To Failure: 40 kg × 8 + 3 partial reps");
  await expect(saved).toContainText("+3p ≈51");
});

test("changing a Set's type keeps what was typed and drops what the type lacks", async ({ page, fixture }) => {
  await openToday(page, await fixture("set-types-session"));

  await box(page, "Leg Curl", "Set 2, To Failure: empty").click();
  await type(page, ["4", "0", "Next", "1", "2", "Next", "2"]);
  await sheet(page).getByRole("combobox", { name: "Set type" }).selectOption("Myo-rep");

  await expectShown(page, "kg", "40");
  await expectShown(page, "Activation", "12");
  await expect(value(page, "Partials")).toBeHidden();
  await expect(value(page, "Mini-sets")).toBeVisible();
  await expect(box(page, "Leg Curl", "Set 2, Myo-rep: empty")).toBeVisible();

  await sheet(page).getByRole("combobox", { name: "Set type" }).selectOption("Backoff");
  await expect(sheet(page).getByRole("button", { name: /^Suggested/ })).toBeHidden();
  await save(page).click();
  await expect(box(page, "Leg Curl", "Set 2, Backoff: 40 kg × 12")).toBeVisible();
});

test("the sheet for each Set Type", { tag: "@visual" }, async ({ page, fixture }) => {
  await openToday(page, await fixture("set-types-session", { user: "mo" }));
  await fontsLoaded(page);
  await expect.soft(page).toHaveScreenshot("set-types-session.png", { fullPage: true });

  await box(page, "Squat", "Set 2, Backoff: empty").click();
  await expect.soft(page).toHaveScreenshot("backoff-sheet.png");
  await sheet(page).getByRole("button", { name: "Close" }).click();

  await box(page, "Lat Pulldown", "Set 1, Myo-rep: empty").click();
  await type(page, ["6", "0", "Next", "1", "4", "Next"]);
  await rpe(page, "9").click();
  await type(page, ["5", "Add mini-set", "4"]);
  await expect.soft(page).toHaveScreenshot("myo-rep-sheet.png");
  await sheet(page).getByRole("button", { name: "Close" }).click();

  await box(page, "Leg Curl", "Set 1, To Failure: empty").click();
  await type(page, ["4", "0", "Next", "8", "Next", "3"]);
  await expect.soft(page).toHaveScreenshot("to-failure-sheet.png");
});
