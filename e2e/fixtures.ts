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

const chalkbook =
  process.env.CHALKBOOK_BIN ??
  path.resolve(import.meta.dirname, "../target/debug/chalkbook");

/**
 * Each worker gets one `chalkbook serve` on a free port with its own fresh
 * database, for the whole run (ADR 0006). Every test's `baseURL` points at it.
 */
export const test = base.extend<object, { server: Server }>({
  server: [
    async ({}, use, workerInfo) => {
      const dir = await mkdtemp(path.join(tmpdir(), "chalkbook-e2e-"));
      const child = spawn(chalkbook, ["serve"], {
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
