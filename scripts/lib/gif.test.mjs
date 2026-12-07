import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT } from './files.mjs';
import { decodeGif, encodeGif } from './gif.mjs';
import { resize } from './png.mjs';

/** A frame of one colour, with a square of another in it. */
function frame(width, height, ground, square, at) {
  const data = Buffer.alloc(width * height * 4);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const inside = x >= at && x < at + 3 && y >= at && y < at + 3;
      const [r, g, b, a] = inside ? square : ground;
      data.set([r, g, b, a], (y * width + x) * 4);
    }
  }
  return data;
}

const GREEN = [44, 200, 96, 255];
const BLACK = [8, 8, 10, 255];
const WHITE = [250, 250, 250, 255];
const NOTHING = [0, 0, 0, 0];

describe('⛔ an animated GIF, written and read back', () => {
  it('⛔ comes back pixel for pixel: every frame, its delay, its loop', () => {
    const frames = [
      { delayMs: 50, data: frame(12, 9, BLACK, GREEN, 1) },
      { delayMs: 120, data: frame(12, 9, BLACK, WHITE, 4) },
      { delayMs: 50, data: frame(12, 9, GREEN, BLACK, 5) },
    ];
    const read = decodeGif(encodeGif({ width: 12, height: 9, loop: 0, frames }));
    expect(read.width).toBe(12);
    expect(read.height).toBe(9);
    expect(read.loop).toBe(0);
    expect(read.frames.map((each) => each.delayMs)).toEqual([50, 120, 50]);
    read.frames.forEach((each, index) => {
      expect(each.data.equals(frames[index].data), `frame ${index}`).toBe(true);
    });
  });

  it('⛔ keeps a transparent ground transparent, frame after frame', () => {
    const frames = [
      { delayMs: 40, data: frame(10, 10, NOTHING, GREEN, 0) },
      { delayMs: 40, data: frame(10, 10, NOTHING, GREEN, 6) },
    ];
    const read = decodeGif(encodeGif({ width: 10, height: 10, loop: 0, frames }));
    // ⚠ The second frame is the whole picture: the first frame's square is not left behind.
    read.frames.forEach((each, index) => {
      expect(each.data.equals(frames[index].data), `frame ${index}`).toBe(true);
    });
  });

  it('holds a picture with more colours than a byte of codes, through the table’s resets', () => {
    // ⚠ A noisy picture large enough to fill the code table more than once.
    const width = 96;
    const height = 96;
    const data = Buffer.alloc(width * height * 4);
    let seed = 7;
    for (let at = 0; at < width * height; at += 1) {
      seed = (seed * 1_103_515_245 + 12_345) & 0x7fffffff;
      const shade = (seed >> 8) & 0xf0;
      data.set([shade, 255 - shade, (shade * 3) & 0xf0, 255], at * 4);
    }
    const read = decodeGif(encodeGif({ width, height, loop: 3, frames: [{ delayMs: 100, data }] }));
    expect(read.loop).toBe(3);
    expect(read.frames[0].data.equals(data)).toBe(true);
  });

  it('says nothing of looping when told to play once', () => {
    const data = frame(4, 4, BLACK, GREEN, 0);
    const read = decodeGif(
      encodeGif({ width: 4, height: 4, loop: null, frames: [{ delayMs: 10, data }] }),
    );
    expect(read.loop).toBeNull();
  });

  it('refuses what is not a GIF, an animation with no frame, and a frame of the wrong size', () => {
    expect(() => decodeGif(Buffer.from('not a gif at all'))).toThrow(/not a GIF/);
    expect(() => encodeGif({ width: 2, height: 2, frames: [] })).toThrow(/needs a frame/);
    expect(() =>
      encodeGif({ width: 2, height: 2, frames: [{ delayMs: 10, data: Buffer.alloc(4) }] }),
    ).toThrow(/size/);
  });
});

/**
 * The owner's own animation, where the clone has it: the status bar's mark until 2026-11-17,
 * when the mark began to be drawn from the icon (`status-logo.mjs`). A real GIF to read and write.
 */
const SOURCE = join(ROOT, 'images', 'freally-logo-gif-2.gif');

describe.skipIf(!existsSync(SOURCE))('⛔ the owner’s old status animation, a real GIF', () => {
  it('⛔ is read whole: 300 by 300, 39 frames, replaying for ever', () => {
    const logo = decodeGif(readFileSync(SOURCE));
    expect([logo.width, logo.height]).toEqual([300, 300]);
    expect(logo.frames).toHaveLength(39);
    expect(logo.loop).toBe(0);
    expect(logo.frames.every((each) => each.delayMs > 0)).toBe(true);
  });

  it('⛔ at the size it is drawn it is the same animation in a fraction of the bytes', () => {
    const source = readFileSync(SOURCE);
    const logo = decodeGif(source);
    const small = {
      width: 48,
      height: 48,
      loop: logo.loop,
      frames: logo.frames.map(({ delayMs, data }) => ({
        delayMs,
        data: resize({ width: logo.width, height: logo.height, data }, 48, 48).data,
      })),
    };
    const written = encodeGif(small);
    const read = decodeGif(written);
    expect(read.frames).toHaveLength(39);
    expect(read.loop).toBe(0);
    // ⚠ The same timing, frame for frame.
    expect(read.frames.map((each) => each.delayMs)).toEqual(
      logo.frames.map((each) => each.delayMs),
    );
    expect(written.length).toBeLessThan(source.length / 8);
  });
});
