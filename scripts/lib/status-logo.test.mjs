import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT } from './files.mjs';
import { decodeGif, encodeGif } from './gif.mjs';
import { decodePng } from './png.mjs';
import {
  BAR_MS,
  DELAY_MS,
  FRAMES,
  gleamAt,
  levelAt,
  statusLogo,
  stretchAt,
} from './status-logo.mjs';

const STEP = BAR_MS / 16;

describe('⛔ the status mark keeps the intro’s beat', () => {
  it('⛔ a hit is at its loudest on its step and falls away after it', () => {
    expect(levelAt('low', 0)).toBeCloseTo(1, 6);
    expect(levelAt('low', 3 * STEP)).toBeCloseTo(1, 6);
    expect(levelAt('low', STEP)).toBeLessThan(0.5);
    expect(levelAt('snare', 8 * STEP)).toBeCloseTo(1, 6);
    expect(levelAt('snare', 4 * STEP)).toBeLessThan(0.01);
  });

  it('⛔ loops without a seam: the bar’s end runs into its start', () => {
    for (const ms of [0, 50, 400, 1000]) {
      expect(levelAt('high', ms + BAR_MS)).toBeCloseTo(levelAt('high', ms), 9);
    }
    // ⚠ Just before the loop comes round, the roll's last hat (step 15) is still falling.
    expect(levelAt('high', BAR_MS - 1)).toBeCloseTo(Math.exp(-(STEP - 1) / 55), 9);
  });

  it('⛔ the 808 moves the inner bars, the hats the outer ones', () => {
    // Step 3: the 808 alone. Step 2: a hat alone.
    const on808 = stretchAt(3 * STEP);
    const onHat = stretchAt(2 * STEP);
    const inner = 5; // [852, 388, 7, 0]: nearest the F
    const outer = 0; // [162, 416, 7, 1]: the far left
    expect(on808[inner]).toBeGreaterThan(on808[outer]);
    expect(onHat[outer]).toBeGreaterThan(onHat[inner]);
    for (const stretch of [...on808, ...onHat]) expect(stretch).toBeGreaterThanOrEqual(1);
  });

  it('the gleam crosses in the bar’s first half and is gone in its second', () => {
    expect(gleamAt(0)).toBeLessThan(0);
    expect(gleamAt(BAR_MS / 2 - 1)).toBeGreaterThan(1);
    expect(gleamAt(BAR_MS / 2)).toBeNull();
  });
});

describe('⛔ the status mark is drawn from the icon', () => {
  const icon = decodePng(readFileSync(join(ROOT, 'images', 'icon-main.png')));
  const logo = statusLogo(icon, 48);

  it('⛔ 48 px, a bar of frames, replaying for ever', () => {
    expect([logo.width, logo.height]).toEqual([48, 48]);
    expect(logo.frames).toHaveLength(FRAMES);
    expect(logo.loop).toBe(0);
    const total = logo.frames.reduce((sum, each) => sum + each.delayMs, 0);
    expect(total).toBe(FRAMES * DELAY_MS);
    expect(Math.abs(total - BAR_MS)).toBeLessThan(DELAY_MS / 2);
  });

  it('⛔ it moves: the gleam brightens the frames it crosses', () => {
    const light = ({ data }) => {
      let sum = 0;
      for (let at = 0; at < data.length; at += 4) sum += data[at] + data[at + 1] + data[at + 2];
      return sum;
    };
    const crossing = logo.frames.findIndex((_, index) => {
      const at = gleamAt((index * BAR_MS) / FRAMES);
      return at !== null && at > 0.4 && at < 0.6;
    });
    const after = FRAMES - 4;
    expect(crossing).toBeGreaterThan(0);
    expect(light(logo.frames[crossing])).toBeGreaterThan(light(logo.frames[after]) * 1.03);
  });

  it('⛔ the shipped logo is this one: drawn from today’s icon, not left behind it', () => {
    const shipped = readFileSync(join(ROOT, 'src', 'assets', 'status', 'logo.gif'));
    expect(shipped.equals(encodeGif(logo))).toBe(true);
    expect(decodeGif(shipped).frames).toHaveLength(FRAMES);
    expect(shipped.length).toBeLessThan(200 * 1024);
  });
});
