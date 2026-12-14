import type { Page } from "@playwright/test";

import { type Handle, expect, fontsLoaded, logIn, test } from "../fixtures.ts";

const NOT_ENOUGH = "Not enough Sessions in this range yet";

function exercisePath(handle: Handle, name: string): string {
  const id = handle.exercises?.[name];
  if (id === undefined) {
    throw new Error(`the fixture has no ${name} Exercise`);
  }
  return `/exercises/${String(id)}`;
}

function chart(page: Page, title: string) {
  return page.getByRole("main").locator("figure").filter({ hasText: title });
}

function recentSessions(page: Page) {
  return page
    .getByRole("main")
    .locator("section")
    .filter({ has: page.getByRole("heading", { level: 2, name: "Recent Sessions" }) })
    .getByRole("listitem");
}

function ranges(page: Page) {
  return page.getByRole("navigation", { name: "Range" });
}

test("Progress lists when each Exercise was last done and its Best, and opens its history", async ({
  page,
  fixture,
}) => {
  await logIn(page, await fixture("exercise-history"));
  await page.goto("/progress");

  const main = page.getByRole("main");
  await expect(main.getByRole("link", { name: /^Squat/ })).toHaveText(/Last done 1 Jan, Best ≈e1RM 192/);
  await expect(main.getByRole("link", { name: /^Dip/ })).toHaveText(/Last done 1 Jan, Best 12 reps/);
  await expect(main.getByRole("link", { name: "Bench Press" })).toHaveText("Bench Press");

  await main.getByRole("link", { name: /^Squat/ }).click();

  await expect(page.getByRole("heading", { level: 1, name: "Squat" })).toBeVisible();
  await expect(ranges(page).getByRole("link", { name: "12 wk" })).toHaveAttribute("aria-current", "page");
  await expect(chart(page, "Best ≈e1RM").getByText("≈192", { exact: true })).toBeVisible();
  await expect(chart(page, "Volume Load (kg)").getByText("1,945", { exact: true })).toBeVisible();
  await expect(recentSessions(page)).toHaveCount(10);
  await expect(recentSessions(page).first()).toHaveText(/1 Jan · Ad hoc Session\s*165×3 @8.5, 145×5 @8, 145×5 @8/);
});

test("a value that isn't labelled shows when its point is focused", async ({ page, fixture }) => {
  const handle = await fixture("exercise-history");
  await logIn(page, handle);
  await page.goto(exercisePath(handle, "Squat"));

  const first = chart(page, "Best ≈e1RM").locator("g[tabindex='0']").first();
  const label = first.locator("text");
  await expect(first.locator("title")).toHaveText("23 Oct 2025 · Ad hoc Session: ≈e1RM 163");
  await expect(label).toHaveCSS("opacity", "0");

  await first.focus();

  await expect(label).toHaveCSS("opacity", "1");
  await expect(label).toHaveText("≈163");
});

test("too few Sessions in range says so, and a longer range charts them", async ({ page, fixture }) => {
  const handle = await fixture("exercise-history");
  await logIn(page, handle);
  await page.goto(exercisePath(handle, "Deadlift"));

  await expect(page.getByRole("main").getByText(NOT_ENOUGH)).toHaveCount(2);
  await expect(recentSessions(page)).toHaveCount(2);

  await ranges(page).getByRole("link", { name: "6 mo" }).click();

  await expect(page).toHaveURL(`${exercisePath(handle, "Deadlift")}?range=6m`);
  await expect(ranges(page).getByRole("link", { name: "6 mo" })).toHaveAttribute("aria-current", "page");
  await expect(page.getByRole("main").getByText(NOT_ENOUGH)).toHaveCount(0);
  await expect(chart(page, "Best ≈e1RM").getByText("≈209", { exact: true })).toBeVisible();
  await expect(chart(page, "Volume Load (kg)").getByText("510", { exact: true })).toBeVisible();
});

test("an Exercise without a Load charts the most reps and no Volume Load", async ({ page, fixture }) => {
  const handle = await fixture("exercise-history");
  await logIn(page, handle);
  await page.goto(exercisePath(handle, "Dip"));

  await expect(page.getByRole("main").locator("figcaption")).toHaveText(["Most reps"]);
  await expect(chart(page, "Most reps").getByText("12", { exact: true })).toBeVisible();
});

test("an Exercise's history", { tag: "@visual" }, async ({ page, fixture }) => {
  const handle = await fixture("exercise-history", { user: "lin" });
  await logIn(page, handle);

  for (const [name, path] of [
    ["squat", exercisePath(handle, "Squat")],
    ["dip", exercisePath(handle, "Dip")],
    ["deadlift-not-enough", exercisePath(handle, "Deadlift")],
    ["deadlift-6-months", `${exercisePath(handle, "Deadlift")}?range=6m`],
  ] as const) {
    await page.goto(path);
    await fontsLoaded(page);
    await expect.soft(page).toHaveScreenshot(`exercise-history-${name}.png`, { fullPage: true });
  }

  await page.goto("/progress");
  await fontsLoaded(page);
  await expect.soft(page).toHaveScreenshot("progress-with-history.png", { fullPage: true });
});
