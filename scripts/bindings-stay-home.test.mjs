/**
 * ⛔⛔ **Every generated binding imports only its neighbours** — 425.5, 2026-11-04.
 *
 * ▶ ts-rs writes a type's dependencies with THEIR `export_to`, resolved from the crate being
 * exported. A `src-tauri` type carrying an `wavelyne-app` type wrote that type's file one folder
 * above the repository (`wavelyne-app`'s `../../../src/bindings/` read from `src-tauri`) and
 * imported it from there: `../../../src/bindings/FinalCheckState`. It compiled on the one machine
 * that had the stray folder and failed everywhere else (`ci:linux`'s TypeScript gate). ⚠ A file in
 * `src/bindings` imports `./X` and nothing else — the page's bindings are one folder.
 */
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

const DIR = join(import.meta.dirname, '..', 'src', 'bindings');

describe('src/bindings', () => {
  it('⛔ imports nothing from outside its own folder', () => {
    const strays = [];
    for (const name of readdirSync(DIR).filter((each) => each.endsWith('.ts'))) {
      const text = readFileSync(join(DIR, name), 'utf8');
      // Import lines only (ts-rs writes each on one line): a doc comment may quote "from" (AudioSource's does).
      for (const [, from] of text.matchAll(/^import\b[^\n]*\bfrom\s+"([^"]+)"/gm)) {
        if (!from.startsWith('./') || from.slice(2).includes('/')) strays.push(`${name} → ${from}`);
      }
    }
    expect(strays, 'a binding reaching outside src/bindings').toEqual([]);
  });
});
