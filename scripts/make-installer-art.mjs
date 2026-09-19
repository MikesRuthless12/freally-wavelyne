#!/usr/bin/env node
/**
 * ⛔⛔ **THE ARTWORK INSIDE THE INSTALLER WIZARD, FROM THE ONE SOURCE ICON.**
 *
 * ▶ `bundle.icon`'s `.ico` is already the installer's *icon* — the one on the
 * `.exe` and in Add/Remove Programs. This writes the four **images** the wizard
 * itself draws, which are a different thing and were unset: NSIS's header strip
 * and welcome sidebar, and WiX's banner and dialog panel.
 *
 * ⛔ **BMP, and that is the format's requirement rather than a choice.** NSIS's
 * `MUI_HEADERIMAGE_BITMAP` and WiX's `WixUIBannerBmp` both load a device-
 * independent bitmap; handed a PNG they fail at *package* time, not at install
 * time, which is the slowest possible place to find out.
 *
 * ⛔ **And the sizes are not suggestions.** NSIS scales nothing: a header that
 * is not 150×57 is drawn at its own size and clipped, and a WiX banner that is
 * not 493×58 leaves the dialog's background showing beside it. They are written
 * here rather than trimmed by hand so that changing the source icon cannot put
 * them out of step.
 *
 * ⚠ **Dependency-free, like every other icon step here.** `scripts/lib/png.mjs`
 * decodes and resizes; the BMP writer below is forty lines because an
 * uncompressed 24-bit bitmap is a header and some rows. An artwork step that
 * needs a native image library is a step that breaks on the day it is needed.
 *
 * ```
 * npm run icons:installer
 * ```
 */

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT } from './lib/files.mjs';
import { decodePng, resize } from './lib/png.mjs';

const SOURCE = join(ROOT, 'images', 'icon-main.png');
const OUT = join(ROOT, 'packaging', 'installer');

/**
 * ⛔ The product's own ground, `--color-bg`, not a generic black.
 *
 * ⚠ The icon's artwork carries a green glow that fades to transparent at its
 * edge. Composited onto anything lighter than this the glow shows as a grey
 * halo — the exact defect `png.mjs`' resize comment is about, arriving from the
 * other direction.
 */
const GROUND = [0x0b, 0x0c, 0x10];

/** `--color-primary`. The hairline that says the wizard belongs to this product. */
const ACCENT = [0x91, 0xf0, 0x29];

/**
 * ⛔⛔ **EVERY SIZE HERE IS FIXED BY THE INSTALLER, NOT BY TASTE.**
 *
 * ▶ `fit` is how tall the icon is drawn inside the canvas, and `at` places it.
 * ⚠ WiX's dialog panel carries the wizard's *text* over its right two-thirds,
 * so its icon sits left of that; NSIS's sidebar has the text below, so its icon
 * sits high and centred.
 */
const ART = [
  { name: 'nsis-header.bmp', width: 150, height: 57, fit: 45, at: 'right', rule: false },
  { name: 'nsis-sidebar.bmp', width: 164, height: 314, fit: 124, at: 'top', rule: true },
  { name: 'wix-banner.bmp', width: 493, height: 58, fit: 46, at: 'right', rule: false },
  { name: 'wix-dialog.bmp', width: 493, height: 312, fit: 168, at: 'left', rule: true },
];

/**
 * An RGB canvas filled with the ground colour.
 *
 * ⚠ Three bytes per pixel, not four: a 24-bit BMP has no alpha channel at all,
 * which is why the icon is composited *onto* this rather than copied into it.
 */
function canvas(width, height) {
  const data = Buffer.alloc(width * height * 3);
  for (let i = 0; i < width * height; i += 1) {
    data[i * 3] = GROUND[0];
    data[i * 3 + 1] = GROUND[1];
    data[i * 3 + 2] = GROUND[2];
  }
  return { width, height, data };
}

/**
 * ⛔ **`over`, with straight alpha.** `resize` un-premultiplies before it
 * returns — see the end of `png.mjs` — so the colour here is the real colour
 * and the blend is the ordinary one. Compositing premultiplied data with this
 * formula darkens every soft edge, which on this icon is its entire glow.
 */
function drawOver(target, image, left, top) {
  for (let y = 0; y < image.height; y += 1) {
    const ty = top + y;
    if (ty < 0 || ty >= target.height) continue;
    for (let x = 0; x < image.width; x += 1) {
      const tx = left + x;
      if (tx < 0 || tx >= target.width) continue;

      const s = (y * image.width + x) * 4;
      const alpha = image.data[s + 3] / 255;
      if (alpha === 0) continue;

      const t = (ty * target.width + tx) * 3;
      for (let c = 0; c < 3; c += 1) {
        target.data[t + c] = Math.round(
          image.data[s + c] * alpha + target.data[t + c] * (1 - alpha),
        );
      }
    }
  }
}

/** A one-pixel accent rule along the bottom edge. */
function drawRule(target) {
  const y = target.height - 1;
  for (let x = 0; x < target.width; x += 1) {
    const t = (y * target.width + x) * 3;
    target.data[t] = ACCENT[0];
    target.data[t + 1] = ACCENT[1];
    target.data[t + 2] = ACCENT[2];
  }
}

/**
 * ⛔⛔ **A 24-BIT BMP: BOTTOM-UP, BGR, AND ROWS PADDED TO FOUR BYTES.**
 *
 * ⚠ All three are how the format is, and each is silent when wrong: a top-down
 * image loads upside down, BGR read as RGB swaps red and blue so the green mark
 * turns magenta, and an unpadded row shears the picture diagonally. ▶ None of
 * them fails to load, which is why they are written out one at a time here.
 */
function bmp({ width, height, data }) {
  const rowBytes = width * 3;
  const padding = (4 - (rowBytes % 4)) % 4;
  const pixelBytes = (rowBytes + padding) * height;

  const file = Buffer.alloc(14);
  file.write('BM', 0, 'ascii');
  file.writeUInt32LE(14 + 40 + pixelBytes, 2);
  file.writeUInt32LE(0, 6); // reserved
  file.writeUInt32LE(14 + 40, 10); // where the pixels start

  const info = Buffer.alloc(40);
  info.writeUInt32LE(40, 0); // BITMAPINFOHEADER
  info.writeInt32LE(width, 4);
  info.writeInt32LE(height, 8); // positive = bottom-up, which is the usual form
  info.writeUInt16LE(1, 12); // planes
  info.writeUInt16LE(24, 14); // bits per pixel
  info.writeUInt32LE(0, 16); // BI_RGB — uncompressed
  info.writeUInt32LE(pixelBytes, 20);
  info.writeInt32LE(2835, 24); // 72 dpi, in pixels per metre
  info.writeInt32LE(2835, 28);
  info.writeUInt32LE(0, 32); // palette entries — none
  info.writeUInt32LE(0, 36); // "all colours are important"

  const pixels = Buffer.alloc(pixelBytes);
  for (let y = 0; y < height; y += 1) {
    // ⚠ The last row of the image is the first row of the file.
    const source = (height - 1 - y) * width * 3;
    const target = y * (rowBytes + padding);
    for (let x = 0; x < width; x += 1) {
      pixels[target + x * 3] = data[source + x * 3 + 2]; // B
      pixels[target + x * 3 + 1] = data[source + x * 3 + 1]; // G
      pixels[target + x * 3 + 2] = data[source + x * 3]; // R
    }
  }

  return Buffer.concat([file, info, pixels]);
}

const source = decodePng(readFileSync(SOURCE));
if (source.width !== source.height) {
  process.stderr.write(
    `\n⛔ THE SOURCE ICON IS NOT SQUARE — ${source.width}×${source.height}.\n` +
      '   Every size below is a centre crop of a square; a rectangle would be\n' +
      '   stretched differently in each one.\n',
  );
  process.exit(1);
}

mkdirSync(OUT, { recursive: true });

for (const { name, width, height, fit, at, rule } of ART) {
  const target = canvas(width, height);
  const icon = resize(source, fit, fit);

  const margin = Math.round((height - fit) / 2);
  const left =
    at === 'right' ? width - fit - margin : at === 'left' ? margin : Math.round((width - fit) / 2);
  const top = at === 'top' ? Math.round(height * 0.08) : Math.round((height - fit) / 2);

  drawOver(target, icon, left, top);
  if (rule) drawRule(target);

  writeFileSync(join(OUT, name), bmp(target));
  process.stdout.write(`   ${name} (${width}×${height})\n`);
}

process.stdout.write(`✔ installer artwork from ${SOURCE.replace(ROOT, '.')}\n`);
