/**
 * ⛔⛔ **DISABLED MEANS DISABLED: NO HOVER LOOK** — TASK-430A (owner,
 * 2026-11-04, on the installed 0.12.0: *"when a button is disabled, you should
 * not be able to click it whatsoever"*).
 *
 * A disabled control shows no hover, no press and no bloom. The press and the
 * handlers are the components' (`HardButton`'s guards, the app's capture guard
 * in `disabled.ts`); the hover look is the stylesheets', and this test holds it:
 * **every `:hover` in every selector Wavelyne writes is followed by
 * `:not(:disabled)`**.
 *
 * ▶ Harmless on an element that can never be disabled (a `div` never matches
 * `:disabled`), and it raises a hover rule and its toggle's on rule (`… [aria-
 * pressed='true']:hover`) by the same amount, so `toggles.test.ts`'s order holds.
 * ⚠ The synced kits (`cursor-kit`, `ui-kit`) are read-only here and not held.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { walk } from '../test/files';
import { stripComments } from './tokens.parse';

const SRC = join(__dirname, '..');
const SHEETS = walk(SRC).filter(
  (file) => file.endsWith('.css') && !/[\\/](cursor-kit|ui-kit)[\\/]/.test(file),
);

/** Every selector of every rule that names `:hover`, with its file. */
function hoverSelectors(): { file: string; selector: string }[] {
  return SHEETS.flatMap((file) =>
    [
      ...stripComments(readFileSync(file, 'utf8'))
        .replace(/url\((?:[^()'"]|'[^']*'|"[^"]*")*\)/g, 'url()')
        .matchAll(/([^{}]+)\{/g),
    ]
      .map((m) => (m[1] ?? '').trim())
      .filter((head) => !head.startsWith('@') && head.includes(':hover'))
      .flatMap((head) => head.split(/,(?![^(]*\))/).map((s) => s.trim()))
      .filter((selector) => selector.includes(':hover'))
      .map((selector) => ({ file: file.slice(SRC.length + 1), selector })),
  );
}

describe('⛔ a disabled control shows no hover (TASK-430A)', () => {
  it('reads the stylesheets it holds', () => {
    expect(SHEETS.length).toBeGreaterThan(10);
    expect(hoverSelectors().length).toBeGreaterThan(40);
  });

  it('every `:hover` is followed by `:not(:disabled)`', () => {
    const bare = hoverSelectors().filter(
      ({ selector }) => !/:hover(?::[\w-]+(?:\([^)]*\))?)*:not\(:disabled\)/.test(selector),
    );
    expect(bare.map(({ file, selector }) => `${file}: ${selector}`)).toEqual([]);
  });

  /**
   * ⛔ 488.2: **and none on a control disabled by `aria-disabled`**, which `:disabled` never
   * matches — the kit's list options (an `li` cannot be `:disabled`), a bar with nothing to drive.
   * Every class the sheets draw disabled that way (`.x[aria-disabled='true']`, or `.y` inside one)
   * is hovered only as `.x:not([aria-disabled='true'])`.
   */
  it('every `:hover` on what `aria-disabled` disables says `:not([aria-disabled=true])` too', () => {
    const owners = SHEETS.flatMap((file) => [
      ...stripComments(readFileSync(file, 'utf8')).matchAll(
        /\.([\w-]+)\[aria-disabled='true'\](?:\s+\.([\w-]+))?/g,
      ),
    ]).map((m) => ({ owner: m[1] ?? '', target: m[2] ?? m[1] ?? '' }));
    expect(owners.length).toBeGreaterThan(0);
    const bare = hoverSelectors().filter(({ selector }) => {
      const hovered = selector.split(/[\s>+~]+/).find((part) => part.includes(':hover')) ?? '';
      return owners.some(
        ({ owner, target }) =>
          new RegExp(`\\.${target}(?![\\w-])`).test(hovered) &&
          !selector.includes(`.${owner}:not([aria-disabled='true'])`),
      );
    });
    expect(bare.map(({ file, selector }) => `${file}: ${selector}`)).toEqual([]);
  });
});
