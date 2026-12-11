import { execFile, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { createInterface } from "node:readline";
import { promisify } from "node:util";

import { type Page, expect, test as base } from "@playwright/test";

export { expect } from "@playwright/test";

interface Server {
  url: string;
  database: string;
}

export interface Handle {
  user: { id: number; name: string; email: string; password: string };
  invites?: Record<string, string>;
  exercises?: Record<string, number>;
  workouts?: Record<string, number>;
  sessions?: Record<string, number>;
}

export type LoadFixture = (name: string, options?: { user?: string }) => Promise<Handle>;

export type MoveClock = (minutesAfterFrozenNow: number) => Promise<void>;

export const FROZEN_NOW = 1_767_603_600_000;

const chalkbook =
  process.env.CHALKBOOK_BIN ??
  path.resolve(import.meta.dirname, "../target/debug/chalkbook");

export const test = base.extend<
  { fixture: LoadFixture; moveClock: MoveClock },
  { server: Server; containerBrowser: undefined }
>({
  containerBrowser: [
    async ({}, use, workerInfo) => {
      if (
        workerInfo.project.name === "visual" &&
        process.env.CHALKBOOK_VISUAL_WS_ENDPOINT === undefined
      ) {
        throw new Error(
          "the visual project's browser runs in the pinned Playwright container: " +
            "run it through `cargo xtask e2e`, which starts the container",
        );
      }
      await use(undefined);
    },
    { scope: "worker", auto: true },
  ],
  server: [
    async ({}, use, workerInfo) => {
      const dir = await mkdtemp(path.join(tmpdir(), "chalkbook-e2e-"));
      const database = path.join(dir, `worker-${String(workerInfo.workerIndex)}.db`);
      const child = spawn(chalkbook, ["serve", "--frozen-clock", String(FROZEN_NOW)], {
        env: {
          ...process.env,
          HOST: "127.0.0.1",
          PORT: "0",
          DATABASE_PATH: database,
          CHALKBOOK_INIT_DB: "1",
          RUST_LOG: "info",
          NO_COLOR: "1",
        },
        stdio: ["ignore", "pipe", "inherit"],
      });
      const exited = once(child, "exit");
      const url = await listeningUrlThenKeepDrainingTheLog(child.stdout);
      await use({ url, database });
      child.kill("SIGTERM");
      await exited;
      await rm(dir, { recursive: true, force: true });
    },
    { scope: "worker" },
  ],
  baseURL: async ({ server }, use) => {
    await use(server.url);
  },
  fixture: async ({ server }, use) => {
    await use(async (name, options) => {
      const user = options?.user ?? `u-${randomUUID()}`;
      const { stdout } = await promisify(execFile)(chalkbook, [
        "fixtures",
        "load",
        name,
        "--db",
        server.database,
        "--user",
        user,
      ]);
      return JSON.parse(stdout) as Handle;
    });
  },
  moveClock: async ({ server }, use) => {
    const moveClock: MoveClock = async (minutes) => {
      const response = await fetch(`${server.url}/_clock`, {
        method: "POST",
        body: new URLSearchParams({ now: String(FROZEN_NOW + minutes * 60_000) }),
      });
      expect(response.status).toBe(204);
    };
    await use(moveClock);
    await moveClock(0);
  },
});

export async function logIn(page: Page, handle: Handle): Promise<void> {
  await page.goto("/login");
  await page.getByLabel("Email").fill(handle.user.email);
  await page.getByLabel("Password", { exact: true }).fill(handle.user.password);
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(page).not.toHaveURL(/\/login/);
}

export async function fontsLoaded(page: Page): Promise<void> {
  await page.evaluate(async () => {
    await document.fonts.ready;
  });
}

function listeningUrlThenKeepDrainingTheLog(stdout: NodeJS.ReadableStream): Promise<string> {
  return new Promise((resolve, reject) => {
    const lines = createInterface({ input: stdout });
    lines.on("line", (line) => {
      const match = /listening on (http:\/\/\S+)/.exec(line);
      if (match?.[1] !== undefined) {
        resolve(match[1]);
      }
    });
    lines.on("close", () => {
      reject(new Error(`${chalkbook} exited before it was listening`));
    });
  });
}
