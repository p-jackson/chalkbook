import { expect, test } from "../fixtures.ts";

const AUCKLAND_IN_SUMMER = "780";

test("every page load writes the browser's offset from UTC to a cookie", async ({ page, context }) => {
  await page.goto("/login");

  await expect(page.locator("body")).toHaveAttribute("data-utc-offset", AUCKLAND_IN_SUMMER);
  const cookies = await context.cookies();
  expect(cookies.find((cookie) => cookie.name === "utc_offset")?.value).toBe(AUCKLAND_IN_SUMMER);
});
