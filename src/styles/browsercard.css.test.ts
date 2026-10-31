/**
 * ⛔ **A browser card shows its name** — the release window, 2026-10-30 (the
 * M2 probe's screenshots).
 *
 * ▶ A card with the *Add* key is meant to WRAP: the name on its own line, the
 * key under it (`preview.css`). But the name's row was `flex: 1 1 0` with
 * `min-width: 0`, so it could always shrink to nothing — the line never
 * wrapped, and in the default explorer the Plugins place showed rows of
 * nothing but a badge and a full-width ADD: MIDI Master, Flipcopy and
 * Takelight could not be told apart.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

const css = readFileSync(join(process.cwd(), 'src', 'styles', 'preview.css'), 'utf8');

/** The declarations of the first rule whose selector is exactly `selector`. */
function rule(selector: string): string {
  const at = css.indexOf(`${selector} {`);
  expect(at, `no rule for ${selector}`).toBeGreaterThanOrEqual(0);
  return css.slice(at, css.indexOf('}', at));
}

describe('⛔ a keyed browser card', () => {
  it('keeps room for its name, so the key wraps under it rather than squeezing it out', () => {
    const row = rule(
      '.wavelyne-browser-list li:has(> .wavelyne-hard-button) > .wavelyne-browser-row',
    );
    // ⚠ A floor the row cannot shrink below (in characters, never fixed
    // pixels — § F-35), held to the card's own width.
    expect(row).toMatch(/min-width:\s*min\(100%,\s*\d+ch\)/);
  });
});
