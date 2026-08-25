#!/usr/bin/env node
/**
 * Draws Ronin's application mark and writes `images/icon-source.png` (1024²).
 *
 * ⛔ **The splash artwork is not the icon.** `images/FreallyRoninSplashScreenLogo.png`
 * is a full-body figure at 1024×1536; cropped to a square and shrunk to the
 * 16 px a taskbar actually renders, it is mud. The mark is what survives that
 * shrink: the product's own line — *a dark studio with one blade of light in
 * it* — which is the same idea the splash, the cut wipe and `--blade` all carry.
 *
 * ⛔ Nothing borrowed (Build Philosophy §12). The mark is drawn here, from the
 * design tokens, by arithmetic. There is no traced logo, no icon-pack glyph and
 * no font in it — which is also why it is generated rather than checked in as a
 * binary somebody would have to take on trust.
 *
 * ⚠ Deliberately dependency-free: `zlib` and `Buffer` only. An icon generator
 * that needs a native image library is a step that breaks on somebody's machine
 * on the day they need it.
 *
 * Run: `node scripts/generate-icon.mjs`, then `npx tauri icon images/icon-source.png`
 */

import { deflateSync } from 'node:zlib';
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const SIZE = 1024;
const OUT = join(dirname(fileURLToPath(import.meta.url)), '..', 'images', 'icon-source.png');

// ── The palette, from src/styles/tokens.css ─────────────────────────────────
// ⚠ Copied rather than imported: this script runs before any bundler and CSS
// custom properties are not readable from Node. If tokens.css changes, this is
// the second place to change — which is why the icon test asserts the values.
const SURFACE = [0x14, 0x16, 0x1c]; // --color-surface
const BG = [0x0b, 0x0c, 0x10]; // --color-bg
const BORDER = [0x26, 0x2b, 0x36]; // --color-border
const PRIMARY = [0xa8, 0x55, 0xf7]; // --color-primary
const BLADE = [0xe8, 0xea, 0xf0]; // --blade

const clamp01 = (v) => (v < 0 ? 0 : v > 1 ? 1 : v);
const mix = (a, b, t) => a.map((c, i) => c + (b[i] - c) * clamp01(t));

/** Smooth 0→1 across `edge` units, for one-pixel antialiasing. */
const coverage = (distance, edge = 1) => clamp01(0.5 - distance / edge);

/** Signed distance to a rounded square centred on the canvas. */
function roundedSquare(x, y, half, radius) {
  const dx = Math.abs(x) - (half - radius);
  const dy = Math.abs(y) - (half - radius);
  const ox = Math.max(dx, 0);
  const oy = Math.max(dy, 0);
  return Math.hypot(ox, oy) + Math.min(Math.max(dx, dy), 0) - radius;
}

/**
 * Signed distance to a tapering stroke from `a` to `b`, plus how far along it
 * the nearest point is (0 at the hilt, 1 at the tip).
 */
function blade(x, y, a, b, widthAtHilt, widthAtTip) {
  const abx = b[0] - a[0];
  const aby = b[1] - a[1];
  const apx = x - a[0];
  const apy = y - a[1];
  const t = clamp01((apx * abx + apy * aby) / (abx * abx + aby * aby));
  const cx = a[0] + abx * t;
  const cy = a[1] + aby * t;
  // ⚠ The taper is quadratic, not linear: a linear taper reads as a wedge at
  // 16 px, a quadratic one still reads as a blade.
  const width = widthAtHilt + (widthAtTip - widthAtHilt) * t * t;
  return { distance: Math.hypot(x - cx, y - cy) - width, t };
}

const pixels = Buffer.alloc(SIZE * SIZE * 4);
const half = SIZE / 2;

// The stroke runs lower-left to upper-right, at the angle of the cut wipe.
const HILT = [-SIZE * 0.3, SIZE * 0.32];
const TIP = [SIZE * 0.33, -SIZE * 0.31];

for (let py = 0; py < SIZE; py += 1) {
  for (let px = 0; px < SIZE; px += 1) {
    const x = px + 0.5 - half;
    const y = py + 0.5 - half;

    // ── The ground: a rounded square, lit slightly from the top ──────────
    const groundDistance = roundedSquare(x, y, half - 8, SIZE * 0.18);
    const groundAlpha = coverage(groundDistance, 2);
    let colour = mix(SURFACE, BG, (y + half) / SIZE);

    // A one-pixel rim so the icon has an edge on a dark taskbar too.
    const rim = coverage(Math.abs(groundDistance + 3) - 1.5, 2);
    colour = mix(colour, BORDER, rim * 0.9);

    // ── The blade ────────────────────────────────────────────────────────
    const { distance, t } = blade(x, y, HILT, TIP, SIZE * 0.031, SIZE * 0.004);
    // Purple at the hilt running to near-white at the tip: the same two
    // colours as --color-primary and --blade, in the same order as the cut.
    const bladeColour = mix(PRIMARY, BLADE, t * t);

    // The glow reaches about a fifth of the canvas and falls off fast, so it
    // survives a downscale to 32 px as a halo rather than as a grey smear.
    const glow = Math.exp(-Math.max(distance, 0) / (SIZE * 0.045)) * 0.55;
    colour = mix(colour, PRIMARY, glow * groundAlpha);
    colour = mix(colour, bladeColour, coverage(distance, 1.6) * groundAlpha);

    const offset = (py * SIZE + px) * 4;
    pixels[offset] = Math.round(colour[0]);
    pixels[offset + 1] = Math.round(colour[1]);
    pixels[offset + 2] = Math.round(colour[2]);
    pixels[offset + 3] = Math.round(groundAlpha * 255);
  }
}

// ── PNG container ───────────────────────────────────────────────────────────
function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length, 0);
  const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body), 0);
  return Buffer.concat([length, body, crc]);
}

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

// PNG wants a filter byte in front of every scanline. Filter 0 (none) keeps
// this readable; deflate does the compressing.
const raw = Buffer.alloc(SIZE * (SIZE * 4 + 1));
for (let y = 0; y < SIZE; y += 1) {
  raw[y * (SIZE * 4 + 1)] = 0;
  pixels.copy(raw, y * (SIZE * 4 + 1) + 1, y * SIZE * 4, (y + 1) * SIZE * 4);
}

const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(SIZE, 0);
ihdr.writeUInt32BE(SIZE, 4);
ihdr[8] = 8; // bit depth
ihdr[9] = 6; // colour type: RGBA
ihdr[10] = 0; // deflate
ihdr[11] = 0; // adaptive filtering
ihdr[12] = 0; // no interlace

writeFileSync(
  OUT,
  Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]),
);

process.stdout.write(`wrote ${OUT} (${SIZE}x${SIZE})\n`);
