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

function row(page: Page, label: string) {
  return page.getByRole("main").getByRole("link", { name: new RegExp(`^${label}`) });
}

function button(page: Page, name: string) {
  return page.getByRole("button", { name, exact: true });
}

function stepperValue(page: Page, label: string) {
  return page.getByRole("group", { name: label, exact: true }).getByRole("status");
}

async function press(page: Page, name: string, value: { of: string; becomes: string }): Promise<void> {
  await button(page, name).click();
  await expect(stepperValue(page, value.of)).toHaveText(value.becomes);
}

async function openSet(page: Page, workout: string, exercise: string, set: number): Promise<void> {
  await page.goto(workout);
  await row(page, exercise).click();
  await row(page, `Set ${String(set)}`).click();
  await expect(page.getByRole("heading", { level: 1, name: `Set ${String(set)}` })).toBeVisible();
}

async function exerciseOrder(page: Page): Promise<string[]> {
  const labels = await page
    .getByRole("button", { name: /^Remove / })
    .evaluateAll((buttons) => buttons.map((found) => found.getAttribute("aria-label") ?? ""));
  return labels.map((label) => label.replace("Remove ", ""));
}

test("building a Workout from nothing", async ({ page, fixture }) => {
  await logIn(page, await fixture("user"));
  await page.goto("/workouts");
  await expect(page.getByRole("heading", { name: "No Workouts yet" })).toBeVisible();

  await page.getByRole("link", { name: "New Workout" }).click();
  await page.getByLabel("Name").fill("Leg Day");
  await button(page, "Add Workout").click();
  await expect(page.getByRole("heading", { level: 1, name: "Leg Day" })).toBeVisible();

  await page.getByRole("link", { name: "Add exercise" }).click();
  await expect(page.getByText("No Exercises to show.")).toBeVisible();
  await page.getByRole("searchbox").fill("Squat");
  await page.getByRole("searchbox").press("Enter");
  await button(page, "Create “Squat”").click();

  await expect(page.getByRole("heading", { level: 1, name: "Squat" })).toBeVisible();
  await row(page, "Set 1 Straight any reps").click();
  await press(page, "Increase From", { of: "From", becomes: "5" });
  await press(page, "Increase To", { of: "To", becomes: "5" });
  await press(page, "Increase To", { of: "To", becomes: "6" });
  await button(page, "8.5").click();
  await expect(button(page, "8.5")).toHaveAttribute("aria-pressed", "true");
  await page.getByRole("link", { name: "Back to Squat" }).click();
  await button(page, "Add set").click();
  await expect(row(page, "Set 2 Straight 5–6 @8.5")).toBeVisible();
  await page.getByRole("link", { name: "Back to Leg Day" }).click();

  await expect(row(page, "Squat 2 × 5–6 @8.5")).toBeVisible();
  await page.getByRole("link", { name: "Back to Workouts" }).click();
  await expect(page).toHaveURL("/workouts");
  await expect(row(page, "Leg Day")).toBeVisible();
});

test("every Set Type's targets can be entered and show in the overview", async ({ page, fixture }) => {
  const handle = await fixture("workouts");
  const arms = workoutPath(handle, "Arms");
  await logIn(page, handle);
  await openSet(page, arms, "Dumbbell Curl", 2);

  await button(page, "Backoff").click();
  await expect(page.getByText("Worked out from Set 1 (Straight).")).toBeVisible();
  await press(page, "Increase Percent of e1RM", { of: "Percent of e1RM", becomes: "85%" });
  await press(page, "Decrease Percent of e1RM", { of: "Percent of e1RM", becomes: "84%" });
  await page.goto(arms);
  await expect(row(page, "Dumbbell Curl 8–12 @8, Backoff 8–12 @8 · 84%")).toBeVisible();

  await openSet(page, arms, "Dumbbell Curl", 2);
  await button(page, "Myo-rep").click();
  await expect(page.getByRole("heading", { name: "Activation reps" })).toBeVisible();
  await press(page, "Increase Reps each", { of: "Reps each", becomes: "5" });
  await press(page, "Increase How many", { of: "How many", becomes: "3" });
  await page.getByRole("group", { name: "Activation RPE" }).getByRole("button", { name: "None" }).click();
  await expect(button(page, "None")).toHaveAttribute("aria-pressed", "true");
  await page.goto(arms);
  await expect(row(page, "Dumbbell Curl 8–12 @8, Myo-rep 8–12 \\+ 3 × 5")).toBeVisible();

  await openSet(page, arms, "Dumbbell Curl", 2);
  await button(page, "To Failure").click();
  await expect(page.getByText("A To Failure Set is always RPE 10.")).toBeVisible();
  await expect(page.getByRole("group", { name: "RPE" })).toHaveCount(0);
  await press(page, "Clear To", { of: "To", becomes: "–" });
  await page.goto(arms);
  await expect(row(page, "Dumbbell Curl 8–12 @8, To Failure 8")).toBeVisible();
});

test("a rep range with From above To is refused", async ({ page, fixture }) => {
  const handle = await fixture("workouts");
  await logIn(page, handle);
  await openSet(page, workoutPath(handle, DAY_1), "Squat", 1);
  await press(page, "Increase From", { of: "From", becomes: "2" });
  await press(page, "Increase From", { of: "From", becomes: "3" });

  await button(page, "Increase From").click();

  await expect(page.getByRole("alert")).toHaveText("From can’t be more than To");
  await expect(stepperValue(page, "From")).toHaveText("3");
  await button(page, "Decrease To").click();
  await expect(page.getByRole("alert")).toHaveText("From can’t be more than To");
  await press(page, "Increase To", { of: "To", becomes: "4" });
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("every target is reachable without scrolling, so repeated presses stay put", async ({ page, fixture }) => {
  const handle = await fixture("workouts");
  await logIn(page, handle);

  for (const { exercise, set, name } of [
    { exercise: "Squat", set: 2, name: "Increase Percent of e1RM" },
    { exercise: "Lat Pulldown", set: 1, name: "Increase How many" },
  ]) {
    await openSet(page, workoutPath(handle, DAY_1), exercise, set);
    const target = await button(page, name).boundingBox();
    const tabs = await page.getByRole("navigation", { name: "Tabs" }).boundingBox();

    expect((target?.y ?? Infinity) + (target?.height ?? 0)).toBeLessThan(tabs?.y ?? 0);
  }
});

test("duplicating a set opens the copy, and deleting it goes back", async ({ page, fixture }) => {
  const handle = await fixture("workouts");
  const day1 = workoutPath(handle, DAY_1);
  await logIn(page, handle);
  await openSet(page, day1, "Squat", 1);

  await button(page, "Duplicate set").click();
  await expect(page.getByRole("heading", { level: 1, name: "Set 2" })).toBeVisible();
  await expect(stepperValue(page, "To")).toHaveText("3");

  await button(page, "Delete set").click();
  await expect(page.getByRole("heading", { level: 1, name: "Squat" })).toBeVisible();
  await expect(row(page, "Set \\d")).toHaveCount(4);
});

const REFUSED_NAMES = [
  { reason: "a duplicate", name: "aRMS", error: "You already have a Workout called “Arms”" },
  { reason: "a blank", name: "   ", error: "Enter a name" },
  { reason: "an overlong", name: "x".repeat(101), error: "Name must be at most 100 characters" },
];

for (const { reason, name, error } of REFUSED_NAMES) {
  test(`${reason} Workout name is refused`, async ({ page, fixture }) => {
    const handle = await fixture("workouts");
    await logIn(page, handle);

    for (const { path, submit } of [
      { path: "/workouts/new", submit: "Add Workout" },
      { path: `${workoutPath(handle, DAY_1)}/name`, submit: "Save" },
    ]) {
      await page.goto(path);
      await page.getByLabel("Name").fill(name);
      await button(page, submit).click();

      await expect(page.getByLabel("Name")).toHaveAccessibleDescription(error);
      await expect(page.getByLabel("Name")).toHaveValue(name);
    }
  });
}

test("renaming a Workout", async ({ page, fixture }) => {
  const handle = await fixture("workouts");
  await logIn(page, handle);
  await page.goto(workoutPath(handle, DAY_1));

  await row(page, "Name").click();
  await page.getByLabel("Name").fill("Heavy Day");
  await button(page, "Save").click();

  await expect(page.getByRole("heading", { level: 1, name: "Heavy Day" })).toBeVisible();
});

test("picking the next Workout", async ({ page, fixture }) => {
  const handle = await fixture("workouts");
  await logIn(page, handle);
  await page.goto(workoutPath(handle, DAY_1));

  for (const { choice, value } of [
    { choice: "This Workout (repeats)", value: "Repeats" },
    { choice: "Arms", value: "Arms" },
    { choice: "None", value: "None" },
  ]) {
    await row(page, "Next Workout").click();
    await button(page, choice).click();
    await expect(row(page, `Next Workout ${value}`)).toBeVisible();
  }
});

test("reordering exercises survives a reload", async ({ page, fixture }) => {
  const handle = await fixture("workouts");
  await logIn(page, handle);
  await page.goto(workoutPath(handle, DAY_1));
  await page.getByRole("link", { name: "Edit" }).click();

  await button(page, "Move Squat down").click();
  await expect.poll(() => exerciseOrder(page)).toEqual(["Bench Press", "Squat", "Lat Pulldown"]);
  await button(page, "Move Squat down").click();
  await expect.poll(() => exerciseOrder(page)).toEqual(["Bench Press", "Lat Pulldown", "Squat"]);
  await expect(button(page, "Move Squat down")).toBeDisabled();
  await button(page, "Move Lat Pulldown up").click();
  await expect.poll(() => exerciseOrder(page)).toEqual(["Lat Pulldown", "Bench Press", "Squat"]);

  await page.reload();
  await expect.poll(() => exerciseOrder(page)).toEqual(["Lat Pulldown", "Bench Press", "Squat"]);
  await button(page, "Remove Bench Press").click();
  await expect.poll(() => exerciseOrder(page)).toEqual(["Lat Pulldown", "Squat"]);
  await page.getByRole("link", { name: "Done" }).click();
  await expect(row(page, "Add exercise")).toBeVisible();
  await expect(row(page, "Bench Press")).toHaveCount(0);
});

test("reordering and removing sets", async ({ page, fixture }) => {
  const handle = await fixture("workouts");
  const day1 = workoutPath(handle, DAY_1);
  await logIn(page, handle);
  await page.goto(day1);
  await row(page, "Squat").click();
  await page.getByRole("link", { name: "Edit" }).click();

  await button(page, "Move Set 1 down").click();
  await expect(page.getByRole("listitem").filter({ hasText: "Set 2" })).toContainText("Straight");
  await button(page, "Remove Set 4").click();
  await expect(button(page, "Remove Set 4")).toHaveCount(0);
  await page.getByRole("link", { name: "Done" }).click();

  await page.goto(day1);
  await expect(
    row(page, "Squat Backoff 4–6 @8 · 85%, 1–3 @8, Backoff 4–6 @8 · 85%"),
  ).toBeVisible();
});

test("swapping an exercise keeps its sets", async ({ page, fixture }) => {
  const handle = await fixture("workouts");
  const day1 = workoutPath(handle, DAY_1);
  await logIn(page, handle);
  await page.goto(day1);
  await row(page, "Bench Press").click();

  await row(page, "Exercise").click();
  await expect(page.getByText("The Planned Sets stay")).toBeVisible();
  await button(page, "Dip").click();

  await expect(page.getByRole("heading", { level: 1, name: "Dip" })).toBeVisible();
  await page.goto(day1);
  await expect(row(page, "Dip 3 × 3–5 @8")).toBeVisible();
  await expect(row(page, "Bench Press")).toHaveCount(0);
});

test("picking an archived Exercise's name unarchives it", async ({ page, fixture }) => {
  const handle = await fixture("workouts");
  await logIn(page, handle);
  await page.goto(`${workoutPath(handle, DAY_1)}/exercises/new`);

  await page.getByRole("searchbox").fill("good morning");
  await button(page, "Search").click();
  await button(page, "Unarchive “Good Morning”").click();

  await expect(page.getByRole("heading", { level: 1, name: "Good Morning" })).toBeVisible();
});

test("removing an Exercise a Workout plans archives it", async ({ page, fixture }) => {
  const handle = await fixture("workouts");
  await logIn(page, handle);
  await page.goto(`/exercises/${String(handle.exercises?.Squat)}`);

  await button(page, "Remove Exercise").click();

  await expect(page).toHaveURL("/progress");
  await expect(page.getByRole("heading", { name: "Archived" })).toBeVisible();
  await row(page, "Squat").click();
  await expect(button(page, "Unarchive")).toBeVisible();
  await page.goto(workoutPath(handle, DAY_1));
  await expect(row(page, "Squat")).toBeVisible();
});

test("deleting a Workout asks first", async ({ page, fixture }) => {
  const handle = await fixture("workouts");
  await logIn(page, handle);
  await page.goto(workoutPath(handle, DAY_1));

  await row(page, "Delete Workout").click();
  await expect(page.getByText(`It will no longer be the next Workout after “${DAY_2}”.`)).toBeVisible();
  await page.getByRole("link", { name: `Back to ${DAY_1}` }).click();
  await row(page, "Delete Workout").click();
  await button(page, "Delete Workout").click();

  await expect(page).toHaveURL("/workouts");
  await expect(row(page, DAY_2)).toBeVisible();
  await expect(row(page, DAY_1)).toHaveCount(0);
});

test("another user's Workout URLs are 404s", async ({ page, fixture }) => {
  const theirs = await fixture("workouts");
  const day1 = workoutPath(theirs, DAY_1);
  await logIn(page, theirs);
  await page.goto(day1);
  await row(page, "Squat").click();
  await expect(page.getByRole("heading", { level: 1, name: "Squat" })).toBeVisible();
  const exercise = new URL(page.url()).pathname;
  await row(page, "Set 1").click();
  await expect(page.getByRole("heading", { level: 1, name: "Set 1" })).toBeVisible();
  const set = new URL(page.url()).pathname;
  await page.context().clearCookies();
  await logIn(page, await fixture("user"));

  for (const path of [
    day1,
    `${day1}/name`,
    `${day1}/next`,
    `${day1}/delete`,
    `${day1}/exercises/new`,
    exercise,
    `${exercise}/swap`,
    set,
  ]) {
    expect((await page.goto(path))?.status(), path).toBe(404);
  }
});

test("the Workout editor's screens", { tag: "@visual" }, async ({ page, fixture }) => {
  const handle = await fixture("workouts", { user: "lee" });
  const day1 = workoutPath(handle, DAY_1);
  await logIn(page, handle);
  const screenshot = async (name: string, options?: { fullPage: boolean }) => {
    await fontsLoaded(page);
    await expect.soft(page).toHaveScreenshot(`${name}.png`, options);
  };

  for (const { path, name } of [
    { path: "/workouts", name: "workouts" },
    { path: "/workouts/new", name: "new-workout" },
    { path: day1, name: "workout" },
    { path: `${day1}?edit=true`, name: "workout-edit" },
    { path: `${day1}/next`, name: "next-workout" },
    { path: `${day1}/delete`, name: "delete-workout" },
    { path: `${day1}/exercises/new?q=curl`, name: "add-exercise" },
  ]) {
    await page.goto(path);
    await screenshot(name);
  }

  await page.goto(day1);
  await row(page, "Squat").click();
  await expect(page.getByRole("heading", { level: 1, name: "Squat" })).toBeVisible();
  await screenshot("planned-exercise");
  await page.goto(`${page.url()}?edit=true`);
  await screenshot("planned-exercise-edit");

  for (const { workout, exercise, set, name } of [
    { workout: DAY_1, exercise: "Squat", set: 1, name: "set-straight" },
    { workout: DAY_1, exercise: "Squat", set: 2, name: "set-backoff" },
    { workout: DAY_1, exercise: "Lat Pulldown", set: 1, name: "set-myo-rep" },
    { workout: DAY_2, exercise: "Leg Curl", set: 1, name: "set-to-failure" },
  ]) {
    await openSet(page, workoutPath(handle, workout), exercise, set);
    await screenshot(name, { fullPage: true });
  }

  await openSet(page, day1, "Bench Press", 1);
  await press(page, "Increase From", { of: "From", becomes: "4" });
  await press(page, "Increase From", { of: "From", becomes: "5" });
  await button(page, "Increase From").click();
  await expect(page.getByRole("alert")).toBeVisible();
  await screenshot("set-range-refused");
});
