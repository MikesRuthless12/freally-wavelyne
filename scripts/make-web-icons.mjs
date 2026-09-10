#!/usr/bin/env node
/**
 * ⛔⛔ **THE WEB ICON SET, FROM THE ONE SOURCE ARTWORK.**
 *
 * ▶ `npx tauri icon` already produces every *desktop* size — `.ico`, `.icns`,
 * the Windows Store tiles — straight into `src-tauri/icons/`. ⚠ It does **not**
 * produce what a browser and a docs site ask for: a favicon at the four sizes
 * search engines and tabs actually request, an Apple touch icon, and a large
 * PNG for a hero and an Open Graph card.
 *
 * ⛔ **One source, and it is the same file the desktop icons come from.** The
 * failure this exists to prevent is a product whose tab icon and whose taskbar
 * icon are two different pictures because somebody exported them by hand, once,
 * eighteen months apart.
 *
 * ⚠ **No image dependency.** `scripts/lib/png.mjs` is this project's own decoder,
 * box-filter resizer and encoder — the same one `make-splash-assets.mjs` uses.
 * ▶ Adding `sharp` for eight resizes would put a native binary and its whole
 * dependency graph into `THIRD-PARTY-NOTICES.md` for work the tree can already
 * do.
 *
 * ⛔ **`favicon.ico` carries three sizes in one file**, because that is what an
 * `.ico` is for: Windows picks 48 for the desktop, browsers pick 32 for a tab
 * and 16 for a bookmark bar. A single-size `.ico` is upscaled by whichever
 * consumer wanted a different one, and it looks it.
 *
 * Run: `npm run icons:web`
 */

import { mkdirSync, writeFileSync } from 'node:fs';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { decodePng, encodePng, resize } from './lib/png.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, '..');

/** ⚠ The one source. Change this and every size below follows. */
const SOURCE = join(ROOT, 'images', 'icon-main.png');

/**
 * ⛔ **Served at the site root**, which is what a browser assumes: a bare
 * request for `/favicon.ico` arrives whether or not any HTML links to one.
 * ▶ Vite copies `public/` to the root of the build with no configuration.
 */
const OUT = join(ROOT, 'public');

/**
 * ⚠ **The sizes, and why each one is here.**
 *
 * | 16, 32, 48 | inside `favicon.ico` — bookmark bar, tab, Windows desktop |
 * | 32, 48, 96, 192 | the PNG favicons a docs site declares explicitly |
 * | 180 | `apple-touch-icon`, the size iOS asks for when a page is saved |
 * | 512 | the hero, the Open Graph card, and a PWA manifest if one ever lands |
 */
const PNG_SIZES = [32, 48, 96, 180, 192, 512];
const ICO_SIZES = [16, 32, 48];

function main() {
  const source = decodePng(readFileSync(SOURCE));
  if (source.width !== source.height) {
    process.stderr.write(
      `\n⛔ THE SOURCE ICON IS NOT SQUARE — ${source.width}×${source.height}.\n` +
        'Every consumer below assumes a square, and a non-square one is\n' +
        'silently squashed rather than refused. Crop it first.\n',
    );
    process.exit(1);
  }

  mkdirSync(OUT, { recursive: true });

  const made = [];
  for (const size of PNG_SIZES) {
    const name = size === 180 ? 'apple-touch-icon.png' : `favicon-${size}.png`;
    const png = encodePng(resize(source, size, size));
    writeFileSync(join(OUT, name), png);
    made.push(`${name} (${size}×${size})`);
  }

  // ⚠ The large one keeps a name that says what it is for, not what size it is.
  writeFileSync(join(OUT, 'wavelyne-icon.png'), encodePng(resize(source, 512, 512)));
  made.push('wavelyne-icon.png (512×512)');

  writeFileSync(join(OUT, 'favicon.ico'), ico(source));
  made.push(`favicon.ico (${ICO_SIZES.join(', ')})`);

  process.stdout.write(`✔ web icons from ${SOURCE.replace(ROOT, '.')}\n`);
  for (const line of made) process.stdout.write(`   ${line}\n`);
}

/**
 * ⛔ **An `.ico` holding several PNGs.**
 *
 * ⚠ **PNG-in-ICO, not BMP.** Every browser and every Windows version since Vista
 * reads it, and the BMP form needs an upside-down bitmap plus a padded AND mask —
 * two things to get subtly wrong for a format nobody inspects by eye.
 *
 * ⚠ The header is little-endian throughout: `0, 1, count`, then one 16-byte
 * directory entry per image, then the payloads. A size of 256 is written as `0`,
 * which is the format's own convention — not reachable here, but writing it as
 * `size & 0xff` means a future 256 does not silently become a 0-pixel icon.
 */
function ico(source) {
  const images = ICO_SIZES.map((size) => encodePng(resize(source, size, size)));

  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0); // reserved
  header.writeUInt16LE(1, 2); // 1 = icon
  header.writeUInt16LE(images.length, 4);

  const directory = Buffer.alloc(16 * images.length);
  let offset = header.length + directory.length;
  images.forEach((png, index) => {
    const at = index * 16;
    const size = ICO_SIZES[index];
    directory.writeUInt8(size & 0xff, at + 0); // width, 0 means 256
    directory.writeUInt8(size & 0xff, at + 1); // height
    directory.writeUInt8(0, at + 2); // palette entries — none, it is truecolour
    directory.writeUInt8(0, at + 3); // reserved
    directory.writeUInt16LE(1, at + 4); // colour planes
    directory.writeUInt16LE(32, at + 6); // bits per pixel
    directory.writeUInt32LE(png.length, at + 8);
    directory.writeUInt32LE(offset, at + 12);
    offset += png.length;
  });

  return Buffer.concat([header, directory, ...images]);
}

main();
