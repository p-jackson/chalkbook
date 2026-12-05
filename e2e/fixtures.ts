import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { createInterface } from "node:readline";

import { test as base } from "@playwright/test";

export { expect } from "@playwright/test";

interface Server {
  url: string;
}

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
export const test = base.extend<object, { server: Server; containerBrowser: undefined }>({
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
      const child = spawn(chalkbook, ["serve", "--frozen-clock", String(FROZEN_NOW)], {
        env: {
          ...process.env,
          HOST: "127.0.0.1",
          PORT: "0",
          DATABASE_PATH: path.join(dir, `worker-${String(workerInfo.workerIndex)}.db`),
          RUST_LOG: "info",
          NO_COLOR: "1",
        },
        stdio: ["ignore", "pipe", "inherit"],
      });
      const exited = once(child, "exit");
      const url = await listeningUrl(child.stdout);
      await use({ url });
      child.kill("SIGTERM");
      await exited;
      await rm(dir, { recursive: true, force: true });
    },
    { scope: "worker" },
  ],
  baseURL: async ({ server }, use) => {
    await use(server.url);
  },
});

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
