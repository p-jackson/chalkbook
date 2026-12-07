// Exports the chosen icon (A, Tally, in slate) as the PNGs in crates/ui/assets/.
// `node prototypes/app-icon/export.mjs <out dir>`
import zlib from "node:zlib";
import { writeFileSync, mkdirSync } from "node:fs";
import path from "node:path";
import { N, draw, compose, hex } from "./chalk.mjs";
import { tallyStrokes } from "./art.mjs";

const out = process.argv[2];
const BOARD = hex("#171d26"), CHALK = hex("#f7f8fa");
mkdirSync(out, { recursive: true });

// Every pixel lies between BOARD and CHALK, so one 0..1 amount and a 256-colour ramp hold the image.
function indexedPng(amounts, n) {
  const chunk = (type, data) => { const body = Buffer.concat([Buffer.from(type), data]), b = Buffer.alloc(body.length + 8); b.writeUInt32BE(data.length, 0); body.copy(b, 4); b.writeUInt32BE(zlib.crc32(body), body.length + 4); return b; };
  const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(n, 0); ihdr.writeUInt32BE(n, 4); ihdr[8] = 8; ihdr[9] = 3;
  const ramp = Buffer.from(Array.from({ length: 256 }, (_, i) => BOARD.map((b, c) => Math.round(b + (CHALK[c] - b) * i / 255))).flat());
  const index = amounts.map(a => Math.round(Math.max(0, Math.min(1, a)) * 255));
  const rows = filter => { const raw = Buffer.alloc((n + 1) * n); for (let y = 0; y < n; y++) { raw[y * (n + 1)] = filter; for (let x = 0; x < n; x++) raw[y * (n + 1) + 1 + x] = index[y * n + x] - (filter === 1 && x ? index[y * n + x - 1] : filter === 2 && y ? index[(y - 1) * n + x] : 0); } return zlib.deflateSync(raw, { level: 9, memLevel: 9 }); };
  const data = [0, 1, 2].map(rows).sort((a, b) => a.length - b.length)[0];
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ihdr), chunk("PLTE", ramp), chunk("IDAT", data), chunk("IEND", Buffer.alloc(0))]);
}
function areaAverage(src, n) {
  const k = N / n, dst = new Array(n * n).fill(0);
  const spans = Array.from({ length: n }, (_, i) => { const a = i * k, b = (i + 1) * k, s = []; for (let p = Math.floor(a); p < Math.min(N, Math.ceil(b - 1e-9)); p++) s.push([p, (Math.min(b, p + 1) - Math.max(a, p)) / k]); return s; });
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) for (const [py, wy] of spans[y]) for (const [px, wx] of spans[x]) dst[y * n + x] += src[py * N + px] * wy * wx;
  return dst;
}
function tally(scale) {
  const rgb = compose(draw(tallyStrokes, { grain: 13, soft: .2, streak: .2, bite: .78, scale }), { board: "#171d26", chalk: "#f7f8fa" });
  return Float32Array.from({ length: N * N }, (_, i) => (rgb[i * 3] - BOARD[0]) / (CHALK[0] - BOARD[0]));
}
const save = (name, amounts, n) => { const png = indexedPng(amounts, n); writeFileSync(path.join(out, name), png); console.log(name.padEnd(24), `${n}x${n}`, png.length, "bytes"); };

const full = tally(.93), maskable = tally(.8);
save("apple-touch-icon.png", areaAverage(full, 180), 180);
save("icon-192.png", areaAverage(full, 192), 192);
save("icon-512.png", areaAverage(full, 512), 512);
save("icon-maskable-512.png", areaAverage(maskable, 512), 512);

let reach = 0;
maskable.forEach((a, i) => { if (a > .5) reach = Math.max(reach, Math.hypot(i % N - N / 2, Math.floor(i / N) - N / 2)); });
console.log(`maskable: the chalk reaches ${(100 * reach / N).toFixed(1)}% from the centre; the safe zone is 40%`);
if (reach > .4 * N) throw new Error("the maskable drawing leaves the safe zone");

// The favicon is the same mark redrawn flat on a 16px grid, saved at twice that.
const plates = [[2, 5, 6], [5, 3, 10], [9, 3, 10], [12, 5, 6]], [ax, ay, bx, by, w] = [.8, 9.6, 15.2, 6.4, 1.5], len = Math.hypot(bx - ax, by - ay);
const inside = (x, y) => { const t = ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / len, u = ((x - ax) * (by - ay) - (y - ay) * (bx - ax)) / len; return (t >= 0 && t <= len && Math.abs(u) <= w / 2) || plates.some(([px, py, h]) => x >= px && x < px + 2 && y >= py && y < py + h); };
const n = 32, ss = 16;
save("favicon.png", Array.from({ length: n * n }, (_, i) => { let hit = 0; for (let j = 0; j < ss * ss; j++) hit += inside(((i % n) + (j % ss + .5) / ss) / 2, (Math.floor(i / n) + (Math.floor(j / ss) + .5) / ss) / 2); return hit / (ss * ss); }), n);
