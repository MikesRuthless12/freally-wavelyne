#!/usr/bin/env node
/**
 * Writes the splash screen's artwork — § F-21 and `docs/splash-spec.md`.
 *
 * ⛔ **The 2 MB source PNG is never decoded on the startup path.** § F-21:
 * *"never decode the 2 MB source PNG on the startup path — it is downscaled at
 * build time to the sizes actually drawn."* Decode cost is a function of
 * **pixels**, not bytes: 1024 × 1536 is 1.6 million of them, and doing that
 * work before the first frame is a visible chunk of the 3-second cold-start
 * budget, on the one screen whose whole job is to appear immediately.
 *
 * ## What it writes
 *
 * | File | Size | Drawn when |
 * |---|---|---|
 * | `splash-1x.png` | 768 px tall | Every display below 2× |
 * | `splash-2x.png` | 1531 px tall — the source's full height | 2× and above |
 * | `splash-blur.png` | 48 px tall | Immediately, behind the real one |
 *
 * ⚠ **There is no `@3x`, deliberately.** The source *is* 1024 × 1536, so a 3×
 * asset would be an upscale — bytes with no pixels in them. § F-21 asks for
 * "the sizes actually drawn"; a blurrier, larger file is not one of them.
 *
 * ⚠ **PNG rather than WebP.** WebP would be perhaps 40 % smaller, and encoding
 * it needs either a native module or a hand-written encoder. This repository's
 * asset pipeline is deliberately dependency-free (`scripts/lib/png.mjs`) for the
 * same reason `generate-icon.mjs` is: a pipeline that needs a prebuilt binary
 * for somebody's platform is a pipeline that breaks on the day it is needed.
 * ⚠ Worth revisiting at Phase 12's optimisation pass, where the cold-start
 * budget is measured rather than estimated.
 *
 * Run: `node scripts/make-splash-assets.mjs`
 */

import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

import { extractFigure } from './lib/figure.mjs';
import { decodePng, encodePng, resize } from './lib/png.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const SOURCE = join(ROOT, 'images', 'FreallyWavelyneSplashScreenLogo.png');
const OUT = join(ROOT, 'src', 'assets', 'splash');

/**
 * The **height** the figure is drawn at on an ordinary display.
 *
 * ⚠ Height, not width: the artwork is a standing figure and the splash sizes it
 * against the window's height. Generating by width produced an asset a third
 * larger than anything ever drawn from it — bytes on the cold-start path buying
 * nothing.
 */
const BASE_HEIGHT = 768;

/**
 * The placeholder's height.
 *
 * ⚠ Small enough that it costs nothing, and blurred by CSS rather than by this
 * script — a 32 px image scaled up *is* the blur. § F-21: the splash's whole job
 * is to appear immediately.
 */
const BLUR_HEIGHT = 48;

const source = decodePng(readFileSync(SOURCE));
const figure = extractFigure(source);

mkdirSync(OUT, { recursive: true });

const written = [];
for (const [name, height] of [
  ['splash-1x.png', BASE_HEIGHT],
  ['splash-2x.png', BASE_HEIGHT * 2],
  ['splash-blur.png', BLUR_HEIGHT],
]) {
  // ⚠ The aspect ratio comes from the **cropped figure**, not from the source
  // frame. Cropping first means the artwork's own empty margins are not paid
  // for in every asset, and the component positions the figure rather than
  // relying on where it happened to sit in the original canvas.
  const capped = Math.min(height, figure.height);
  const width = Math.round((capped / figure.height) * figure.width);
  const scaled = resize(figure, width, capped);
  const bytes = encodePng(scaled);
  writeFileSync(join(OUT, name), bytes);
  written.push(
    `  ${name.padEnd(16)} ${scaled.width}x${scaled.height}  ${(bytes.length / 1024).toFixed(0)} kB`,
  );
}

process.stdout.write(
  `splash artwork, cut from its own matte (${(figure.transparentShare * 100).toFixed(1)} % was already transparent)\n` +
    `  cropped to ${figure.width}x${figure.height}\n` +
    `${written.join('\n')}\n`,
);
