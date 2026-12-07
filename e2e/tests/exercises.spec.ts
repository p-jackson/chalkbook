import { randomUUID } from "node:crypto";

import type { Page } from "@playwright/test";

import { type Handle, expect, fontsLoaded, logIn, test } from "../fixtures.ts";

const LOAD_STEP_HINT =
  "Optional. Your usual jump between Loads, such as 1.25 for a barbell lift.";

function exercisePath(handle: Handle, name: string): string {
  const id = handle.exercises?.[name];
  if (id === undefined) {
    throw new Error(`the fixture has no ${name} Exercise`);
  }
  return `/exercises/${String(id)}`;
}

async function addExercise(page: Page, name: string, loadStep = ""): Promise<void> {
  await page.goto("/exercises/new");
  await page.getByLabel("Name").fill(name);
  await page.getByLabel("Load Step (kg)").fill(loadStep);
  await page.getByRole("button", { name: "Add Exercise" }).click();
}

test("a new user sees the starter list on Progress", async ({ page, fixture }) => {
  const { invites } = await fixture("invites");
  await page.goto(`/signup?invite=${invites?.unused ?? ""}`);
  await page.getByLabel("Email").fill(`new-${randomUUID()}@example.test`);
  await page.getByLabel("Password", { exact: true }).fill("a long password");
  await page.getByRole("button", { name: "Sign up" }).click();
  await expect(page).toHaveURL("/");

  await page.getByRole("navigation", { name: "Tabs" }).getByRole("link", { name: "Progress" }).click();

  const main = page.getByRole("main");
  await expect(main.getByRole("listitem")).toHaveCount(1 + 32);
  await main.getByRole("link", { name: "Squat", exact: true }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Squat" })).toBeVisible();
  await expect(page.getByText("No Sessions yet")).toBeVisible();
  await expect(page.getByLabel("Load Step (kg)")).toHaveValue("1.25");
});

test("adding an Exercise from Progress opens it and lists it", async ({ page, fixture }) => {
  await logIn(page, await fixture("user"));
  await page.goto("/progress");
  await page.getByRole("link", { name: "New Exercise" }).click();

  await page.getByLabel("Name").fill("  Paused   Squat ");
  await page.getByLabel("Load Step (kg)").fill("2.50");
  await page.getByRole("button", { name: "Add Exercise" }).click();

  await expect(page.getByRole("heading", { level: 1, name: "Paused Squat" })).toBeVisible();
  await expect(page.getByLabel("Load Step (kg)")).toHaveValue("2.5");
  await page.getByRole("link", { name: "Back to Progress" }).click();
  await expect(page).toHaveURL("/progress");
  await expect(page.getByRole("link", { name: "Paused Squat" })).toBeVisible();
});

test("changing an Exercise's settings", async ({ page, fixture }) => {
  const handle = await fixture("exercises");
  await logIn(page, handle);
  await page.goto(exercisePath(handle, "Squat"));

  await page.getByLabel("Name").fill("Low-Bar Squat");
  await page.getByLabel("Load Step (kg)").fill("");
  await page.getByRole("button", { name: "Save" }).click();

  await expect(page.getByRole("status")).toHaveText("Saved");
  await expect(page.getByRole("heading", { level: 1, name: "Low-Bar Squat" })).toBeVisible();
  await expect(page.getByLabel("Load Step (kg)")).toHaveValue("");
});

const REFUSED_NAMES = [
  { reason: "a duplicate", name: "sQUAT", error: "You already have an Exercise called “Squat”" },
  { reason: "a blank", name: "   ", error: "Enter a name" },
  { reason: "an overlong", name: "x".repeat(101), error: "Name must be at most 100 characters" },
];

for (const { reason, name, error } of REFUSED_NAMES) {
  test(`${reason} name is refused`, async ({ page, fixture }) => {
    const handle = await fixture("exercises");
    await logIn(page, handle);

    await addExercise(page, name);
    await expect(page.getByLabel("Name")).toHaveAccessibleDescription(error);
    await expect(page.getByLabel("Name")).toHaveValue(name);

    await page.goto(exercisePath(handle, "Pull-Up"));
    await page.getByLabel("Name").fill(name);
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByLabel("Name")).toHaveAccessibleDescription(error);
    await expect(page.getByRole("heading", { level: 1, name: "Pull-Up" })).toBeVisible();
  });
}

for (const loadStep of ["0", "1.255", "-2", "heavy"]) {
  test(`a Load Step of ${loadStep} is refused`, async ({ page, fixture }) => {
    await logIn(page, await fixture("user"));

    await addExercise(page, "Squat", loadStep);

    await expect(page.getByLabel("Load Step (kg)")).toHaveAccessibleDescription(
      `${LOAD_STEP_HINT} Enter a number above 0 with at most 2 decimals, or leave it blank`,
    );
    await expect(page.getByLabel("Load Step (kg)")).toHaveValue(loadStep);
  });
}

test("adding an archived Exercise's name offers to unarchive it", async ({ page, fixture }) => {
  const handle = await fixture("exercises");
  await logIn(page, handle);

  await addExercise(page, "good morning");
  await expect(page.getByLabel("Name")).toHaveAccessibleDescription(
    "That name belongs to an archived Exercise",
  );
  await expect(page.getByText("“Good Morning” is archived")).toBeVisible();
  await page.getByRole("button", { name: "Unarchive" }).click();

  await expect(page).toHaveURL(exercisePath(handle, "Good Morning"));
  await expect(page.getByRole("heading", { level: 1, name: "Good Morning" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Unarchive" })).toHaveCount(0);
  await page.goto("/progress");
  await expect(page.getByRole("link", { name: "Good Morning" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Archived" })).toHaveCount(0);
});

test("removing an unused Exercise deletes it", async ({ page, fixture }) => {
  const handle = await fixture("exercises");
  await logIn(page, handle);
  await page.goto(exercisePath(handle, "Squat"));

  await page.getByRole("button", { name: "Remove Exercise" }).click();

  await expect(page).toHaveURL("/progress");
  await expect(page.getByRole("link", { name: "Bench Press" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Squat" })).toHaveCount(0);
  expect((await page.goto(exercisePath(handle, "Squat")))?.status()).toBe(404);
});

test("another user's Exercise is a 404", async ({ page, fixture }) => {
  const theirs = await fixture("exercises");
  await logIn(page, await fixture("user"));

  const response = await page.goto(exercisePath(theirs, "Squat"));

  expect(response?.status()).toBe(404);
});

test("/exercises goes to Progress", async ({ page, fixture }) => {
  await logIn(page, await fixture("user"));

  await page.goto("/exercises");

  await expect(page).toHaveURL("/progress");
});

test("the Exercise list and pages", { tag: "@visual" }, async ({ page, fixture }) => {
  const handle = await fixture("exercises", { user: "kim" });
  await logIn(page, handle);

  for (const { path, screenshot } of [
    { path: "/progress", screenshot: "progress-exercises.png" },
    { path: "/exercises/new", screenshot: "new-exercise.png" },
    { path: exercisePath(handle, "Squat"), screenshot: "exercise.png" },
    { path: exercisePath(handle, "Good Morning"), screenshot: "exercise-archived.png" },
  ]) {
    await page.goto(path);
    await fontsLoaded(page);
    await expect.soft(page).toHaveScreenshot(screenshot, { fullPage: true });
  }

  await addExercise(page, "Dip", "heavy");
  await expect(page.getByLabel("Load Step (kg)")).toHaveAttribute("aria-invalid", "true");
  await fontsLoaded(page);
  await expect.soft(page).toHaveScreenshot("new-exercise-load-step-error.png");

  await addExercise(page, "Good Morning");
  await expect(page.getByRole("button", { name: "Unarchive" })).toBeVisible();
  await fontsLoaded(page);
  await expect.soft(page).toHaveScreenshot("new-exercise-archived-name.png");
});
