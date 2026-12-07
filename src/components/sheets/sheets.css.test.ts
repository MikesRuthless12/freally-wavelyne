/**
 * ⛔⛔ **THE SHEETS PANEL'S TOGGLES: GRAY OFF, WHITE UNDER THE POINTER, GREEN ON** — TASK-340's rule
 * (owner, 2026-10-23, every Freally app), pinned for the panel's own toggles as
 * `styles/toggles.test.ts` pins the app's: a chip's name (pressed while its sheet is open — the
 * full score's among them) and a drag grip (picked or not). ⛔ The on rule carries a `:hover`
 * selector of its own, so a toggle turned on under the pointer is green there and then. And the
 * fleet cursor: the hand asked for in the stylesheet, the grip's grab left the system's.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { stripComments } from '../../styles/tokens.parse';

const CSS = stripComments(
  readFileSync(join(__dirname, '..', '..', 'styles', 'sheets.css'), 'utf8'),
);

/** The declarations of the rule whose selector list is exactly `selectors`. */
function rule(...selectors: string[]): Map<string, string> {
  for (const match of CSS.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const list = (match[1] ?? '').split(',').map((s) => s.trim());
    if (list.length !== selectors.length || !selectors.every((s) => list.includes(s))) continue;
    const decls = new Map<string, string>();
    for (const line of (match[2] ?? '').split(';')) {
      const [property = '', value = ''] = line.split(/:(.*)/s).map((s) => s.trim());
      if (property) decls.set(property, value);
    }
    return decls;
  }
  throw new Error(`no rule for ${selectors.join(', ')}`);
}

describe('⛔ the Sheets panel’s toggles (TASK-393/394)', () => {
  for (const toggle of ['.wavelyne-sheets-chip-name', '.wavelyne-sheets-grip']) {
    it(`${toggle}: gray off, white under the pointer`, () => {
      expect(rule(toggle).get('color')).toBe('var(--color-text-2)');
      expect(rule(`${toggle}:hover:not(:disabled)`).get('color')).toBe('var(--color-text)');
    });

    it(`${toggle}: Freally green on — under the pointer too, by a selector of its own`, () => {
      const on = rule(
        `${toggle}[aria-pressed='true']`,
        `${toggle}[aria-pressed='true']:hover:not(:disabled)`,
      );
      expect(on.get('color')).toBe('var(--color-primary-ink)');
    });
  }

  it('asks for the hand in the stylesheet, and leaves the grip its grab', () => {
    expect(rule('.wavelyne-sheets-chip-name').get('cursor')).toBe('pointer');
    expect(rule('.wavelyne-sheets-card').get('cursor')).toBe('pointer');
    expect(rule('.wavelyne-sheets-grip').get('cursor')).toBe('grab');
  });
});
