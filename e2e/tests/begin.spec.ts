import { randomUUID } from "node:crypto";

import type { Page } from "@playwright/test";

import { type Handle, expect, fontsLoaded, logIn, test } from "../fixtures.ts";

const DAY_1 = "Powerlifting Day 1";
const DAY_2 = "Powerlifting Day 2";

function workoutPath(handle: Handle, name: string): string {
  const id = handle.workouts?.[name];
  if (id === undefined) {
    throw new Error(`the fixture has no ${name} Workout`);
  }
  return `/workouts/${String(id)}`;
}

function main(page: Page) {
  return page.getByRole("main");
}

function row(page: Page, label: string) {
  return main(page).getByRole("link", { name: new RegExp(`^${label}`) });
}

function button(page: Page, name: string) {
  return page.getByRole("button", { name, exact: true });
}

function nextUp(page: Page, workout: string) {
  return page.getByRole("region", { name: workout });
}

function sheet(page: Page) {
  return page.getByRole("dialog");
}

function key(page: Page, name: string) {
  return sheet(page).getByRole("group", { name: "Keypad" }).getByRole("button", { name, exact: true });
}

function box(page: Page, exercise: string, label: string) {
  return main(page)
    .locator("section")
    .filter({ has: page.getByRole("heading", { level: 2, name: exercise }) })
    .getByRole("button", { name: label, exact: true });
}

async function type(page: Page, keys: string[]): Promise<void> {
  for (const name of keys) {
    await key(page, name).click();
  }
}

async function fill(page: Page, exercise: string, label: string, keys: string[], rpe?: string): Promise<void> {
  await box(page, exercise, label).click();
  await expect(sheet(page).getByRole("heading", { name: new RegExp(`^${exercise} · `) })).toBeVisible();
  await type(page, keys);
  if (rpe !== undefined) {
    await sheet(page).getByRole("group", { name: "RPE" }).getByRole("button", { name: rpe, exact: true }).click();
  }
  await sheet(page).getByRole("button", { name: "Save", exact: true }).click();
  await expect(sheet(page)).toBeHidden();
}

async function signUp(page: Page, invite: string): Promise<void> {
  await page.goto("/signup");
  await page.getByLabel("Invite code").fill(invite);
  await page.getByLabel("Email").fill(`new-${randomUUID()}@example.test`);
  await page.getByLabel("Password", { exact: true }).fill("a long password");
  await button(page, "Sign up").click();
  await expect(page).toHaveURL("/");
}

async function planExercise(page: Page, name: string, setTypes: string[]): Promise<void> {
  await row(page, "Add exercise").click();
  await page.getByRole("searchbox").fill(name);
  await page.getByRole("searchbox").press("Enter");
  await button(page, name).click();
  await expect(page.getByRole("heading", { level: 1, name })).toBeVisible();
  for (const [index, setType] of setTypes.entries()) {
    const number = String(index + 1);
    if (index > 0) {
      await button(page, "Add set").click();
    }
    if (setType !== "Straight") {
      await row(page, `Set ${number} `).click();
      await button(page, setType).click();
      await expect(button(page, setType)).toHaveAttribute("aria-pressed", "true");
      await page.getByRole("link", { name: `Back to ${name}` }).click();
    }
  }
  await page.getByRole("link", { name: "Back to Full Body" }).click();
}

test("from sign-up to a second Session: build a Workout, Begin, log every Set Type, Finish, then Last Time", async ({
  page,
  fixture,
}) => {
  const { invites } = await fixture("invites");
  await signUp(page, invites?.unused ?? "");

  await page.getByRole("navigation", { name: "Tabs" }).getByRole("link", { name: /^Workouts/ }).click();
  await row(page, "New Workout").click();
  await page.getByLabel("Name").fill("Full Body");
  await button(page, "Add Workout").click();
  await expect(page.getByRole("heading", { level: 1, name: "Full Body" })).toBeVisible();
  await row(page, "Next Workout").click();
  await button(page, "This Workout (repeats)").click();
  await planExercise(page, "Squat", ["Straight", "Backoff"]);
  await planExercise(page, "Lat Pulldown", ["Myo-rep"]);
  await planExercise(page, "Leg Curl", ["To Failure"]);

  await button(page, "Begin").click();
  await expect(page.getByRole("heading", { level: 1, name: "Full Body" })).toBeVisible();
  await expect(page.getByText("Not started · 0/4 sets")).toBeVisible();
  await button(page, "Start").click();
  await expect(page.getByText("Started 22:00 · 0/4 sets")).toBeVisible();

  await fill(page, "Squat", "Set 1: empty", ["1", "0", "0", "Next", "5", "Next"], "8");
  await fill(page, "Squat", "Set 2, Backoff: empty", ["9", "0", "Next", "5"]);
  await button(page, "Add a set of Squat").click();
  await fill(page, "Squat", "Set 3, Backoff: empty", ["9", "0", "Next", "5"]);
  await box(page, "Lat Pulldown", "Set 1, Myo-rep: empty").click();
  await type(page, ["6", "0", "Next", "1", "4", "Next"]);
  await sheet(page).getByRole("group", { name: "RPE" }).getByRole("button", { name: "9", exact: true }).click();
  await type(page, ["5", "Add mini-set", "4"]);
  await sheet(page).getByRole("button", { name: "Save", exact: true }).click();
  await fill(page, "Leg Curl", "Set 1, To Failure: empty", ["4", "0", "Next", "8", "Next", "3"]);
  await expect(box(page, "Lat Pulldown", "Set 1, Myo-rep: 60 kg × 14 @9 + 5, 4")).toBeVisible();
  await expect(box(page, "Leg Curl", "Set 1, To Failure: 40 kg × 8 + 3 partial reps")).toBeVisible();
  await button(page, "Finish Session").click();
  await expect(page.getByText(/^Finished .* 5 sets$/)).toBeVisible();

  await page.getByRole("navigation", { name: "Tabs" }).getByRole("link", { name: /^Today/ }).click();
  await expect(nextUp(page, "Full Body")).toContainText("After Full Body");
  await nextUp(page, "Full Body").getByRole("button", { name: "Begin" }).click();

  await expect(page.getByText("Not started · 0/5 sets")).toBeVisible();
  await expect(box(page, "Squat", "Set 3, Extra, Backoff: empty")).toBeVisible();
  await expect(main(page).locator("section").filter({ has: page.getByRole("heading", { name: "Squat" }) })).toContainText(
    "Full Body: 100×5 @8 · 90×5 · 90×5",
  );
  await expect(main(page).locator("section").filter({ has: page.getByRole("heading", { name: "Leg Curl" }) })).toContainText(
    "Full Body: 40×8 +3p",
  );
});

test("Today suggests the Workout after the last one, and nothing after an ad hoc Session", async ({ page, fixture }) => {
  await logIn(page, await fixture("next-up"));

  const card = nextUp(page, DAY_2);
  await expect(card).toContainText("Next up");
  await expect(card).toContainText(`After ${DAY_1}`);
  await expect(card.getByRole("term")).toHaveText(["Deadlift", "Leg Curl"]);
  await expect(main(page).getByRole("heading", { level: 2, name: "Or begin" })).toBeVisible();
  await expect(button(page, "Arms")).toBeVisible();
  await expect(button(page, DAY_1)).toBeVisible();
  await card.getByRole("button", { name: "Begin" }).click();
  await expect(page.getByRole("heading", { level: 1, name: DAY_2 })).toBeVisible();
  await expect(page.getByText("Not started · 0/5 sets")).toBeVisible();

  await page.context().clearCookies();
  await logIn(page, await fixture("after-ad-hoc"));

  await expect(page.getByText("Your last Session was ad hoc, so nothing is next up.")).toBeVisible();
  await expect(page.getByRole("region")).toHaveCount(0);
  await expect(main(page).getByRole("heading", { level: 2, name: "Begin a Workout" })).toBeVisible();
  await button(page, "Arms").click();
  await expect(page.getByRole("heading", { level: 1, name: "Arms" })).toBeVisible();
});

test("Begin is disabled on a Workout's page while a Session is unfinished", async ({ page, fixture }) => {
  const handle = await fixture("next-up");
  await logIn(page, handle);
  await page.goto(workoutPath(handle, DAY_1));
  await expect(button(page, "Begin")).toBeEnabled();

  await page.goto("/");
  await button(page, "Arms").click();
  await expect(page.getByRole("heading", { level: 1, name: "Arms" })).toBeVisible();
  await page.goto(workoutPath(handle, DAY_1));

  await expect(button(page, "Begin")).toBeDisabled();
  await expect(page.getByText("Finish your unfinished Session first: only one can be unfinished.")).toBeVisible();
});

test("a followed Workout is archived, naming the Workouts it followed, and can be unarchived", async ({
  page,
  fixture,
}) => {
  const handle = await fixture("next-up");
  const day1 = workoutPath(handle, DAY_1);
  await logIn(page, handle);
  await page.goto(day1);
  await expect(row(page, "Delete Workout")).toHaveCount(0);

  await row(page, "Archive Workout").click();
  await expect(page.getByRole("heading", { level: 1, name: "Archive Workout?" })).toBeVisible();
  await expect(page.getByText(`It will no longer be the next Workout after “${DAY_2}”.`)).toBeVisible();
  await button(page, "Archive Workout").click();

  await expect(page).toHaveURL("/workouts");
  await expect(main(page).getByRole("heading", { level: 2, name: "Archived" })).toBeVisible();
  await expect(row(page, `${DAY_2}$`)).toBeVisible();
  await row(page, DAY_1).click();
  await expect(page.getByText(`“${DAY_1}” is archived`)).toBeVisible();
  await expect(button(page, "Begin")).toHaveCount(0);
  await page.goto("/");
  await expect(button(page, DAY_1)).toHaveCount(0);

  await page.goto(day1);
  await button(page, "Unarchive").click();
  await expect(button(page, "Begin")).toBeEnabled();
  await page.goto("/workouts");
  await expect(main(page).getByRole("heading", { level: 2, name: "Archived" })).toHaveCount(0);
});

test("Today's Next up, a begun Session's Extra Set, and archiving", { tag: "@visual" }, async ({ page, fixture }) => {
  const handle = await fixture("next-up", { user: "nia" });
  const day1 = workoutPath(handle, DAY_1);
  await logIn(page, handle);
  const screenshot = async (name: string, options?: { fullPage: boolean }) => {
    await fontsLoaded(page);
    await expect.soft(page).toHaveScreenshot(`${name}.png`, options);
  };

  await screenshot("today-next-up", { fullPage: true });
  await page.goto(`${day1}/archive`);
  await screenshot("archive-workout");
  await page.goto(day1);
  await screenshot("workout-followed", { fullPage: true });
  await button(page, "Begin").click();
  await expect(box(page, "Squat", "Set 5, Extra, Backoff: empty")).toBeVisible();
  await screenshot("begun-session", { fullPage: true });

  await page.context().clearCookies();
  await logIn(page, await fixture("after-ad-hoc", { user: "noor" }));
  await screenshot("today-after-ad-hoc", { fullPage: true });
  await page.context().clearCookies();
  const archived = await fixture("next-up", { user: "nell" });
  await logIn(page, archived);
  await page.goto(`${workoutPath(archived, DAY_1)}/archive`);
  await button(page, "Archive Workout").click();
  await screenshot("workouts-archived");
  await page.goto(workoutPath(archived, DAY_1));
  await screenshot("archived-workout");
});
