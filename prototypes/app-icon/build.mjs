// PROTOTYPE: rebuilds prototypes/app-icon.prototype.html and the 180px touch icons.
// Needs e2e's packages (`npm ci` in e2e/) and Playwright's WebKit. `node prototypes/app-icon/build.mjs [body-only.html]`
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import path from "node:path";
import { variants } from "./art.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const { webkit } = createRequire(path.join(here, "../../e2e/package.json"))("playwright-core");
const browser = await webkit.launch();
const page = await browser.newPage();
const raster = (src, size) => page.evaluate(async ([src, size]) => {
  const img = new Image(); img.src = src; await img.decode();
  let from = img, n = 1024;
  while (n / 2 >= size) { n /= 2; const c = new OffscreenCanvas(n, n); c.getContext("2d").drawImage(from, 0, 0, n, n); from = c; }
  const out = document.createElement("canvas"); out.width = out.height = size;
  const x = out.getContext("2d"); x.imageSmoothingQuality = "high"; x.drawImage(from, 0, 0, size, size);
  return out.toDataURL("image/png");
}, [src, size]);
mkdirSync(path.join(here, "touch"), { recursive: true });
for (const v of variants) for (const [i, c] of v.colours.entries()) {
  const touch = await raster(c.full, 180);
  writeFileSync(path.join(here, "touch", `${v.key.toLowerCase()}${i + 1}-180.png`), Buffer.from(touch.split(",")[1], "base64"));
  for (const k of ["full", "mask"]) if (c[k].startsWith("data:image/png")) c[k] = await raster(c[k], 512);
}
await browser.close();
const body = readFileSync(path.join(here, "page.html"), "utf8").replace("/*ART*/[]", () => JSON.stringify(variants));
writeFileSync(path.join(here, "../app-icon.prototype.html"), `<!doctype html>\n<html lang="en">\n<meta charset="utf-8">\n<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">\n${body}</html>\n`);
if (process.argv[2]) writeFileSync(process.argv[2], body);
