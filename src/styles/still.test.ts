/**
 * ⛔⛔ **NOTHING MOVES WHILE IDLE** — TASK-679O, the fleet's rule (the owner, 2026-11-22, on
 * Freally File Manager: *"if it costs that much of the cpu core plus some gpu, let's ensure we
 * stop that as a global rule on all my apps"*). An app's window draws nothing while nothing
 * changes: no animation that never ends, no turning logo or wordmark.
 *
 * ▶ What it found here: the titlebar's wordmark turned for as long as the app was open (in the
 * stylesheet, and sixty steps a second through `Element.animate`), and the status strip's mark
 * was a GIF replaying for the whole session. TASK-679D had measured the two as most of the idle
 * window's cost (12.7 % of a core).
 *
 * ⚠ This holds the source; `scripts/make-splash-assets.test.mjs` holds the status mark's still.
 * The release app's idle window is held over CDP as well (`@shell.still-while-idle`,
 * `scripts/idle-probe.mjs`): every running animation, and every `requestAnimationFrame` caller
 * over two idle seconds.
 *
 * ⚠ The fleet's kits (cursor, plot, intro, EULA) are fixed in the kit, never here, so they are
 * not read.
 */

import { readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';

import { describe, expect, it } from 'vitest';

import { stripComments } from './tokens.parse';

const ROOT = process.cwd();
const SRC = join(ROOT, 'src');
const KITS = ['cursor-kit', 'plot-kit', 'intro-kit', 'eula-kit'];

/** Every file under `src/` with one of `endings`, the kits and the tests left out. */
function sources(endings: readonly string[]): string[] {
  const found: string[] = [];
  const walk = (dir: string): void => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) {
        if (dir === SRC && KITS.includes(entry.name)) continue;
        if (entry.name === 'test') continue;
        walk(path);
      } else if (
        endings.some((ending) => entry.name.endsWith(ending)) &&
        !/\.(test|spec)\.[tj]sx?$/.test(entry.name)
      ) {
        found.push(path);
      }
    }
  };
  walk(SRC);
  return found;
}

const where = (path: string): string => relative(ROOT, path).split(sep).join('/');

describe('⛔⛔ nothing moves while idle', () => {
  it('⛔ no stylesheet of the app’s own animates for ever', () => {
    const endless = sources(['.css']).flatMap((path) => {
      const css = stripComments(readFileSync(path, 'utf8'));
      return /\binfinite\b/.test(css) ? [where(path)] : [];
    });
    expect(endless, 'an animation that never ends keeps the window drawing').toEqual([]);
  });

  it('⛔ no script asks the page for an animation that never ends', () => {
    const endless = sources(['.ts', '.tsx']).flatMap((path) => {
      const text = readFileSync(path, 'utf8');
      return /iterations\s*:\s*Infinity/.test(text) ? [where(path)] : [];
    });
    expect(endless).toEqual([]);
  });

  it('⛔ the app shows no GIF: a GIF replays for ever and cannot be paused', () => {
    const gifs = sources(['.ts', '.tsx']).flatMap((path) => {
      const text = readFileSync(path, 'utf8');
      return /from\s+['"][^'"]+\.gif['"]/.test(text) ? [where(path)] : [];
    });
    expect(gifs).toEqual([]);
  });
});
