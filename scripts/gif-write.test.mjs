import { describe, expect, it } from 'vitest';

import {
  COLOURS,
  UNCHANGED,
  delays,
  encodeGif,
  lzw,
  medianCut,
  nearestIn,
  readBmp,
} from './gif-write.mjs';

/**
 * ⛔ **What `gif-write.mjs` writes, read back by a decoder that shares nothing
 * with it** — the GIF89a LZW as a decoder reads it: one entry added per code
 * after a clear's first, the width grown when the table reaches the next power
 * of two, never past twelve bits. ⚠ Strict: a code that needs a bit past the
 * data is an error, not an end, so an end code written too narrow is found.
 */
function unlzw(blocks) {
  const data = [];
  let at = 0;
  for (;;) {
    const length = blocks[at++];
    if (length === undefined) throw new Error('the sub-blocks ran out before their terminator');
    if (length === 0) break;
    for (let k = 0; k < length; k++) data.push(blocks[at++]);
  }
  if (at !== blocks.length) throw new Error(`${blocks.length - at} bytes after the terminator`);
  const CLEAR = 256;
  const END = 257;
  let size = 9;
  let next = 258;
  let table = [];
  const reset = () => {
    table = Array.from({ length: 256 }, (_, c) => [c]);
    size = 9;
    next = 258;
  };
  reset();
  let bit = 0;
  const read = () => {
    if (bit + size > data.length * 8) {
      throw new Error(`a ${size}-bit code needs bits past the data (at bit ${bit})`);
    }
    let code = 0;
    for (let b = 0; b < size; b++, bit++) code |= ((data[bit >> 3] >> (bit & 7)) & 1) << b;
    return code;
  };
  const out = [];
  let previous = null;
  for (;;) {
    const code = read();
    if (code === CLEAR) {
      reset();
      previous = null;
      continue;
    }
    if (code === END) break;
    let entry;
    if (code < next && table[code] !== undefined) entry = table[code];
    else if (code === next && previous !== null) entry = [...previous, previous[0]];
    else throw new Error(`code ${code} with ${next} entries`);
    out.push(...entry);
    if (previous !== null && next < 4096) table[next++] = [...previous, entry[0]];
    if (next === 1 << size && size < 12) size++;
    previous = entry;
  }
  // ⚠ Whatever follows the end code is padding: zeros, within the last byte.
  if (Math.ceil(bit / 8) !== data.length) {
    throw new Error(`${data.length - Math.ceil(bit / 8)} whole bytes after the end code`);
  }
  return out;
}

/** A de Bruijn sequence of order 2 over `k` symbols: no two consecutive pairs alike. */
function deBruijn(k) {
  const a = [0, 0, 0];
  const seq = [];
  const db = (t, p) => {
    if (t > 2) {
      if (2 % p === 0) for (let j = 1; j <= p; j++) seq.push(a[j]);
      return;
    }
    a[t] = a[t - p];
    db(t + 1, p);
    for (let j = a[t - p] + 1; j < k; j++) {
      a[t] = j;
      db(t + 1, t);
    }
  };
  db(1, 1);
  return seq;
}

/** A seeded stream of numbers in [0, 1): the same test every run. */
function seeded(seed) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** A frame of `width` × `height` from a colour per pixel. */
function frameOf(width, height, colourAt) {
  const rgb = new Uint8Array(width * height * 3);
  for (let i = 0; i < width * height; i++) rgb.set(colourAt(i), i * 3);
  return { width, height, rgb };
}

/** The blocks of a GIF, walked: its size, palette, loop and each frame's indices. */
function readGif(buffer) {
  const b = Buffer.from(buffer);
  expect(b.toString('latin1', 0, 6)).toBe('GIF89a');
  const width = b.readUInt16LE(6);
  const height = b.readUInt16LE(8);
  expect(b[10]).toBe(0xf7);
  const palette = b.subarray(13, 13 + 768);
  let at = 13 + 768;
  let loops = false;
  const frames = [];
  let control = null;
  for (;;) {
    const kind = b[at];
    if (kind === 0x3b) {
      at += 1;
      break;
    }
    if (kind === 0x21) {
      const label = b[at + 1];
      at += 2;
      const blocks = [];
      while (b[at] !== 0) {
        blocks.push(b.subarray(at + 1, at + 1 + b[at]));
        at += 1 + b[at];
      }
      at += 1;
      if (label === 0xff && blocks[0].toString('latin1') === 'NETSCAPE2.0') {
        loops = blocks[1][0] === 1 && blocks[1].readUInt16LE(1) === 0;
      }
      if (label === 0xf9) {
        const [packed, d0, d1, transparent] = blocks[0];
        control = { disposal: (packed >> 2) & 7, transparent: packed & 1, delay: d0 | (d1 << 8) };
        control.index = transparent;
      }
      continue;
    }
    if (kind === 0x2c) {
      expect(b.readUInt16LE(at + 5)).toBe(width);
      expect(b.readUInt16LE(at + 7)).toBe(height);
      at += 10;
      expect(b[at]).toBe(8);
      at += 1;
      const start = at;
      while (b[at] !== 0) at += 1 + b[at];
      at += 1;
      frames.push({ control, indices: unlzw(b.subarray(start, at)) });
      control = null;
      continue;
    }
    throw new Error(`an unknown block 0x${kind.toString(16)} at ${at}`);
  }
  expect(at).toBe(b.length);
  return { width, height, palette, loops, frames };
}

describe('the LZW', () => {
  it('reads back what it wrote, for runs, noise and an empty frame', () => {
    const random = seeded(7);
    const cases = [
      [],
      [5],
      [3, 3, 3, 3, 3, 3, 3, 3],
      Array.from({ length: 5000 }, (_, i) => (i >> 6) % 7),
      Array.from({ length: 30_000 }, () => Math.floor(random() * 255)),
      Array.from({ length: 30_000 }, () => Math.floor(random() * 3)),
    ];
    for (const indices of cases) expect(unlzw(lzw(indices))).toEqual(indices);
  });

  it('cuts its sub-blocks at 255 bytes and ends them with a zero', () => {
    const random = seeded(11);
    const blocks = lzw(Array.from({ length: 4000 }, () => Math.floor(random() * 255)));
    let at = 0;
    while (blocks[at] !== 0) {
      expect(blocks[at]).toBeLessThanOrEqual(255);
      at += 1 + blocks[at];
    }
    expect(at).toBe(blocks.length - 1);
  });

  it('⛔ writes the end code at the width the decoder reads it at, past five clears', () => {
    // ▶ Every pair new, so every pixel is a code: a clear each 3,839 codes, and
    // after the fifth, 254 adds leave the table at exactly 512. The decoder's
    // last add widens it to 10 bits before the end code, and here the end code
    // finishes on a byte boundary, so no padding bit stands in for the tenth.
    const indices = deBruijn(255).slice(0, 5 * 3839 + 255);
    expect(unlzw(lzw(indices))).toEqual(indices);
  });

  it('⛔ never writes a code the table does not hold (the clear at 4,096 entries)', () => {
    const indices = deBruijn(255).slice(0, 4096 + 300);
    expect(unlzw(lzw(indices))).toEqual(indices);
  });
});

describe('the palette', () => {
  it('holds a few colours exactly, and maps each pixel to its own', () => {
    const colours = [
      [11, 14, 11],
      [121, 217, 32],
      [240, 244, 238],
    ];
    const frame = frameOf(30, 10, (i) => colours[i % 3]);
    const { palette, colours: count } = medianCut([frame]);
    expect(count).toBeLessThanOrEqual(COLOURS);
    const indexOf = nearestIn(palette, count);
    for (const [r, g, b] of colours) {
      const p = indexOf(r, g, b);
      expect([palette[p * 3], palette[p * 3 + 1], palette[p * 3 + 2]]).toEqual([r, g, b]);
    }
  });

  it('never gives a colour the index that means "unchanged"', () => {
    const random = seeded(3);
    const frame = frameOf(64, 64, () => [
      Math.floor(random() * 256),
      Math.floor(random() * 256),
      Math.floor(random() * 256),
    ]);
    const { palette, colours } = medianCut([frame]);
    expect(colours).toBe(COLOURS);
    const indexOf = nearestIn(palette, colours);
    for (let i = 0; i < 64 * 64; i++) {
      const p = indexOf(frame.rgb[i * 3], frame.rgb[i * 3 + 1], frame.rgb[i * 3 + 2]);
      expect(p).toBeLessThan(UNCHANGED);
    }
  });

  it('picks the nearest colour by the eye’s weights', () => {
    const palette = new Uint8Array(256 * 3);
    palette.set([0, 0, 0, 255, 255, 255, 0, 200, 0], 0);
    const indexOf = nearestIn(palette, 3);
    expect(indexOf(10, 10, 10)).toBe(0);
    expect(indexOf(250, 240, 250)).toBe(1);
    expect(indexOf(30, 180, 20)).toBe(2);
  });
});

describe('the GIF', () => {
  it('delays add up to the clip’s length', () => {
    const waits = delays(15, 15);
    expect(waits.reduce((a, b) => a + b, 0)).toBe(100);
    expect(new Set(waits)).toEqual(new Set([6, 7]));
  });

  it('⛔ loops for ever, and leaves each unchanged pixel transparent over the frame before', () => {
    const still = frameOf(8, 4, (i) => (i < 16 ? [11, 14, 11] : [121, 217, 32]));
    const moved = frameOf(8, 4, (i) =>
      i === 5 ? [240, 244, 238] : still.rgb.subarray(i * 3, i * 3 + 3),
    );
    const gif = readGif(encodeGif([still, moved, moved], 15));
    expect(gif.loops).toBe(true);
    expect([gif.width, gif.height]).toEqual([8, 4]);
    expect(gif.frames).toHaveLength(3);
    for (const frame of gif.frames) {
      expect(frame.control).toMatchObject({ disposal: 1, transparent: 1, index: UNCHANGED });
      expect(frame.indices).toHaveLength(32);
    }
    expect(gif.frames[0].indices.every((p) => p !== UNCHANGED)).toBe(true);
    // the second frame changed one pixel; the third none
    expect(gif.frames[1].indices.filter((p) => p !== UNCHANGED)).toHaveLength(1);
    expect(gif.frames[1].indices[5]).not.toBe(UNCHANGED);
    expect(gif.frames[2].indices.every((p) => p === UNCHANGED)).toBe(true);
    // composed, the frames are the pictures
    const shown = [...gif.frames[0].indices];
    for (const frame of gif.frames.slice(1))
      frame.indices.forEach((p, i) => {
        if (p !== UNCHANGED) shown[i] = p;
      });
    const colourOf = (p) => [...gif.palette.subarray(p * 3, p * 3 + 3)];
    expect(colourOf(shown[5])).toEqual([240, 244, 238]);
    expect(colourOf(shown[0])).toEqual([11, 14, 11]);
    expect(colourOf(shown[31])).toEqual([121, 217, 32]);
  });

  it('refuses frames of different sizes, none at all, and no frame rate', () => {
    expect(() => encodeGif([], 15)).toThrow(/no frames/);
    expect(() =>
      encodeGif([frameOf(2, 2, () => [0, 0, 0]), frameOf(3, 2, () => [0, 0, 0])], 15),
    ).toThrow(/3×2 frame/);
    expect(() => encodeGif([frameOf(2, 2, () => [0, 0, 0])], 0)).toThrow(/frame rate/);
  });
});

describe('the BMP reader', () => {
  /** A 24-bit BMP, bottom-up unless `topDown`. */
  function bmp(width, height, colourAt, topDown = false) {
    const stride = Math.ceil((width * 3) / 4) * 4;
    const b = Buffer.alloc(54 + stride * height);
    b.write('BM', 0, 'latin1');
    b.writeUInt32LE(b.length, 2);
    b.writeUInt32LE(54, 10);
    b.writeUInt32LE(40, 14);
    b.writeInt32LE(width, 18);
    b.writeInt32LE(topDown ? -height : height, 22);
    b.writeUInt16LE(1, 26);
    b.writeUInt16LE(24, 28);
    for (let y = 0; y < height; y++) {
      const row = topDown ? y : height - 1 - y;
      for (let x = 0; x < width; x++) {
        const [r, g, bl] = colourAt(x, y);
        const at = 54 + row * stride + x * 3;
        b[at] = bl;
        b[at + 1] = g;
        b[at + 2] = r;
      }
    }
    return b;
  }

  it('reads either way up, its rows padded to four bytes, as top-down RGB', () => {
    const colourAt = (x, y) => [x * 40, y * 60, 7];
    for (const topDown of [false, true]) {
      const { width, height, rgb } = readBmp(bmp(3, 2, colourAt, topDown));
      expect([width, height]).toEqual([3, 2]);
      expect([...rgb]).toEqual([0, 0, 7, 40, 0, 7, 80, 0, 7, 0, 60, 7, 40, 60, 7, 80, 60, 7]);
    }
  });

  it('refuses what is not a 24- or 32-bit BMP', () => {
    expect(() => readBmp(Buffer.from('PNG...........................................'))).toThrow(
      /not a BMP/,
    );
    const eight = bmp(1, 1, () => [0, 0, 0]);
    eight.writeUInt16LE(8, 28);
    expect(() => readBmp(eight, 'f_0001.bmp')).toThrow(/f_0001\.bmp: 8 bits a pixel/);
  });
});
