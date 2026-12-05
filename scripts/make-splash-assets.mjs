#!/usr/bin/env node
/**
 * The one still the splash falls back to, from the brand mark.
 *
 * ⛔⛔ **THE SPLASH IS A GIF NOW, AND THIS SCRIPT ALMOST WENT WITH IT.**
 *
 * ▶ Owner, 2026-09-17: *"just play this gif here for like 3.5-4 seconds"*. The
 * animation is `images/freally-logo-gif.gif`, copied into the bundle as-is —
 * there is nothing to downscale, because the artwork is already the size it is
 * drawn at.
 *
 * ⚠ **One asset still has to be generated, and it is the reason this file
 * survives.** `prefers-reduced-motion` cannot pause a GIF: `animation-play-state`
 * does not reach an image's own timeline, so the stylesheet swaps the moving
 * image for a still. That still has to exist, and a hand-exported PNG beside a
 * script that could make it is the drift this project writes gates against.
 *
 * ⛔ **What it replaced.** Three assets — `splash-1x`, `splash-2x` and a 48 px
 * blurred placeholder — cut out of a 1024×1536 figure with a matte, sized for an
 * animation that scaled a raster from 0.13 to 2.0. None of that applies to a
 * 300×300 logo drawn at 1:1.
 */

import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

import { encodeGif } from './lib/gif.mjs';
import { decodePng, encodePng, resize } from './lib/png.mjs';
import { SWEEP_MS } from '../src/intro-kit/scan/scan.js';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const SOURCE = join(ROOT, 'images', 'icon-main.png');
const OUT = join(ROOT, 'src', 'assets', 'splash');

/**
 * ⛔⛔ **THE INTRO'S PICTURES, FROM 2026-12-04** (TASK-1342; the owner: the website's scanner over
 * the icon, *"2 times … 2 seconds for each one"*, silent, first run only).
 *
 * - `logo.png`: the icon at 512 px, which the page's intro kit draws at 470 px and sweeps its
 *   band over (`src/splash/Splash.tsx`). Under Reduce the same picture is the still.
 * - `splash.gif`: **a Mac's intro**, whose splash is native (`splash_macos.rs`) and plays a GIF,
 *   not a page. The same scanner is rendered into it here: one sweep of the kit's `SWEEP_MS`,
 *   looping, which the splash plays twice (`PLAY_MS`). ⚠ A GIF has no partial transparency, so
 *   the band lights the icon's own pixels only; on the page it also brushes the 6 % margin.
 *
 * ⚠ Retired the same day: `intro-face.png` (the icon at 1024 px for the old scene's push-in) and
 * `splash-still.png` (the old GIF's still), and `images/freally-logo-gif.gif` as the Mac's picture.
 */

/** The page's logo, px: the kit draws it at 470. */
const LOGO_SIDE = 512;

/** The Mac's GIF, px: the size its splash has always drawn. */
const SIDE = 300;

/** The Mac's GIF, frames a second: 12.5, so one sweep is 25 frames of 80 ms (a GIF counts delays in
 * hundredths, so the sweep stays exactly 2 s), and the file stays under the cold start's megabyte. */
const FPS = 12.5;

/**
 * ⛔⛔ **THE STATUS BAR'S LOGO IS MADE AT THE SIZE IT IS DRAWN** — TASK-679D (the owner,
 * 2026-11-16: *"Shrink the file"*), and since 2026-11-22 a still (TASK-679O, nothing moves while
 * idle): the icon as it is, a PNG at [`STATUS_SIDE`] (`make-splash-assets.test.mjs`).
 */
const STATUS = join(ROOT, 'src', 'assets', 'status', 'logo.png');
const STATUS_SIDE = 48;

/**
 * The band, as the intro kit's `scan.css` draws it: a linear gradient three times the height of
 * its box (the logo plus 6 % on every side), clear at 42 % and 58 %, the accent at 22 % in the
 * middle, carried from `background-position` 100 % to 0 % in one sweep, over the logo by
 * `mix-blend-mode: screen`.
 */
const ACCENT = [121, 217, 32].map((c) => c / 255);
const BAND_PEAK = 0.22;

/** The band's opacity at row `y` (px of the GIF), `t` of the way through one sweep (0–1). */
function bandAt(y, t) {
  const box = 1.12 * SIDE;
  const top = -0.06 * SIDE;
  // The gradient image's top sits at `-2·box·(1 − t)` inside the box; its middle (the band) at
  // 1.5 boxes down the image.
  const centre = top - 2 * box * (1 - t) + 1.5 * box;
  const half = 0.08 * 3 * box;
  return BAND_PEAK * Math.max(0, 1 - Math.abs(y - centre) / half);
}

/** One frame of the sweep: the icon, the band screened over its own pixels. */
function frame(icon, t) {
  const data = Buffer.from(icon.data);
  for (let y = 0; y < SIDE; y += 1) {
    const a = bandAt(y + 0.5, t);
    if (a <= 0) continue;
    for (let x = 0; x < SIDE; x += 1) {
      const at = (y * SIDE + x) * 4;
      if (data[at + 3] < 128) continue;
      for (let c = 0; c < 3; c += 1) {
        const under = data[at + c] / 255;
        // `screen`, mixed at the band's opacity: Cb + a·Cs·(1 − Cb).
        data[at + c] = Math.round(255 * (under + a * ACCENT[c] * (1 - under)));
      }
    }
  }
  return data;
}

const source = decodePng(readFileSync(SOURCE));
mkdirSync(OUT, { recursive: true });

const logo = encodePng(resize(source, LOGO_SIDE, LOGO_SIDE));
writeFileSync(join(OUT, 'logo.png'), logo);

const small = resize(source, SIDE, SIDE);
const count = Math.round((SWEEP_MS / 1000) * FPS);
const frames = Array.from({ length: count }, (_, index) => ({
  delayMs: SWEEP_MS / count,
  data: frame(small, index / count),
}));
const gif = encodeGif({ width: SIDE, height: SIDE, loop: 0, frames });
writeFileSync(join(OUT, 'splash.gif'), gif);

const status = encodePng(resize(source, STATUS_SIDE, STATUS_SIDE));
mkdirSync(dirname(STATUS), { recursive: true });
writeFileSync(STATUS, status);

const kB = (bytes) => `${(bytes / 1024).toFixed(0)} kB`;
const local = (path) => path.replace(ROOT, '.');
process.stdout.write(
  `✔ the intro's logo from ${local(SOURCE)}\n` +
    `   logo.png  ${LOGO_SIDE}x${LOGO_SIDE}  ${kB(logo.length)}\n` +
    `✔ a Mac's intro, one sweep of ${SWEEP_MS} ms in ${count} frames\n` +
    `   splash.gif  ${SIDE}x${SIDE}  ${kB(gif.length)}\n` +
    `✔ the status logo, a still at the size it is drawn\n` +
    `   ${local(STATUS)}  ${STATUS_SIDE}x${STATUS_SIDE}  ${kB(status.length)}\n`,
);
