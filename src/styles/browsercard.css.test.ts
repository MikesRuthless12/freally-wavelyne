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
 *
 * ⚠ THE LAYOUT PASS (TASK-437I): a card's actions are the kit's small caps now, held in
 * `.wavelyne-browser-actions`, not the rendered key — and the floor still holds, so on a
 * rail too narrow for both the caps wrap under the name rather than squeeze it out.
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

describe('⛔ a browser card with its actions', () => {
  it('keeps room for its name, so its caps wrap under it rather than squeezing it out', () => {
    const row = rule(
      '.wavelyne-browser-list li:has(> .wavelyne-browser-actions) > .wavelyne-browser-row',
    );
    // ⚠ A floor the row cannot shrink below (in characters, never fixed
    // pixels — § F-35), held to the card's own width.
    expect(row).toMatch(/min-width:\s*min\(100%,\s*\d+ch\)/);
  });
});
