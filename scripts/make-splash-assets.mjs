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

import { decodeGif, encodeGif } from './lib/gif.mjs';
import { decodePng, encodePng, resize } from './lib/png.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const SOURCE = join(ROOT, 'images', 'icon-main.png');
const OUT = join(ROOT, 'src', 'assets', 'splash');

/**
 * ⛔⛔ **THE TWO ANIMATIONS, MADE HERE RATHER THAN BY HAND.**
 *
 * ▶ The owner supplied both GIFs and they were dragged into `src/assets/` on
 * 2026-09-17. ⛔ A hand copy is the drift this project writes gates against,
 * and it had already produced one: a **third** copy, `src/assets/splash/status-logo.gif`,
 * byte-identical to `src/assets/status/logo.gif` and imported by nothing —
 * 1.4 MB of bundle for a file the product did not know existed.
 *
 * ⚠ **The splash is copied, not transformed**: it plays at the size the owner
 * drew it. See `cold_start_budget.rs`, which bounds what the copy may cost.
 *
 * ⛔⛔ **THE STATUS BAR'S LOGO IS MADE AT THE SIZE IT IS DRAWN** — TASK-679D
 * (the owner, 2026-11-16, with the release build's measurements in hand:
 * *"Shrink the file"*). It was the same 300×300, 39-frame animation, drawn in
 * a 16 px box and replaying all session in every window: 1.4 MB shipped, about
 * 14 MB of decoded frames held per window, 90,000 pixels decoded and uploaded
 * twenty times a second to draw 256. Now `lib/gif.mjs` reads it, `lib/png.mjs`'s
 * box filter brings each frame to [`STATUS_SIDE`], and it is written again:
 * the same frames, the same timing, replaying as it did.
 */
/**
 * ⚠ The old logo animation, kept for macOS alone: its splash is native (`splash_macos.rs`), not a
 * page, and still plays this GIF; the intro engine's scene plays everywhere a page can.
 */
const SPLASH = { from: join(ROOT, 'images', 'freally-logo-gif.gif'), to: join(OUT, 'splash.gif') };
const STATUS = {
  from: join(ROOT, 'images', 'freally-logo-gif-2.gif'),
  to: join(ROOT, 'src', 'assets', 'status', 'logo.gif'),
};

/**
 * ⛔ **The status logo's side, in pixels**: three times the 16 px it is drawn
 * at (`shell.css` › `.wavelyne-status-logo`), so it is sharp on a display
 * scaled to 300 % and nothing is decoded that no screen shows.
 */
const STATUS_SIDE = 48;

/**
 * ⛔ **The GIF's own size**, so the still and the animation occupy exactly the
 * same box. A different size here is a jump at the moment the query applies.
 */
const SIDE = 300;

/** The intro's face, px: enough for the camera's push-in (about half the icon's side on screen). */
const FACE_SIDE = 1024;

const source = decodePng(readFileSync(SOURCE));
mkdirSync(OUT, { recursive: true });

const still = resize(source, SIDE, SIDE);
const bytes = encodePng(still);
writeFileSync(join(OUT, 'splash-still.png'), bytes);

// ⛔⛔ THE INTRO'S FACE (2026-11-17): the icon the intro plays (the hands at the piano,
// `src/intro-kit/scene-wavelyne`) at 1024 px: its scene's coordinates are the icon's own, read
// by share of its side, so a smaller copy is the same picture with fewer bytes on the cold start.
mkdirSync(dirname(SPLASH.to), { recursive: true });
writeFileSync(SPLASH.to, readFileSync(SPLASH.from));

const face = resize(source, FACE_SIDE, FACE_SIDE);
const faceBytes = encodePng(face);
writeFileSync(join(OUT, 'intro-face.png'), faceBytes);

const logo = decodeGif(readFileSync(STATUS.from));
const status = encodeGif({
  width: STATUS_SIDE,
  height: STATUS_SIDE,
  loop: logo.loop,
  frames: logo.frames.map(({ delayMs, data }) => ({
    delayMs,
    data: resize({ width: logo.width, height: logo.height, data }, STATUS_SIDE, STATUS_SIDE).data,
  })),
});
mkdirSync(dirname(STATUS.to), { recursive: true });
writeFileSync(STATUS.to, status);

const kB = (bytes) => `${(bytes / 1024).toFixed(0)} kB`;
const local = (path) => path.replace(ROOT, '.');
process.stdout.write(
  `✔ splash still from ${local(SOURCE)}
` +
    `   splash-still.png  ${SIDE}x${SIDE}  ${kB(bytes.length)}
` +
    `✔ the intro's face from ${local(SOURCE)}
` +
    `   intro-face.png  ${FACE_SIDE}x${FACE_SIDE}  ${kB(faceBytes.length)}
` +
    `✔ the status logo at the size it is drawn
` +
    `   ${local(STATUS.to)}  ${STATUS_SIDE}x${STATUS_SIDE}, ${logo.frames.length} frames, ${kB(status.length)}` +
    `  <- ${local(STATUS.from)}  ${logo.width}x${logo.height}, ${kB(readFileSync(STATUS.from).length)}
`,
);
