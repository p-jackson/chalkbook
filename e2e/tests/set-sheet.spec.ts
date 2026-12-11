import type { Page } from "@playwright/test";

import { expect, test } from "../fixtures.ts";

function key(page: Page, name: string) {
  return page.getByRole("group", { name: "Keypad" }).getByRole("button", { name, exact: true });
}

function value(page: Page, name: string) {
  return page.getByRole("group", { name: "What was done" }).getByRole("button", { name: new RegExp(`^${name}`) });
}

async function expectShown(page: Page, name: string, shown: string): Promise<void> {
  await expect
    .poll(async () => (await value(page, name).innerText()).replace(/\s+/g, " "))
    .toBe(`${name} ${shown}`);
}

async function type(page: Page, keys: string[]): Promise<void> {
  for (const name of keys) {
    await key(page, name).click();
  }
}

test.beforeEach(async ({ page }) => {
  await page.goto("/_playground/set-sheet/empty");
  await expect(page.getByRole("dialog", { name: "Squat · Set 2" })).toBeVisible();
});

test("the keypad types a Load with up to two decimals, then reps", async ({ page }) => {
  await type(page, ["1", "0", "2", "Point", "5", "0", "5"]);
  await expectShown(page, "kg", "102.50");

  await key(page, "Delete").click();
  await expectShown(page, "kg", "102.5");
  await key(page, "Delete").click();
  await expectShown(page, "kg", "102.");
  await key(page, "Delete").click();
  await expectShown(page, "kg", "102");

  await key(page, "Next").click();
  await expect(value(page, "Reps")).toHaveAttribute("aria-pressed", "true");
  await expect(key(page, "Point")).toBeDisabled();
  await type(page, ["1", "2"]);
  await expectShown(page, "Reps", "12");
  await key(page, "Delete").click();
  await expectShown(page, "Reps", "1");
});

test("± steps the Load by the Load Step and reps by one, and the next digit starts over", async ({
  page,
}) => {
  await expect(value(page, "kg")).toHaveAttribute("aria-pressed", "true");
  await type(page, ["1", "0", "0", "More", "More"]);
  await expectShown(page, "kg", "102.5");
  await key(page, "Less").click();
  await expectShown(page, "kg", "101.25");
  await type(page, ["9", "0"]);
  await expectShown(page, "kg", "90");

  await value(page, "Reps").click();
  await type(page, ["Less"]);
  await expectShown(page, "Reps", "0");
  await type(page, ["More", "More"]);
  await expectShown(page, "Reps", "2");
});

test("RPE is picked from a grid, and picking it again clears it", async ({ page }) => {
  await value(page, "RPE").click();
  await expect(page.getByRole("group", { name: "Keypad" })).toBeHidden();
  const grid = page.getByRole("group", { name: "RPE" });
  await expect(grid.getByRole("button")).toHaveText(["6", "6.5", "7", "7.5", "8", "8.5", "9", "9.5", "10"]);

  await grid.getByRole("button", { name: "8.5" }).click();
  await expectShown(page, "RPE", "8.5");
  await grid.getByRole("button", { name: "8.5" }).click();
  await expectShown(page, "RPE", "–");
});

test("Close hides the sheet", async ({ page }) => {
  await page.getByRole("button", { name: "Close" }).click();
  await expect(page.getByRole("dialog")).toBeHidden();
});
