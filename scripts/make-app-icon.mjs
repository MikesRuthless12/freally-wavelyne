#!/usr/bin/env node
/**
 * Writes the application icon source — `images/icon-source.png`, 1024², the
 * Wavelyne cut out of the splash artwork with nothing behind him.
 *
 * ⛔ **Owner instruction, 2026-08-24: the splash figure IS the icon.** That
 * supersedes `scripts/generate-icon.mjs`, which draws an abstract mark instead
 * precisely because a full-body figure loses its silhouette at the 16 px a
 * taskbar actually renders. ⚠ That concern has not gone away — it is a row in
 * `Live-To-Do.md`, to be judged at 16 px on a real taskbar in both themes. The
 * drawn mark stays in the tree as `images/icon-mark.png`, so reversing this is
 * one command rather than an archaeology exercise.
 *
 * ⚠ **The cut-out is `scripts/lib/figure.mjs`'s job, and the splash screen's
 * assets come from the same function.** The artwork already carries its own
 * matte; that module explains why there is no chroma key here and must not be
 * one.
 *
 * Run: `node scripts/make-app-icon.mjs`
 * Then: `npx tauri icon images/icon-source.png`
 */

import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

import { extractFigure } from './lib/figure.mjs';
import { decodePng, encodePng, resize } from './lib/png.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const SOURCE = join(ROOT, 'images', 'FreallyWavelyneSplashScreenLogo.png');
const OUT = join(ROOT, 'images', 'icon-source.png');

/** The icon source's edge. What `tauri icon` downscales every size from. */
const SIZE = 1024;

/**
 * Clear space around the figure, as a fraction of the square.
 *
 * ⚠ Not zero. macOS draws icons inside a rounded-rectangle grid and Windows
 * puts a selection highlight around them; artwork that runs to the edge is
 * clipped by both.
 */
const PADDING = 0.04;

const figure = extractFigure(decodePng(readFileSync(SOURCE)));

// ── Centre on a square, then resample once ────────────────────────────────
//
// ⚠ Square first, resample second. Resampling to an interim size and then
// padding means two resamples, and the blade loses something to each one.
const side = Math.round(Math.max(figure.width, figure.height) / (1 - 2 * PADDING));
const square = Buffer.alloc(side * side * 4);
const offsetX = Math.round((side - figure.width) / 2);
const offsetY = Math.round((side - figure.height) / 2);
for (let y = 0; y < figure.height; y += 1) {
  const from = y * figure.width * 4;
  const to = ((offsetY + y) * side + offsetX) * 4;
  figure.data.copy(square, to, from, from + figure.width * 4);
}

writeFileSync(OUT, encodePng(resize({ width: side, height: side, data: square }, SIZE, SIZE)));

process.stdout.write(
  `wrote ${OUT} (${SIZE}x${SIZE})\n` +
    `  matte:   ${(figure.transparentShare * 100).toFixed(1)} % of the source was already transparent\n` +
    `  cropped: ${figure.width}x${figure.height}, squared to ${side}\n` +
    '  next:    npx tauri icon images/icon-source.png\n',
);
