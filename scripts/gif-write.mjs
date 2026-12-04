#!/usr/bin/env node
/**
 * ⛔ **A looping GIF of a promo clip's drop, with no dependencies** (TASK-679B:
 * *"GIFs of each clip's opening as well, where the tools allow"*).
 *
 *   node scripts/gif-write.mjs <frames dir> <out.gif> <fps>
 *
 * ▶ Freally MIDI Master's tool (2026-11-14), ported: `scripts/gif-frames.py`
 * cuts the frames out of the finished MP4 with Blender's own FFmpeg (BMP, 960
 * wide, 15 fps, 12 s from two seconds before the drop), and this writes them.
 * `npm run promo` runs both.
 *
 * - **One palette for the whole clip**: median cut over a sample of every
 *   frame, 255 colours. Index 255 is kept for "unchanged".
 * - **Every pixel that did not change from the frame before is transparent**
 *   (disposal 1: each frame is left in place), so a still interface costs
 *   almost nothing.
 * - **LZW as GIF89a writes it**, minimum code size 8.
 *
 * ⚠ **Its parts are exported**, so `scripts/gif-write.test.mjs` decodes what
 * they write with a decoder of its own. ▶ That test found one thing the copy
 * carried (2026-11-14): when the last code before the end left the table at
 * exactly a power of two, the end code was written one bit short of the width
 * a decoder reads it at. A padding bit hid it in all but one case in eight;
 * `lzw` now widens before the end code as a decoder does.
 */

import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

/** The palette index that means "as the frame before" (each frame's transparent index). */
export const UNCHANGED = 255;

/** How many colours a palette holds: every index but {@link UNCHANGED}. */
export const COLOURS = 255;

/**
 * A 24- or 32-bit BMP as top-down RGB.
 *
 * @param {Uint8Array} bytes the whole file
 * @param {string} [name] for the error
 * @returns {{ width: number, height: number, rgb: Uint8Array }}
 */
export function readBmp(bytes, name = 'frame') {
  const b = Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (b.toString('latin1', 0, 2) !== 'BM') throw new Error(`${name}: not a BMP`);
  const offset = b.readUInt32LE(10);
  const width = b.readInt32LE(18);
  const rawHeight = b.readInt32LE(22);
  const bpp = b.readUInt16LE(28);
  if (bpp !== 24 && bpp !== 32) throw new Error(`${name}: ${bpp} bits a pixel`);
  const height = Math.abs(rawHeight);
  const step = bpp / 8;
  const stride = Math.ceil((width * step) / 4) * 4;
  const rgb = new Uint8Array(width * height * 3);
  for (let y = 0; y < height; y++) {
    // ⚠ A positive height is bottom-up, BMP's default.
    const row = rawHeight > 0 ? height - 1 - y : y;
    let at = offset + row * stride;
    for (let x = 0; x < width; x++, at += step) {
      const o = (y * width + x) * 3;
      rgb[o] = b[at + 2];
      rgb[o + 1] = b[at + 1];
      rgb[o + 2] = b[at];
    }
  }
  return { width, height, rgb };
}

/**
 * ⛔ **One palette for every frame: median cut over a sample of them all.**
 *
 * ▶ The box with the widest channel (weighted by the square root of how many
 * samples it holds) is split at its median until there are `COLOURS` boxes or
 * none can split; each colour is its box's mean. About `budget` pixels are
 * sampled, spread evenly over every frame.
 *
 * @param {{ rgb: Uint8Array }[]} frames
 * @param {{ budget?: number }} [options]
 * @returns {{ palette: Uint8Array, colours: number }} `palette` is 256 RGB
 *   triples; only the first `colours` are used.
 */
export function medianCut(frames, { budget = 400_000 } = {}) {
  const pixels = frames.length === 0 ? 0 : frames[0].rgb.length / 3;
  const sample = [];
  const every = Math.max(1, Math.floor((pixels * frames.length) / budget));
  let k = 0;
  for (const frame of frames)
    for (let i = 0; i < pixels; i++, k++)
      if (k % every === 0)
        sample.push(frame.rgb[i * 3], frame.rgb[i * 3 + 1], frame.rgb[i * 3 + 2]);
  let boxes = [Int32Array.from({ length: sample.length / 3 }, (_, i) => i)];
  const range = (box) => {
    const lo = [255, 255, 255];
    const hi = [0, 0, 0];
    for (const i of box)
      for (let c = 0; c < 3; c++) {
        const v = sample[i * 3 + c];
        if (v < lo[c]) lo[c] = v;
        if (v > hi[c]) hi[c] = v;
      }
    return hi.map((h, c) => h - lo[c]);
  };
  while (boxes.length < COLOURS) {
    let best = -1;
    let bestSpan = 0;
    let bestChannel = 0;
    boxes.forEach((box, at) => {
      if (box.length < 2) return;
      const spans = range(box);
      const channel = spans.indexOf(Math.max(...spans));
      const span = spans[channel] * Math.sqrt(box.length);
      if (span > bestSpan) [best, bestSpan, bestChannel] = [at, span, channel];
    });
    if (best < 0) break;
    const box = Array.from(boxes[best]).sort(
      (a, b) => sample[a * 3 + bestChannel] - sample[b * 3 + bestChannel],
    );
    const half = box.length >> 1;
    boxes.splice(best, 1, Int32Array.from(box.slice(0, half)), Int32Array.from(box.slice(half)));
  }
  const palette = new Uint8Array(256 * 3);
  boxes.forEach((box, at) => {
    const sum = [0, 0, 0];
    for (const i of box) for (let c = 0; c < 3; c++) sum[c] += sample[i * 3 + c];
    for (let c = 0; c < 3; c++) palette[at * 3 + c] = Math.round(sum[c] / Math.max(1, box.length));
  });
  return { palette, colours: boxes.length };
}

/**
 * The nearest palette colour to (r, g, b), weighted 2:4:3 as the eye is, and
 * remembered at six bits a channel so a frame of one interface asks rarely.
 *
 * @param {Uint8Array} palette
 * @param {number} colours
 * @returns {(r: number, g: number, b: number) => number}
 */
export function nearestIn(palette, colours) {
  const nearest = new Int16Array(1 << 18).fill(-1);
  return (r, g, b) => {
    const key = ((r >> 2) << 12) | ((g >> 2) << 6) | (b >> 2);
    let hit = nearest[key];
    if (hit >= 0) return hit;
    let bestD = Infinity;
    for (let p = 0; p < colours; p++) {
      const dr = palette[p * 3] - r;
      const dg = palette[p * 3 + 1] - g;
      const db = palette[p * 3 + 2] - b;
      const d = 2 * dr * dr + 4 * dg * dg + 3 * db * db;
      if (d < bestD) [bestD, hit] = [d, p];
    }
    nearest[key] = hit;
    return hit;
  };
}

/**
 * ⛔ **GIF LZW of `indices`, minimum code size 8, as data sub-blocks** (each up
 * to 255 bytes behind its length, then a zero).
 *
 * ▶ A code is written at the width a decoder will read it at. A decoder adds
 * one table entry per code after the first, one behind this side, and widens
 * when its table reaches the next power of two; so the width here grows after
 * the add that takes the table past a power of two, and — ⛔ the fix this copy
 * carries — once more before the end code when the table stands exactly at
 * one, because the decoder's last add puts it there before it reads the end.
 * At 4096 entries the table is cleared, the clear written at twelve bits.
 *
 * @param {ArrayLike<number>} indices one palette index a pixel, each < 256
 * @returns {Buffer}
 */
export function lzw(indices) {
  const bytes = [];
  let acc = 0;
  let bits = 0;
  let size = 9;
  const emit = (code) => {
    acc |= code << bits;
    bits += size;
    while (bits >= 8) {
      bytes.push(acc & 0xff);
      acc >>>= 8;
      bits -= 8;
    }
  };
  const CLEAR = 256;
  const END = 257;
  const table = new Int16Array(4096 * 256).fill(-1);
  let next = 258;
  emit(CLEAR);
  if (indices.length > 0) {
    let prefix = indices[0];
    for (let i = 1; i < indices.length; i++) {
      const c = indices[i];
      const key = prefix * 256 + c;
      const found = table[key];
      if (found >= 0) {
        prefix = found;
        continue;
      }
      emit(prefix);
      if (next < 4096) {
        table[key] = next++;
        if (next > 1 << size && size < 12) size++;
      } else {
        emit(CLEAR);
        table.fill(-1);
        next = 258;
        size = 9;
      }
      prefix = c;
    }
    emit(prefix);
    // ⛔ The decoder adds its last entry on reading `prefix`, and widens when
    // that makes its table a power of two: the end code is read at that width.
    if (next === 1 << size && size < 12) size++;
  }
  emit(END);
  if (bits > 0) bytes.push(acc & 0xff);
  const blocks = [];
  for (let i = 0; i < bytes.length; i += 255) {
    const chunk = bytes.slice(i, i + 255);
    blocks.push(chunk.length, ...chunk);
  }
  blocks.push(0);
  return Buffer.from(blocks);
}

/**
 * Each frame's delay in hundredths of a second, rounded so the delays add up
 * to the clip's length: at 15 fps, 7, 7, 6, 7, 7, 6, …
 *
 * @param {number} count
 * @param {number} fps
 */
export function delays(count, fps) {
  return Array.from(
    { length: count },
    (_, n) => Math.round(((n + 1) * 100) / fps) - Math.round((n * 100) / fps),
  );
}

/**
 * ⛔ **The whole GIF**: the header and the global palette, the loop for ever,
 * then each frame — its unchanged pixels transparent — and the trailer.
 *
 * @param {{ width: number, height: number, rgb: Uint8Array }[]} frames all one size
 * @param {number} fps
 * @returns {Buffer}
 */
export function encodeGif(frames, fps) {
  if (frames.length === 0) throw new Error('no frames');
  if (!(fps > 0)) throw new Error(`a GIF needs a frame rate above zero, not ${fps}`);
  const { width, height } = frames[0];
  for (const frame of frames) {
    if (frame.width !== width || frame.height !== height) {
      throw new Error(`a ${frame.width}×${frame.height} frame among ${width}×${height} ones`);
    }
  }
  const pixels = width * height;
  const { palette, colours } = medianCut(frames);
  const indexOf = nearestIn(palette, colours);

  const parts = [];
  const head = Buffer.alloc(13);
  head.write('GIF89a', 0, 'latin1');
  head.writeUInt16LE(width, 6);
  head.writeUInt16LE(height, 8);
  head[10] = 0xf7; // a global table of 256 colours
  parts.push(head, Buffer.from(palette));
  parts.push(Buffer.from([0x21, 0xff, 0x0b, ...Buffer.from('NETSCAPE2.0'), 0x03, 0x01, 0, 0, 0]));

  const waits = delays(frames.length, fps);
  let previous = null;
  frames.forEach((frame, n) => {
    const indices = new Uint8Array(pixels);
    const actual = new Uint8Array(pixels);
    for (let i = 0; i < pixels; i++) {
      const p = indexOf(frame.rgb[i * 3], frame.rgb[i * 3 + 1], frame.rgb[i * 3 + 2]);
      actual[i] = p;
      indices[i] = previous && previous[i] === p ? UNCHANGED : p;
    }
    previous = actual;
    const delay = waits[n];
    // Leave each frame in place (disposal 1), its unchanged pixels transparent.
    parts.push(
      Buffer.from([0x21, 0xf9, 0x04, (1 << 2) | 1, delay & 0xff, delay >> 8, UNCHANGED, 0]),
    );
    const image = Buffer.alloc(10);
    image[0] = 0x2c;
    image.writeUInt16LE(width, 5);
    image.writeUInt16LE(height, 7);
    parts.push(image, Buffer.from([8]), lzw(indices));
  });
  parts.push(Buffer.from([0x3b]));
  return Buffer.concat(parts);
}

/** The command line: a folder of BMPs, in name order, into one GIF. */
function main() {
  const [dir, out, fpsArg] = process.argv.slice(2);
  const fps = Number(fpsArg);
  if (!dir || !out || !(fps > 0)) {
    console.error('usage: node scripts/gif-write.mjs <frames dir> <out.gif> <fps>');
    process.exit(2);
  }
  const files = readdirSync(dir)
    .filter((name) => name.toLowerCase().endsWith('.bmp'))
    .sort();
  if (files.length === 0) throw new Error(`no frames in ${dir}`);
  const frames = files.map((name) => readBmp(readFileSync(join(dir, name)), name));
  writeFileSync(out, encodeGif(frames, fps));
  const { width, height } = frames[0];
  console.log(
    `${out}: ${frames.length} frames, ${width}x${height}, ${(statSync(out).size / 1e6).toFixed(1)} MB`,
  );
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main();
}
