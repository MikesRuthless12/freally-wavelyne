/**
 * A PNG codec in about two hundred lines, and a resampler beside it.
 *
 * ⚠ **Deliberately dependency-free**, for the same reason
 * `scripts/generate-icon.mjs` is: `sharp` and its friends are native modules
 * that need a prebuilt binary for the platform, and an asset pipeline that
 * cannot run on somebody's machine is an asset pipeline that gets skipped on
 * the day it matters. `zlib` and `Buffer` are in Node already.
 *
 * ⛔ It supports exactly what this repository's own artwork is — 8-bit,
 * non-interlaced, RGB or RGBA — and **throws by name on anything else** rather
 * than guessing. A codec that silently mis-reads a 16-bit or interlaced file
 * produces garbage that looks like an art problem.
 */

import { deflateSync, inflateSync } from 'node:zlib';

const SIGNATURE = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

const CRC_TABLE = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

function crc32(buffer) {
  let c = 0xffffffff;
  for (const byte of buffer) c = CRC_TABLE[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

/** Paeth's predictor, from the PNG specification. */
function paeth(a, b, c) {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  if (pa <= pb && pa <= pc) return a;
  return pb <= pc ? b : c;
}

/**
 * Decodes a PNG to straight (non-premultiplied) RGBA.
 *
 * @returns {{width: number, height: number, data: Buffer}}
 */
export function decodePng(buffer) {
  if (!buffer.subarray(0, 8).equals(SIGNATURE)) throw new Error('not a PNG');

  let width = 0;
  let height = 0;
  let colourType = -1;
  const idat = [];

  let offset = 8;
  while (offset < buffer.length) {
    const length = buffer.readUInt32BE(offset);
    const type = buffer.subarray(offset + 4, offset + 8).toString('latin1');
    const body = buffer.subarray(offset + 8, offset + 8 + length);

    if (type === 'IHDR') {
      width = body.readUInt32BE(0);
      height = body.readUInt32BE(4);
      const depth = body[8];
      colourType = body[9];
      const interlace = body[12];
      if (depth !== 8) throw new Error(`only 8-bit PNGs are supported, this one is ${depth}-bit`);
      if (interlace !== 0) throw new Error('interlaced PNGs are not supported');
      if (colourType !== 2 && colourType !== 6) {
        throw new Error(`only RGB and RGBA PNGs are supported, colour type ${colourType} is not`);
      }
    } else if (type === 'IDAT') {
      idat.push(body);
    } else if (type === 'IEND') {
      break;
    }
    // ⚠ 12 = 4 length + 4 type + 4 CRC. Chunks we do not know about (this
    // artwork carries a `caBX`) are skipped by the same arithmetic.
    offset += 12 + length;
  }

  if (width === 0 || height === 0) throw new Error('the PNG has no IHDR');

  const channels = colourType === 6 ? 4 : 3;
  const stride = width * channels;
  const raw = inflateSync(Buffer.concat(idat));
  const out = Buffer.alloc(height * stride);

  let read = 0;
  for (let y = 0; y < height; y += 1) {
    const filter = raw[read];
    read += 1;
    const line = y * stride;
    const previous = line - stride;
    for (let i = 0; i < stride; i += 1) {
      const x = raw[read + i];
      const a = i >= channels ? out[line + i - channels] : 0;
      const b = y > 0 ? out[previous + i] : 0;
      const c = y > 0 && i >= channels ? out[previous + i - channels] : 0;
      let value;
      switch (filter) {
        case 0:
          value = x;
          break;
        case 1:
          value = x + a;
          break;
        case 2:
          value = x + b;
          break;
        case 3:
          value = x + ((a + b) >> 1);
          break;
        case 4:
          value = x + paeth(a, b, c);
          break;
        default:
          throw new Error(`unknown PNG filter ${filter} on row ${y}`);
      }
      out[line + i] = value & 0xff;
    }
    read += stride;
  }

  if (channels === 4) return { width, height, data: out };

  // Widen RGB to RGBA so every caller sees one shape.
  const rgba = Buffer.alloc(width * height * 4);
  for (let i = 0, j = 0; i < out.length; i += 3, j += 4) {
    rgba[j] = out[i];
    rgba[j + 1] = out[i + 1];
    rgba[j + 2] = out[i + 2];
    rgba[j + 3] = 255;
  }
  return { width, height, data: rgba };
}

function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length, 0);
  const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body), 0);
  return Buffer.concat([length, body, crc]);
}

/**
 * Encodes straight RGBA as a PNG, choosing a filter per scanline.
 *
 * ⚠ **Adaptive filtering, not a fixed one.** PNG lets every row pick one of
 * five predictors, and the choice is most of what separates a well-compressed
 * PNG from a large one — photographic artwork with a fixed filter came out at
 * 1.3 MB where the same pixels with per-row selection are a third of that, and
 * those bytes are on the application's cold-start path.
 *
 * The heuristic is the one the PNG specification itself suggests: encode the row
 * five ways, keep the one whose bytes sum smallest when read as signed values.
 * It is not optimal and it is not close to slow.
 */
export function encodePng({ width, height, data }) {
  const stride = width * 4;
  const rows = [];

  // Two scratch buffers for the whole image rather than five per scanline. The
  // four losing candidates were being allocated and zero-filled only to be
  // thrown away, on every row of every asset.
  const candidate = Buffer.allocUnsafe(stride + 1);
  const winner = Buffer.allocUnsafe(stride + 1);

  for (let y = 0; y < height; y += 1) {
    const line = y * stride;
    const previous = line - stride;
    let bestScore = Infinity;

    for (let filter = 0; filter < 5; filter += 1) {
      candidate[0] = filter;
      let score = 0;
      for (let i = 0; i < stride; i += 1) {
        const left = i >= 4 ? data[line + i - 4] : 0;
        const up = y > 0 ? data[previous + i] : 0;
        const upLeft = y > 0 && i >= 4 ? data[previous + i - 4] : 0;
        // Inlined rather than dispatched through a table of closures: this runs
        // once per byte per filter, five times per byte of the image.
        let predicted;
        switch (filter) {
          case 1:
            predicted = left;
            break;
          case 2:
            predicted = up;
            break;
          case 3:
            predicted = (left + up) >> 1;
            break;
          case 4:
            predicted = paeth(left, up, upLeft);
            break;
          default:
            predicted = 0;
        }
        const value = (data[line + i] - predicted) & 0xff;
        candidate[i + 1] = value;
        // Signed magnitude: a byte of 250 is −6, and a row of small negatives
        // compresses as well as a row of small positives.
        score += value < 128 ? value : 256 - value;
      }
      if (score < bestScore) {
        bestScore = score;
        candidate.copy(winner);
      }
    }

    // Copied out: `winner` is reused by the next row.
    rows.push(Buffer.from(winner));
  }

  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // colour type: RGBA
  ihdr[10] = 0; // deflate
  ihdr[11] = 0; // adaptive filtering
  ihdr[12] = 0; // no interlace

  return Buffer.concat([
    SIGNATURE,
    chunk('IHDR', ihdr),
    chunk('IDAT', deflateSync(Buffer.concat(rows), { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/**
 * Area-average resampling.
 *
 * ⛔ **Premultiplied.** Averaging straight RGBA across an edge mixes the colour
 * of fully transparent pixels into the result — and a transparent pixel's RGB
 * is undefined, usually black. That is the dark fringe every hand-rolled
 * resizer produces around a cut-out, and it is the single most visible defect
 * in a downscaled icon.
 *
 * ⚠ Area-average, not bilinear: for a large downscale bilinear samples a few
 * source pixels and throws the rest away, which aliases fine detail like a
 * blade edge into sparkle. Averaging the whole footprint is what a photo
 * editor's "bicubic sharper" approximates.
 */
export function resize(image, width, height) {
  const out = Buffer.alloc(width * height * 4);
  const scaleX = image.width / width;
  const scaleY = image.height / height;

  for (let y = 0; y < height; y += 1) {
    const y0 = Math.floor(y * scaleY);
    const y1 = Math.max(y0 + 1, Math.ceil((y + 1) * scaleY));
    for (let x = 0; x < width; x += 1) {
      const x0 = Math.floor(x * scaleX);
      const x1 = Math.max(x0 + 1, Math.ceil((x + 1) * scaleX));

      let r = 0;
      let g = 0;
      let b = 0;
      let a = 0;
      let count = 0;
      // Hoisted: both bounds are invariant for the whole footprint, and this
      // is the innermost loop of the downscale.
      const syEnd = Math.min(y1, image.height);
      const sxEnd = Math.min(x1, image.width);
      for (let sy = y0; sy < syEnd; sy += 1) {
        for (let sx = x0; sx < sxEnd; sx += 1) {
          const i = (sy * image.width + sx) * 4;
          const alpha = image.data[i + 3] / 255;
          r += image.data[i] * alpha;
          g += image.data[i + 1] * alpha;
          b += image.data[i + 2] * alpha;
          a += alpha;
          count += 1;
        }
      }

      const o = (y * width + x) * 4;
      if (a > 0) {
        // Back to straight alpha: divide the colour by the alpha it was
        // weighted by, not by the sample count.
        out[o] = Math.round(r / a);
        out[o + 1] = Math.round(g / a);
        out[o + 2] = Math.round(b / a);
      }
      out[o + 3] = Math.round((a / count) * 255);
    }
  }

  return { width, height, data: out };
}
