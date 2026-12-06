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
  /** The worker's database, which fixtures are loaded into. */
  database: string;
}

/** What `chalkbook fixtures load` prints: see `fixtures::Handle`. */
export interface Handle {
  user: { id: number; name: string; email: string; password: string };
  /** Invite codes by label, for fixtures that make invites. */
  invites?: Record<string, string>;
}

/**
 * Loads a named fixture (`chalkbook fixtures list`) into the worker's
 * database under a new user, and returns its handle. The user gets a random
 * name unless one is given, which only a `@visual` test should do, so its
 * screenshot shows the same email every run.
 */
export type LoadFixture = (name: string, options?: { user?: string }) => Promise<Handle>;

/**
 * The server's frozen "now": 2026-01-05T09:00:00Z, a Monday. The same instant
 * as the Rust in-process tests' `NOW`.
 */
export const FROZEN_NOW = 1_767_603_600_000;

const chalkbook =
  process.env.CHALKBOOK_BIN ??
  path.resolve(import.meta.dirname, "../target/debug/chalkbook");

/**
 * Each worker gets one `chalkbook serve` on a free port with its own fresh
 * database and a frozen clock, for the whole run (ADR 0006). Every test's
 * `baseURL` points at it.
 */
export const test = base.extend<
  { fixture: LoadFixture },
  { server: Server; containerBrowser: undefined }
>({
  // Baselines come only from the pinned container (ADR 0005). Without it, the
  // visual project would quietly use a native browser and its own pixels.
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
          RUST_LOG: "info",
          NO_COLOR: "1",
        },
        stdio: ["ignore", "pipe", "inherit"],
      });
      const exited = once(child, "exit");
      const url = await listeningUrl(child.stdout);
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
  // Each test starts from its own fixture under its own user, in the database
  // the worker's server is already using (ADR 0006).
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
});

/** Logs in as the fixture's user through the real login form, landing on `/`. */
export async function logIn(page: Page, handle: Handle): Promise<void> {
  await page.goto("/login");
  await page.getByLabel("Email").fill(handle.user.email);
  await page.getByLabel("Password", { exact: true }).fill(handle.user.password);
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(page).toHaveURL("/");
}

/** Waits for the self-hosted font, so a screenshot never catches the fallback. */
export async function fontsLoaded(page: Page): Promise<void> {
  await page.evaluate(async () => {
    await document.fonts.ready;
  });
}

/**
 * Resolves with the URL from the server's "listening on" log line. The reader
 * keeps consuming the log after that, so the server never blocks on a full pipe.
 */
function listeningUrl(stdout: NodeJS.ReadableStream): Promise<string> {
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
