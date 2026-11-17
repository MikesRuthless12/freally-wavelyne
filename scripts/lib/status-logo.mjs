/**
 * ⛔⛔ **THE STATUS BAR'S MARK, DRAWN FROM THE ICON** (2026-11-17).
 *
 * ▶ The owner, 2026-09-17: the mark bottom left, *"just have it replaying over and over"*. It was
 * his GIF of the old F icon. ▶ 2026-11-17 the icon became Freally Handscore's hands at the piano
 * (*"change my icon to Freally Handscore's for Freally Wavelyne"*), so the mark is made here from
 * `images/icon-main.png` itself: no second picture of the icon to fall behind it.
 *
 * ⛔ **What moves is what the intro moves, to a bar of its beat** (140 BPM, the intro's): the
 * waveform bars beside the F bounce, the inner ones with the 808 and the outer ones with the
 * hats; the snare lights the neon; a gleam crosses the icon in the bar's first half. Between
 * hits the bars fall back to the icon's own. The bars' measurements are the intro's own
 * (`src/intro-kit/scene-wavelyne/scene.js`), so the two never disagree about where they are.
 */

import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

import { ROOT } from './files.mjs';
import { resize } from './png.mjs';

const { BARS, FACE } = await import(
  pathToFileURL(join(ROOT, 'src', 'intro-kit', 'scene-wavelyne', 'scene.js')).href
);

/** One bar at the intro's 140 BPM, ms. */
export const BAR_MS = (4 * 60_000) / 140;

/** Frames in the loop: 43 at 40 ms is the bar, to 6 ms (GIF counts hundredths of a second). */
export const FRAMES = 43;
export const DELAY_MS = 40;

/** The side the frames are drawn at before they are brought to the mark's size, px. */
const WORK = 384;

const STEP_MS = BAR_MS / 16;
/** A trap bar's hits, in sixteenths: the 808's syncopation, eighth hats with a roll, the snare on 3. */
export const HITS = Object.freeze({
  low: [0, 3, 10],
  high: [0, 2, 4, 6, 8, 10, 12, 14, 15],
  snare: [8],
});
const FALL_MS = { low: 140, high: 55, snare: 110 };

/** How loud a voice is `ms` into the bar: each hit falls away, and the loop wraps round. */
export function levelAt(voice, ms) {
  let level = 0;
  for (const step of HITS[voice]) {
    const since = (((ms - step * STEP_MS) % BAR_MS) + BAR_MS) % BAR_MS;
    level = Math.max(level, Math.exp(-since / FALL_MS[voice]));
  }
  return level;
}

/** Each bar's stretch about its centre line at `ms`: 1 is the icon as it is. */
export function stretchAt(ms) {
  const low = levelAt('low', ms);
  const high = levelAt('high', ms);
  const snare = levelAt('snare', ms);
  return BARS.map(
    ([, , , out]) => 1 + 0.5 * (low * (1 - out) * 0.9 + high * out * 0.9 + snare * 0.3),
  );
}

/** The gleam's centre across the icon (0 top left, 1 bottom right) at `ms`, or null when none. */
export function gleamAt(ms) {
  const half = BAR_MS / 2;
  return ms < half ? -0.15 + (1.3 * ms) / half : null;
}

/** One frame at `ms`, drawn on `icon` (RGBA at WORK px). */
function frameAt(icon, ms) {
  const { width, height, data } = icon;
  const out = Buffer.from(data);
  const k = width / FACE;

  // 1. the bars, each stretched about its own centre line (the intro's shader, step 3)
  const stretch = stretchAt(ms);
  BARS.forEach(([cx, cy, half], index) => {
    const s = stretch[index];
    if (s === 1) return;
    const x0 = Math.max(0, Math.floor((cx - half - 3) * k));
    const x1 = Math.min(width - 1, Math.ceil((cx + half + 3) * k));
    const y0 = Math.max(0, Math.floor((cy - 150) * k));
    const y1 = Math.min(height - 1, Math.ceil((cy + 150) * k));
    const centre = cy * k;
    for (let y = y0; y <= y1; y += 1) {
      const from = centre + (y + 0.5 - centre) / s - 0.5;
      const a = Math.max(0, Math.min(height - 1, Math.floor(from)));
      const b = Math.min(height - 1, a + 1);
      const t = Math.max(0, Math.min(1, from - a));
      for (let x = x0; x <= x1; x += 1) {
        const at = (y * width + x) * 4;
        const pa = (a * width + x) * 4;
        const pb = (b * width + x) * 4;
        for (let c = 0; c < 4; c += 1)
          out[at + c] = Math.round(data[pa + c] * (1 - t) + data[pb + c] * t);
      }
    }
  });

  // 2. the snare lights the neon; 3. the gleam crosses the glass
  const snare = levelAt('snare', ms);
  const gleam = gleamAt(ms);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const at = (y * width + x) * 4;
      if (out[at + 3] === 0) continue;
      const [r, g, b] = [out[at], out[at + 1], out[at + 2]];
      let lift = 0;
      if (snare > 0.01 && g > 90 && g > r * 1.25 && g > b * 1.6) lift += 0.4 * snare;
      if (gleam !== null) {
        const u = (x + 0.5 * y) / (1.5 * width);
        lift += 0.5 * Math.exp(-(((u - gleam) / 0.06) ** 2));
      }
      if (lift === 0) continue;
      const toward = Math.min(1, lift) * (out[at + 3] / 255);
      out[at] = Math.round(r + (255 - r) * toward * 0.85);
      out[at + 1] = Math.round(g + (255 - g) * toward);
      out[at + 2] = Math.round(b + (255 - b) * toward * 0.85);
    }
  }
  return out;
}

/**
 * The status mark: `FRAMES` frames of `side` px, a bar of the beat, replaying for ever.
 *
 * @param {{ width: number, height: number, data: Buffer }} icon the icon, RGBA, square
 * @param {number} side the mark's side, px
 */
export function statusLogo(icon, side) {
  const work = resize(icon, WORK, WORK);
  const frames = [];
  for (let index = 0; index < FRAMES; index += 1) {
    const ms = (index * BAR_MS) / FRAMES;
    const drawn = { width: WORK, height: WORK, data: frameAt(work, ms) };
    frames.push({ delayMs: DELAY_MS, data: resize(drawn, side, side).data });
  }
  return { width: side, height: side, loop: 0, frames };
}
