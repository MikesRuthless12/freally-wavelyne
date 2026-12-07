#!/usr/bin/env node
/**
 * Draws Wavelyne's application mark and writes `images/icon-mark.png` (1024²).
 *
 * ⛔⛔ **THIS IS NOT THE SHIPPED ICON ANY MORE, AND IT IS KEPT ON PURPOSE.**
 *
 * ▶ Since 2026-09-16 the icon everywhere — application, installers, favicons,
 * docs site — is `images/icon-main.png`, supplied by the owner. This script is
 * the way back: it draws a mark from the design tokens alone, so the product
 * always has an icon it owns outright and can regenerate.
 *
 * ⚠ Its output is no longer kept in the tree. `node scripts/generate-icon.mjs`
 * writes it on demand; `npx tauri icon images/icon-mark.png` would then make it
 * the application's again.
 *
 * ⛔ Nothing borrowed (Build Philosophy §12). The mark is drawn here, from the
 * design tokens, by arithmetic. There is no traced logo, no icon-pack glyph and
 * no font in it — which is also why it is generated rather than checked in as a
 * binary somebody would have to take on trust.
 *
 * ⚠ Deliberately dependency-free: `zlib` and `Buffer` only. An icon generator
 * that needs a native image library is a step that breaks on somebody's machine
 * on the day they need it.
 *
 * ⚠ **This was superseded on 2026-08-24 and REINSTATED on 2026-08-25.** For a
 * day the shipped icon was the splash figure itself, cut out of its own matte
 * by `scripts/make-app-icon.mjs`. Owner's verdict on seeing it on a taskbar:
 * *"the app icon looks bad … ensure it is something with the app's main colours
 * … like a glyph that looks better than a muddy image"*. Which is the argument
 * this file was written with in the first place: a full-body photograph at
 * 16 px is mud, and a mark that is drawn from the design tokens is not.
 *
 * ⚠ `make-app-icon.mjs` is kept rather than deleted — the artwork it cuts out is
 * what the splash window uses, and the decision has now been reversed once in
 * each direction.
 */

import { writeFileSync } from 'node:fs';

import { encodePng } from './lib/png.mjs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const SIZE = 1024;
const OUT = join(dirname(fileURLToPath(import.meta.url)), '..', 'images', 'icon-mark.png');

// ── The palette, from src/styles/tokens.css ─────────────────────────────────
// ⚠ Copied rather than imported: this script runs before any bundler and CSS
// custom properties are not readable from Node. If tokens.css changes, this is
// the second place to change — which is why the icon test asserts the values.
const SURFACE = [0x14, 0x16, 0x1c]; // --color-surface
const BG = [0x0b, 0x0c, 0x10]; // --color-bg
const BORDER = [0x26, 0x2b, 0x36]; // --color-border
const PRIMARY = [0xa8, 0x55, 0xf7]; // --color-primary
const BLADE = [0xe8, 0xea, 0xf0]; // --blade

const clamp01 = (v) => (v < 0 ? 0 : v > 1 ? 1 : v);
const mix = (a, b, t) => a.map((c, i) => c + (b[i] - c) * clamp01(t));

/** Smooth 0→1 across `edge` units, for one-pixel antialiasing. */
const coverage = (distance, edge = 1) => clamp01(0.5 - distance / edge);

/** Signed distance to a rounded square centred on the canvas. */
function roundedSquare(x, y, half, radius) {
  const dx = Math.abs(x) - (half - radius);
  const dy = Math.abs(y) - (half - radius);
  const ox = Math.max(dx, 0);
  const oy = Math.max(dy, 0);
  return Math.hypot(ox, oy) + Math.min(Math.max(dx, dy), 0) - radius;
}

const pixels = Buffer.alloc(SIZE * SIZE * 4);
const half = SIZE / 2;

/*
 * ⛔ **The mark IS the cut.**
 *
 * The first version of this drew a blade *on* a tile — a purple stroke across a
 * dark rounded square. It was clean and it was nothing: a diagonal line, which
 * is the most generic mark there is. The product's own gesture is a single
 * diagonal cut on one axis, used by every modal, every panel and the theme
 * swap, and the icon should be that gesture rather than a picture of a sword.
 *
 * So the tile is genuinely **sliced**: two halves of one rounded square, pushed
 * apart along the cut's normal and slid past each other along its length, with
 * the blade's light in the gap between them. At 16 px it reads as a bright
 * diagonal through a dark chip — which is the one shape this product owns.
 */

/**
 * ⛔ **A katana through a severed ring.**
 *
 * The mark went through four wrong answers first, and each was wrong for a
 * reason worth keeping written down:
 *
 *   1. **A plain diagonal stroke.** The most generic mark there is.
 *   2. **A tapered stroke on a shaded seam.** Owner: *"it cannot be just a thin
 *      to thicker line from top right to bottom left."* Still a line.
 *   3. **An eight-point blade star.** It came out a purple sparkle — which in
 *      2026 is *the* AI shimmer, and on a product whose charter rule 2 is **no
 *      AI, ever** that is the worst thing this icon could accidentally say.
 *   4. **A ring cut by a bare blade.** Close, and the owner's note was the one
 *      that finished it: it needs a handle, and it should look like a samurai
 *      sword rather than a blade.
 *
 * So the mark is a **katana**, drawn properly, passing through a ring:
 *
 *   · The **ring** is the session — `product-vision.md`'s *four producers, one
 *     session*: a closed loop with no first seat at it. The sword genuinely
 *     interrupts it, so the two arcs read as severed rather than overlapped.
 *   · The **sori** — the curve — is what makes it a katana. A straight blade is a
 *     different sword from a different country, and the curve is the single
 *     feature a person recognises before any other.
 *   · The **tsuba** (guard) and the wrapped **tsuka** (grip) are what stop a
 *     circle-with-a-diagonal reading as a prohibition sign.
 *   · The axis is −22°, the angle every wipe in the product travels along.
 */

/** The app's own cut angle, from `--cut-tilt` in `tokens.css`. */
const TILT = (-22 * Math.PI) / 180;
const UX = Math.cos(TILT);
const UY = Math.sin(TILT);

const RING_RADIUS = SIZE * 0.25;
const RING_WIDTH = SIZE * 0.034;

/** The blade: from just past the guard, to the point. */
const BLADE_FROM = SIZE * 0.055;
const BLADE_TO = SIZE * 0.425;
const BLADE_HALF = SIZE * 0.027;

/**
 * The **sori** — how far the tip rides off the axis.
 *
 * ⛔ This is the katana. Without it the mark is a straight blade, which is a
 * different weapon entirely and reads as a slash through a circle. A real sori
 * is subtle; overdo it and it becomes a scimitar.
 */
const SORI = SIZE * 0.062;

/** The guard: an oval, thin along the blade and wide across it. */
const TSUBA = SIZE * 0.052;

/** The grip, and the pommel cap at the end of it. */
const GRIP_FROM = -SIZE * 0.315;
const GRIP_TO = -SIZE * 0.012;
const GRIP_HALF = SIZE * 0.027;

/** How much clear air the sword opens in the ring — see below. */
const CLEARANCE = SIZE * 0.055;

const TILE = half * 0.86;
const CORNER = SIZE * 0.2;

/** How far the spine has curved by the time it reaches `u`. */
function spineAt(u) {
  const t = clamp01((u - BLADE_FROM) / (BLADE_TO - BLADE_FROM));
  return -SORI * t * t;
}

/** Half the blade's width at `u`. ⚠ Barely tapers, then cuts away at the kissaki. */
function bladeHalf(u) {
  const t = clamp01((u - BLADE_FROM) / (BLADE_TO - BLADE_FROM));
  const body = 1 - t * 0.22;
  const point = t < 0.8 ? 1 : 1 - (t - 0.8) / 0.2;
  return BLADE_HALF * Math.max(body * point, 0);
}

for (let py = 0; py < SIZE; py += 1) {
  for (let px = 0; px < SIZE; px += 1) {
    const x = px + 0.5 - half;
    const y = py + 0.5 - half;

    const tile = roundedSquare(x, y, TILE, CORNER);
    const tileAlpha = coverage(tile, 2);

    // ── The ground ───────────────────────────────────────────────────────
    let colour = mix(SURFACE, BG, (y + half) / SIZE);
    const rim = coverage(Math.abs(tile + 3) - 1.5, 2);
    colour = mix(colour, BORDER, rim * 0.9);

    // Along the sword, and across it.
    const u = x * UX + y * UY;
    const v = -x * UY + y * UX;

    // ── The blade ────────────────────────────────────────────────────────
    // ⚠ Measured against the CURVED spine, not the axis. The approximation
    // (project onto the axis, then compare across) is good while the curve is
    // shallow, and a katana's is.
    const blade = Math.max(Math.abs(v - spineAt(u)) - bladeHalf(u), BLADE_FROM - u, u - BLADE_TO);

    // ── The guard ────────────────────────────────────────────────────────
    // An oval: thin along the sword, wide across it.
    const tsuba = Math.hypot(u / 0.42, v) - TSUBA;

    // ── The grip, with its wrap ──────────────────────────────────────────
    let grip = Math.max(Math.abs(v) - GRIP_HALF, GRIP_FROM - u, u - GRIP_TO);
    // ⚠ Four notches cut across it. At 16 px they close up into a plain bar,
    // which is the right thing to happen — they are the difference between a
    // wrapped grip and a stick at every size above that.
    for (const at of [-0.085, -0.145, -0.205, -0.265]) {
      const notch = Math.max(Math.abs(u - at * SIZE) - SIZE * 0.009, Math.abs(v) - GRIP_HALF * 1.6);
      grip = Math.max(grip, -notch);
    }

    // ── The ring, cut by the sword ───────────────────────────────────────
    // ⚠ The clearance is wider than the sword itself, and that is the trick: an
    // interruption exactly the sword's width reads as a line drawn *on top of* a
    // ring. A little daylight either side reads as the ring having been cut.
    const annulus = Math.abs(Math.hypot(x, y) - RING_RADIUS) - RING_WIDTH / 2;
    const ring = Math.max(annulus, CLEARANCE - Math.abs(v - spineAt(Math.max(u, 0))));

    // ── Composite ────────────────────────────────────────────────────────
    const furniture = Math.min(Math.min(tsuba, grip), ring);
    const mark = Math.min(blade, furniture);
    const solid = coverage(mark, 2);

    // ⛔ The blade catches the light; everything else is the brand purple. A
    // steel-coloured blade against purple furniture is what reads as a *sword*
    // at a glance rather than as an abstract shape.
    const edge = clamp01((u - BLADE_FROM) / (BLADE_TO - BLADE_FROM));
    const markColour = blade < furniture ? mix(PRIMARY, BLADE, 0.35 + edge * 0.65) : PRIMARY;

    const bloom = Math.exp(-Math.max(mark, 0) / (SIZE * 0.019)) * 0.4;

    // ⛔ Multiplied by the tile's own coverage, so no part of the glow can
    // appear outside the icon's silhouette.
    const lit = clamp01(solid + bloom) * tileAlpha;
    colour = mix(colour, markColour, lit * 0.96);

    const offset = (py * SIZE + px) * 4;
    pixels[offset] = Math.round(colour[0]);
    pixels[offset + 1] = Math.round(colour[1]);
    pixels[offset + 2] = Math.round(colour[2]);
    pixels[offset + 3] = Math.round(tileAlpha * 255);
  }
}

writeFileSync(OUT, encodePng({ width: SIZE, height: SIZE, data: pixels }));

process.stdout.write(`wrote ${OUT} (${SIZE}x${SIZE})\n`);
