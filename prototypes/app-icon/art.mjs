// PROTOTYPE art source for #53: five directions, each with a full drawing, a maskable one (inside
// the 80% safe circle) and a small one redrawn on a 16px grid.
import { png, draw, compose, seg, cubic } from "./chalk.mjs";

const INK = "#171d26", CHALK = "#f7f8fa", GREEN = "#23463d", PAPER = "#fcfcfa";
const uri = s => "data:image/svg+xml;base64," + Buffer.from(s).toString("base64");
const svg = (body, n = 1024) => uri(`<svg xmlns="http://www.w3.org/2000/svg" width="${n === 16 ? 64 : n}" height="${n === 16 ? 64 : n}" viewBox="0 0 ${n} ${n}">${body}</svg>`);
const R = (x, y, w, h, rx, c) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${rx}" fill="${c}"/>`;
const ground = (c, n = 1024) => R(0, 0, n, n, 0, c);
const scaled = (k, body) => `<g transform="translate(512 512) scale(${k}) translate(-512 -512)">${body}</g>`;
const L = (x1, y1, x2, y2, w, c) => `<path d="M${x1} ${y1}L${x2} ${y2}" stroke="${c}" stroke-width="${w}" stroke-linecap="round"/>`;
const chalked = (strokes, opts, look) => "data:image/png;base64," + png(compose(draw(strokes, { grain: 13, soft: .2, bite: .86, ...opts }), look)).toString("base64");

const W = 126;
export const tallyStrokes = [
  { pts: seg([236, 384], [218, 648], 4), width: () => W, pressure: t => 1.02 - .1 * t, seed: 1 },
  { pts: seg([376, 262], [392, 768], -5), width: () => W, pressure: t => 1.04 - .12 * t, seed: 2 },
  { pts: seg([650, 270], [634, 758], 5), width: () => W, pressure: t => 1.03 - .1 * t, seed: 3 },
  { pts: seg([808, 378], [796, 636], -3), width: () => W, pressure: t => 1.02 - .1 * t, seed: 4 },
  { pts: cubic([98, 612], [330, 552], [700, 492], [928, 412]), width: t => W * .8 * (1 - .1 * t), pressure: t => 1.06 - .14 * t, seed: 5 },
];
const tallySmall = (g, c) => svg(ground(g, 16) + [[2, 5, 6], [5, 3, 10], [9, 3, 10], [12, 5, 6]].map(([x, y, h]) => R(x, y, 2, h, 0, c)).join("") + `<path d="M.8 9.6L15.2 6.4" stroke="${c}" stroke-width="1.5"/>`, 16);
const tally = (board, chalk) => ({ ground: board, full: chalked(tallyStrokes, { streak: .2, bite: .78, scale: .93 }, { board, chalk }), mask: chalked(tallyStrokes, { streak: .2, bite: .78, scale: .8 }, { board, chalk }), small: tallySmall(board, chalk) });

const arc = { pts: Array.from({ length: 260 }, (_, i) => { const t = i / 259, a = (-42 - 278 * t) * Math.PI / 180, r = 296 - 24 * t; return [520 + r * Math.cos(a), 516 + r * .98 * Math.sin(a)]; }), width: t => 176 - 26 * t, pressure: t => 1.05 - .26 * t ** 4, seed: 7 };
const bore = { pts: Array.from({ length: 24 }, (_, i) => [520 + 16 * Math.cos(i / 3.4), 514 + 16 * Math.sin(i / 3.4)]), width: () => 92, pressure: () => 1.1, seed: 12 };
const ring = (board, chalk) => ({ ground: board, full: chalked([arc, bore], { streak: .42 }, { board, chalk }), mask: chalked([arc, bore], { streak: .42, scale: .94 }, { board, chalk }),
  small: svg(ground(board, 16) + `<path d="M12.1 4.6A5.2 5.2 0 1 0 12.1 11.4" fill="none" stroke="${chalk}" stroke-width="2.8"/>` + R(7, 7, 2, 2, .6, chalk), 16) });

const plate = (x, w, h, c, o, band) => R(x, 512 - h / 2, w, h, 30, c) + R(x, 512 - h / 2 + o, w, 26, 0, band) + R(x, 512 + h / 2 - o - 26, w, 26, 0, band);
const shelf = (g, last, lastBand) => { const body = R(-900, 474, 1854, 76, 22, "#8c96a5") + [[92, 188, 752, "#d8342c"], [296, 188, 752, "#2460d6"], [500, 156, 608, "#f2b81f"]].map(([x, w, h, c]) => plate(x, w, h, c, 88, CHALK)).join("") + `<g transform="rotate(-12 762 512)">${plate(700, 124, 452, last, 66, lastBand)}</g>`;
  return { ground: g, full: svg(ground(g) + body), mask: svg(ground(g) + scaled(.72, body)),
    small: svg(ground(g, 16) + R(0, 7, 15, 2, 0, "#8c96a5") + R(1, 2, 3, 12, 0, "#e03a31") + R(5, 2, 3, 12, 0, "#2d6bea") + R(9, 3, 2, 10, 0, "#f2b81f") + R(12, 4, 2, 8, 0, last), 16) }; };

const ruled = (g, rule, margin, ink) => { const body = [256, 512, 768].map(y => R(-600, y - 10, 2224, 20, 0, rule)).join("") + R(170, -600, 28, 2224, 0, margin) + [256, 512, 768].map(y => L(312, y, 912, y, 56, ink) + [414, 810].map(x => R(x - 54, y - 92, 108, 184, 36, ink)).join("")).join("");
  return { ground: g, full: svg(ground(g) + body), mask: svg(ground(g) + scaled(.86, body)),
    small: svg(ground(g, 16) + R(2, 0, 1, 16, 0, margin) + [3, 8, 13].map(y => R(5, y - 1, 10, 1, 0, ink) + R(6, y - 2, 2, 3, 0, ink) + R(12, y - 2, 2, 3, 0, ink)).join(""), 16) }; };

const turnedBody = (c, r, rb, half, disc, under, hole, groove) => { const p = a => [c + r * Math.cos(a * Math.PI / 180), c + r * Math.sin(a * Math.PI / 180)].join(" "), a = p(45 - half), b = p(45 + half), body = `M${b}A${r} ${r} 0 1 1 ${a}Z`;
  return `<clipPath id="d"><path d="${body}"/></clipPath><path d="${body}" fill="${disc}"/>` + (groove ? `<circle cx="${c}" cy="${c}" r="${r * .675}" fill="none" stroke="${groove}" stroke-width="${r * .074}" clip-path="url(#d)"/>` : "") + `<circle cx="${c}" cy="${c}" r="${rb}" fill="${hole}"/><path d="M${b}A${r} ${r} 0 0 1 ${a}Z" fill="${under}"/>`; };
const turned = (g, disc, groove, under) => ({ ground: g, full: svg(ground(g) + turnedBody(512, 356, 68, 50, disc, under, g, groove)), mask: svg(ground(g) + turnedBody(512, 356, 68, 50, disc, under, g, groove)), small: svg(ground(g, 16) + turnedBody(8, 7, 1.5, 48, disc, under, g), 16) });

export const variants = [
  { key: "A", name: "Tally", line: "A tally of five that's also a loaded barbell.",
    why: "Chalk marks on a wall are a training log at its simplest. The four uprights are two plates a side, and the stroke that closes the tally is the bar.",
    watch: "It has the most strokes of the five, so the tab icon is a flat redraw with no chalk texture.",
    colours: [{ name: "Slate", ...tally(INK, CHALK) }, { name: "Board green", ...tally(GREEN, "#f6f7f2") }] },
  { key: "B", name: "Shelf", line: "A loaded bar that's also a shelf of books.",
    why: "The plates are in competition colours: red 25, blue 20, yellow 15, white 5. With the same on the far side of a 20 kg bar, that's 150 kg. The last plate leans like a book.",
    watch: "It's the loudest option, next to an app with no colour in it. The lean and the bands disappear at tab size.",
    colours: [{ name: "Slate", ...shelf(INK, CHALK, INK) }, { name: "Paper", ...shelf("#eef0f3", "#2b9a5b", CHALK) }] },
  { key: "C", name: "One stroke", line: "A C for Chalkbook, drawn in one pull of the chalk.",
    why: "The dot in the middle turns the letter into a weight plate seen face on. It's the simplest shape of the chalk pair and the easiest to recognise when small.",
    watch: "People will see a letter before they see a plate, so it says the name more than it says gym.",
    colours: [{ name: "Board green", ...ring(GREEN, "#f6f7f2") }, { name: "Slate", ...ring(INK, CHALK) }] },
  { key: "D", name: "Ruled page", line: "A page from an exercise book, with a barbell on every line.",
    why: "This is the most literal picture of what the app does: each line you write down is something you lifted. The blue rules and red margin make it paper.",
    watch: "From a distance it can pass for a to-do list, and the paper version is pale on a light wallpaper.",
    colours: [{ name: "Paper", ...ruled(PAPER, "#b4cdf2", "#e8483f", INK) }, { name: "Night", ...ruled("#1a212c", "#34455f", "#e8483f", CHALK) }] },
  { key: "E", name: "Turned plate", line: "A weight plate with its edge turned over like a page.",
    why: "A blue 20 on one side, paper on the other. It's built from two arcs and a hole, so it stays clean at every size and in one colour.",
    watch: "It can look like a sticker or a record, and there's no chalk in it.",
    colours: [{ name: "Blue 20", ...turned(INK, "#2d6bea", "#1d4fb8", CHALK) }, { name: "Red 25", ...turned("#f1f2f5", "#d8342c", "#b5241d", "#f5a49d") }, { name: "White on blue", ...turned("#2460d6", CHALK, "#d3dcee", "#9dbaf6") }] },
];
