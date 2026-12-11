import type { Page } from "@playwright/test";

import { type Handle, expect, fontsLoaded, logIn, test } from "../fixtures.ts";

function sessionPath(handle: Handle, label: string): string {
  const id = handle.sessions?.[label];
  if (id === undefined) {
    throw new Error(`the fixture has no ${label} Session`);
  }
  return `/sessions/${String(id)}`;
}

function sheet(page: Page) {
  return page.getByRole("dialog");
}

function key(page: Page, name: string) {
  return sheet(page).getByRole("group", { name: "Keypad" }).getByRole("button", { name, exact: true });
}

function box(page: Page, label: string) {
  return page.getByRole("main").getByRole("button", { name: label, exact: true });
}

async function type(page: Page, keys: string[]): Promise<void> {
  for (const name of keys) {
    await key(page, name).click();
  }
}

async function markThePage(page: Page): Promise<void> {
  await page.evaluate(() => {
    document.body.dataset.notReloaded = "true";
  });
}

async function expectNoReload(page: Page): Promise<void> {
  await expect(page.locator("body")).toHaveAttribute("data-not-reloaded", "true");
}

async function startEmptySession(page: Page): Promise<void> {
  await page.goto("/");
  await page.getByRole("button", { name: "Start an empty Session" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Ad hoc Session" })).toBeVisible();
  await expect(page.getByText("Not started · 0/0 sets")).toBeVisible();
}

async function addExercise(page: Page, name: string): Promise<void> {
  await page.getByRole("link", { name: "Add exercise" }).click();
  await page.getByRole("button", { name, exact: true }).click();
  await expect(page.getByRole("heading", { level: 2, name })).toBeVisible();
}

test("logging an ad hoc Session: the start prompt, a second set, and Finish dropping the empty one", async ({
  page,
  fixture,
}) => {
  await logIn(page, await fixture("exercises"));
  await startEmptySession(page);
  await addExercise(page, "Squat");
  await markThePage(page);

  await box(page, "Set 1: empty").click();
  await expect(sheet(page).getByRole("heading", { name: "Squat · Set 1" })).toBeVisible();
  await type(page, ["1", "0", "0", "Next", "5", "Next"]);
  await sheet(page).getByRole("group", { name: "RPE" }).getByRole("button", { name: "8", exact: true }).click();
  await sheet(page).getByRole("button", { name: "Save", exact: true }).click();

  const prompt = page.getByRole("alertdialog", { name: "Start the Session now?" });
  await expect(prompt).toBeVisible();
  await prompt.getByRole("button", { name: "Not now" }).click();
  await expect(prompt).toBeHidden();
  await expect(box(page, "Set 1: 100 kg × 5 @8")).toBeVisible();
  await expect(page.getByText("Not started · 1/1 sets")).toBeVisible();

  await page.getByRole("button", { name: "Add a set of Squat" }).click();
  await box(page, "Set 2: empty").click();
  await type(page, ["1", "0", "0"]);
  await sheet(page).getByRole("button", { name: "Save", exact: true }).click();
  await expect(box(page, "Set 2: 100 kg, empty")).toBeVisible();
  await expect(prompt).toBeHidden();
  await expectNoReload(page);

  await page.getByRole("button", { name: "Finish Session" }).click();
  await expect(page.getByText("Finished Mon 5 Jan · 22:00–22:00 · 0:00 · 1 sets")).toBeVisible();
  await expect(page.getByRole("main").getByRole("button", { name: /^Set / })).toHaveCount(1);
  await expect(box(page, "Set 1: 100 kg × 5 @8")).toBeDisabled();
  await expect(page.getByRole("link", { name: "Back to Sessions" })).toBeVisible();
});

test("Start in the prompt starts the Session, and Save · next set opens the next box", async ({
  page,
  fixture,
}) => {
  await logIn(page, await fixture("exercises"));
  await startEmptySession(page);
  await addExercise(page, "Squat");
  await addExercise(page, "Bench Press");

  await box(page, "Set 1: empty").first().click();
  await type(page, ["6", "0", "Next", "8"]);
  await sheet(page).getByRole("button", { name: "Save · next set" }).click();
  await expect(sheet(page).getByRole("heading", { name: "Bench Press · Set 1" })).toBeVisible();

  await page.getByRole("alertdialog").getByRole("button", { name: "Start" }).click();
  await expect(page.getByText("Started 22:00 · 1/2 sets")).toBeVisible();
  await expect(page.getByRole("button", { name: "Start", exact: true })).toHaveCount(0);
});

test("reloading mid-entry loses only the unsaved draft", async ({ page, fixture }) => {
  const handle = await fixture("session-in-progress");
  await logIn(page, handle);
  await page.goto(sessionPath(handle, "today"));

  await box(page, "Set 2: empty").click();
  await type(page, ["1", "2", "0"]);
  await page.reload();

  await expect(sheet(page)).toBeHidden();
  await expect(box(page, "Set 1: 100 kg × 5 @8")).toBeVisible();
  await expect(box(page, "Set 2: empty")).toBeVisible();
});

test("an RPE outside the grid is refused by save_set", async ({ page, fixture }) => {
  const handle = await fixture("session-in-progress");
  await logIn(page, handle);
  await page.goto(sessionPath(handle, "today"));
  const saving = page.waitForRequest("**/rpc/save-set");
  await box(page, "Set 2: empty").click();
  await type(page, ["1", "0", "0", "Next", "5"]);
  await sheet(page).getByRole("button", { name: "Save", exact: true }).click();
  const sent = JSON.parse((await saving).postData() ?? "[]") as unknown[];

  const offGrid = { t: "i64", bits: 64, v: "87" };
  const response = await page.request.post("/rpc/save-set", { data: [...sent.slice(0, 3), offGrid] });

  expect(response.status()).toBe(400);
  await page.reload();
  await expect(box(page, "Set 2: 100 kg × 5")).toBeVisible();
});

test("Resume in the bar goes back to the unfinished Session, and Today has a dot", async ({ page, fixture }) => {
  const handle = await fixture("session-in-progress");
  await logIn(page, handle);
  await expect(page).toHaveURL(sessionPath(handle, "today"));
  await expect(page.getByRole("link", { name: /^Resume/ })).toHaveCount(0);

  await page.getByRole("navigation", { name: "Tabs" }).getByRole("link", { name: /^Workouts/ }).click();
  await expect(page.getByRole("link", { name: /^Today\s*, unfinished Session$/ })).toBeVisible();
  await page.getByRole("link", { name: "Resume Ad hoc Session" }).click();

  await expect(page).toHaveURL(sessionPath(handle, "today"));
});

test("a left-open Session can be finished at its last set", async ({ page, fixture }) => {
  const handle = await fixture("session-left-open");
  await logIn(page, handle);

  await expect(page.getByRole("status")).toHaveText(/Its last set was at 17:00/);
  await page.getByRole("button", { name: "Finish at 17:00" }).click();

  await expect(page.getByText("Finished Mon 5 Jan · 16:00–17:00 · 1:00 · 2 sets")).toBeVisible();
});

test("another user's Session URLs and save_set calls are refused", async ({
  page,
  browser,
  baseURL,
  fixture,
}) => {
  const alice = await fixture("session-in-progress");
  const aliceContext = await browser.newContext(baseURL === undefined ? {} : { baseURL });
  const alicePage = await aliceContext.newPage();
  await logIn(alicePage, alice);
  const saving = alicePage.waitForRequest("**/rpc/save-set");
  await box(alicePage, "Set 2: empty").click();
  await type(alicePage, ["5"]);
  await sheet(alicePage).getByRole("button", { name: "Save", exact: true }).click();
  const forged = JSON.parse((await saving).postData() ?? "[]") as unknown[];
  await aliceContext.close();

  await logIn(page, await fixture("session-in-progress"));
  const path = sessionPath(alice, "today");
  for (const url of [path, `${path}/exercises/new`]) {
    const response = await page.goto(url);
    expect(response?.status()).toBe(404);
  }
  const response = await page.request.post("/rpc/save-set", { data: forged });
  expect(response.status()).toBe(404);
});

test("the Session page, its set sheet and Today's start screen", { tag: "@visual" }, async ({ page, fixture }) => {
  const handle = await fixture("session-in-progress", { user: "jules" });
  await logIn(page, handle);
  await fontsLoaded(page);
  await expect.soft(page).toHaveScreenshot("session-in-progress.png", { fullPage: true });

  await box(page, "Set 1: 100 kg × 5 @8").click();
  await expect(sheet(page)).toBeVisible();
  await expect.soft(page).toHaveScreenshot("set-sheet.png");

  await page.goto(`${sessionPath(handle, "today")}?edit=true`);
  await expect.soft(page).toHaveScreenshot("edit-mode.png");

  await page.goto("/workouts");
  await expect.soft(page).toHaveScreenshot("unfinished-bar.png");

  await logIn(page, await fixture("finished-session", { user: "kai" }));
  await fontsLoaded(page);
  await expect.soft(page).toHaveScreenshot("today-start-screen.png");
});

test("a left-open Session's prompt to finish", { tag: "@visual" }, async ({ page, fixture }) => {
  await logIn(page, await fixture("session-left-open", { user: "lou" }));
  await fontsLoaded(page);
  await expect.soft(page).toHaveScreenshot("left-open.png");
});
