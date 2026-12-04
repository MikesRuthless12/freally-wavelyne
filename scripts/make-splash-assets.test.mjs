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
