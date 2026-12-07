/**
 * ⛔⛔ **THE STATUS STRIP'S MARK IS A STILL** — TASK-679O, the fleet's rule (the owner,
 * 2026-11-22: nothing moves while idle, no turning logo). It was a GIF drawn from the icon, its
 * bars bouncing to a bar of the intro's beat and replaying for the whole session; a GIF cannot
 * be paused, so it is the icon as it is, at the size `make-splash-assets.mjs` makes it.
 */
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import { decodePng, encodePng, resize } from './lib/png.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

describe('⛔ the status strip’s mark', () => {
  it('⛔ is the icon, still, at 48 px: drawn from today’s icon, not left behind it', () => {
    const shipped = readFileSync(join(ROOT, 'src', 'assets', 'status', 'logo.png'));
    const icon = decodePng(readFileSync(join(ROOT, 'images', 'icon-main.png')));
    expect(shipped.equals(encodePng(resize(icon, 48, 48)))).toBe(true);
  });
});

/**
 * ⛔⛔ **THE INTRO'S PICTURES** (TASK-1342, the owner 2026-12-04: the website's scanner over the
 * icon, two sweeps of 2 s, silent, first run only). The page draws the scanner itself (the intro
 * kit) over `logo.png`, the icon at 512 px. A Mac's splash is native and plays a GIF, so the
 * same scanner is rendered into `splash.gif` here, one sweep of 2 s that it plays twice.
 */
describe('⛔ the intro’s pictures', () => {
  const icon = decodePng(readFileSync(join(ROOT, 'images', 'icon-main.png')));

  it('⛔ the page’s logo is today’s icon at 512 px', () => {
    const shipped = readFileSync(join(ROOT, 'src', 'assets', 'splash', 'logo.png'));
    expect(shipped.equals(encodePng(resize(icon, 512, 512)))).toBe(true);
  });

  it('⛔ the Mac’s GIF is one sweep of the kit’s 2 s, the band crossing the icon top to bottom', async () => {
    const { decodeGif } = await import('./lib/gif.mjs');
    const { SWEEP_MS } = await import('../src/intro-kit/scan/scan.js');
    const gif = decodeGif(readFileSync(join(ROOT, 'src', 'assets', 'splash', 'splash.gif')));
    expect([gif.width, gif.height]).toEqual([300, 300]);
    const total = gif.frames.reduce((sum, frame) => sum + frame.delayMs, 0);
    expect(total).toBe(SWEEP_MS);
    // Brightness of a row band across the middle of the icon, frame by frame.
    const rowLight = (data, y) => {
      let sum = 0;
      for (let x = 60; x < 240; x += 1) {
        const at = (y * 300 + x) * 4;
        sum += data[at] + data[at + 1] + data[at + 2];
      }
      return sum;
    };
    const peakAt = (y) =>
      gif.frames.reduce(
        (best, frame, index) =>
          rowLight(frame.data, y) > rowLight(gif.frames[best].data, y) ? index : best,
        0,
      );
    // ⛔ It sweeps DOWN: a row near the top is brightest earlier than a row near the bottom.
    expect(peakAt(40)).toBeLessThan(peakAt(150));
    expect(peakAt(150)).toBeLessThan(peakAt(260));
    // ⚠ And it starts and ends with the band out of sight: the first frame is the icon itself.
    const first = gif.frames[0].data;
    const last = gif.frames[gif.frames.length - 1].data;
    expect(Math.abs(rowLight(first, 150) - rowLight(last, 150))).toBeLessThan(
      rowLight(first, 150) * 0.02,
    );
  });
});
