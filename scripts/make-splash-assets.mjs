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

import { decodePng, encodePng, resize } from './lib/png.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const SOURCE = join(ROOT, 'images', 'icon-main.png');
const OUT = join(ROOT, 'src', 'assets', 'splash');

/**
 * ⛔⛔ **THE TWO ANIMATIONS, COPIED HERE RATHER THAN BY HAND.**
 *
 * ▶ The owner supplied both GIFs and they were dragged into `src/assets/` on
 * 2026-09-17. ⛔ A hand copy is the drift this project writes gates against,
 * and it had already produced one: a **third** copy, `src/assets/splash/status-logo.gif`,
 * byte-identical to `src/assets/status/logo.gif` and imported by nothing —
 * 1.4 MB of bundle for a file the product did not know existed.
 *
 * ⚠ **Copied, not transformed.** Both play at the size the owner drew them,
 * and there is no GIF downscaler in this repository. See
 * `cold_start_budget.rs`, which bounds what the copy is allowed to cost.
 */
const ANIMATIONS = [
  { from: join(ROOT, 'images', 'freally-logo-gif.gif'), to: join(OUT, 'splash.gif') },
  {
    from: join(ROOT, 'images', 'freally-logo-gif-2.gif'),
    to: join(ROOT, 'src', 'assets', 'status', 'logo.gif'),
  },
];

/**
 * ⛔ **The GIF's own size**, so the still and the animation occupy exactly the
 * same box. A different size here is a jump at the moment the query applies.
 */
const SIDE = 300;

const source = decodePng(readFileSync(SOURCE));
mkdirSync(OUT, { recursive: true });

const still = resize(source, SIDE, SIDE);
const bytes = encodePng(still);
writeFileSync(join(OUT, 'splash-still.png'), bytes);

let copied = '';
for (const { from, to } of ANIMATIONS) {
  mkdirSync(dirname(to), { recursive: true });
  const gif = readFileSync(from);
  writeFileSync(to, gif);
  copied +=
    `   ${to.replace(ROOT, '.')}  ${(gif.length / 1024).toFixed(0)} kB` +
    `  <- ${from.replace(ROOT, '.')}
`;
}

process.stdout.write(
  `✔ splash still from ${SOURCE.replace(ROOT, '.')}
` +
    `   splash-still.png  ${SIDE}x${SIDE}  ${(bytes.length / 1024).toFixed(0)} kB
` +
    `✔ animations copied in unchanged
${copied}`,
);
