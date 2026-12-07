import zlib from "node:zlib";
export const N = 1024;
export function png(buf, n = N) {
  const raw = Buffer.alloc((n * 3 + 1) * n);
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) for (let c = 0; c < 3; c++) raw[y * (n * 3 + 1) + 1 + x * 3 + c] = Math.max(0, Math.min(255, Math.round(buf[(y * n + x) * 3 + c])));
  const chunk = (t, d) => { const b = Buffer.concat([Buffer.from(t), d]); const o = Buffer.alloc(b.length + 8); o.writeUInt32BE(d.length, 0); b.copy(o, 4); o.writeUInt32BE(zlib.crc32(b), b.length + 4); return o; };
  const h = Buffer.alloc(13); h.writeUInt32BE(n, 0); h.writeUInt32BE(n, 4); h[8] = 8; h[9] = 2;
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", h), chunk("IDAT", zlib.deflateSync(raw, { level: 9 })), chunk("IEND", Buffer.alloc(0))]);
}
const hash = (x, y, s) => { let h = Math.imul(x, 374761393) ^ Math.imul(y, 668265263) ^ Math.imul(s, 1274126177); h = Math.imul(h ^ (h >>> 13), 1103515245); return ((h ^ (h >>> 16)) >>> 0) / 4294967295; };
const sm = t => t * t * (3 - 2 * t);
export const noise = (x, y, s = 1) => { const xi = Math.floor(x), yi = Math.floor(y), u = sm(x - xi), v = sm(y - yi); const a = hash(xi, yi, s), b = hash(xi + 1, yi, s), c = hash(xi, yi + 1, s), d = hash(xi + 1, yi + 1, s); return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v; };
export const fbm = (x, y, s, o = 3) => { let t = 0, a = .5, n = 0; for (let i = 0; i < o; i++) { t += a * noise(x, y, s + i * 17); n += a; x *= 2.03; y *= 2.03; a *= .5; } return t / n; };
export const step = (a, b, x) => sm(Math.max(0, Math.min(1, (x - a) / (b - a))));
export const hex = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
export function cubic(p0, p1, p2, p3, n = 160) { return Array.from({ length: n + 1 }, (_, i) => { const t = i / n, m = 1 - t; return [0, 1].map(k => m * m * m * p0[k] + 3 * m * m * t * p1[k] + 3 * m * t * t * p2[k] + t * t * t * p3[k]); }); }
export const seg = (a, b, bow = 0) => cubic(a, [a[0] + (b[0] - a[0]) / 3 + bow, a[1] + (b[1] - a[1]) / 3], [a[0] + (b[0] - a[0]) * 2 / 3 + bow, a[1] + (b[1] - a[1]) * 2 / 3], b);
/** strokes: {pts, width(t)->px, pressure(t)->0..1, seed} ; returns alpha field */
export function draw(strokes, { grain = 15, bite = .62, edge = 5, streak = .35, soft = .16, scale = 1 } = {}) {
  const A = new Float32Array(N * N);
  for (const st of strokes) {
    const { pressure = () => 1, seed = 1 } = st, pts = st.pts.map(p => p.map(v => 512 + (v - 512) * scale)), width = t => st.width(t) * scale;
    const L = [0]; for (let i = 1; i < pts.length; i++) L.push(L[i - 1] + Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]));
    const len = L.at(-1), D = new Float32Array(N * N).fill(1e9), T = new Float32Array(N * N), U = new Float32Array(N * N);
    for (let i = 1; i < pts.length; i++) {
      const [ax, ay] = pts[i - 1], [bx, by] = pts[i], r = width(L[i] / len) / 2 + 14, dx = bx - ax, dy = by - ay, l2 = dx * dx + dy * dy || 1;
      for (let y = Math.max(0, Math.floor(Math.min(ay, by) - r)); y <= Math.min(N - 1, Math.max(ay, by) + r); y++)
        for (let x = Math.max(0, Math.floor(Math.min(ax, bx) - r)); x <= Math.min(N - 1, Math.max(ax, bx) + r); x++) {
          let t = ((x - ax) * dx + (y - ay) * dy) / l2; t = Math.max(0, Math.min(1, t));
          const ex = x - ax - t * dx, ey = y - ay - t * dy, d = Math.hypot(ex, ey), k = y * N + x;
          if (d < D[k]) { D[k] = d; T[k] = (L[i - 1] + t * (L[i] - L[i - 1])) / len; U[k] = (dx * (y - ay) - dy * (x - ax)) / Math.sqrt(l2); }
        }
    }
    for (let k = 0; k < N * N; k++) {
      if (D[k] > 1e8) continue;
      const x = k % N, y = (k / N) | 0, t = T[k], s = t * len;
      const hw = width(t) / 2 + (fbm(x / (46 * scale), y / (46 * scale), 40 + seed, 3) - .5) * 22 * scale;
      const u = D[k] / hw; if (u > 1.12) continue;
      const body = 1 - Math.pow(Math.min(1.1, u), edge);
      const st1 = 1 - streak * step(.45, .85, fbm(U[k] / (13 * scale) + seed * 5, s / (260 * scale), 70 + seed, 2));
      const p = pressure(t) * st1 * (.3 + .7 * body) * step(1.1, .9, u);
      const gr = grain * scale, g = fbm(x / gr, y / gr, 5, 3) * .72 + fbm(x / (gr * .4), y / (gr * .4), 23, 2) * .28;
      const a = step(0, soft, p - g * bite - .12);
      A[k] = Math.max(A[k], a * (.9 + .1 * noise(x / 5, y / 5, 3)));
    }
  }
  return A;
}
export function compose(A, { board, chalk, haze = .05, vary = .035 }) {
  const b = hex(board), c = hex(chalk), out = new Float32Array(N * N * 3);
  const H = blur(A, 34);
  for (let k = 0; k < N * N; k++) { const x = k % N, y = (k / N) | 0; const dust = haze * H[k] * (.5 + fbm(x / 60, y / 60, 91, 3)) + vary * Math.max(0, fbm(x / 240, y / 150, 61, 4) - .42) * 2; const a = Math.min(1, A[k] + (1 - A[k]) * dust); for (let i = 0; i < 3; i++) out[k * 3 + i] = b[i] + (c[i] - b[i]) * a; }
  return out;
}
function blur(A, r) { let a = A; for (let pass = 0; pass < 2; pass++) { const h = new Float32Array(N * N), v = new Float32Array(N * N); for (let y = 0; y < N; y++) { let s = 0; for (let x = -r; x < N; x++) { if (x + r < N) s += a[y * N + x + r]; if (x - r - 1 >= 0) s -= a[y * N + x - r - 1]; if (x >= 0) h[y * N + x] = s / (2 * r + 1); } } for (let x = 0; x < N; x++) { let s = 0; for (let y = -r; y < N; y++) { if (y + r < N) s += h[(y + r) * N + x]; if (y - r - 1 >= 0) s -= h[(y - r - 1) * N + x]; if (y >= 0) v[y * N + x] = s / (2 * r + 1); } } a = v; } return a; }
