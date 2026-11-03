/**
 * ⛔⛔ **THE LANE'S FOUR TOGGLES: GRAY OFF, WHITE UNDER THE POINTER, GREEN ON** — TASK-395
 * (Spelling, Stress, Rhymes, Flow), the owner's rule for every Freally toggle (TASK-340).
 *
 * ⛔ They wear the strip's own toggle, `.wavelyne-strip-button` — the look the lead-sheet button
 * beside them wears, and the one `src/styles/toggles.test.ts` holds by name — never a toggle
 * family of the lane's own (M4's `/simplify`, 2026-11-02: it had one, a fifth selector set the
 * rule had to be pinned on). This pins both halves: the four are strip buttons, and the lane's
 * stylesheet draws no toggle state of its own that could outrank the strip's.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { stripComments } from '../../styles/tokens.parse';

const LANE = readFileSync(join(__dirname, 'LyricLane.tsx'), 'utf8');
const CSS = stripComments(readFileSync(join(__dirname, 'lyrics.css'), 'utf8'));
const STRIP = stripComments(readFileSync(join(__dirname, '../../styles/layout.css'), 'utf8'));

/** The declarations of the rule whose selector list is exactly `selectors`, at a line's start. */
function rule(css: string, selectors: string): string {
  const at = css.indexOf(`\n${selectors} {`);
  expect(at, `no rule for ${selectors}`).toBeGreaterThanOrEqual(0);
  return css.slice(at, css.indexOf('}', at));
}

describe('⛔ the Lyric Lane’s toggles', () => {
  it('are the strip’s own toggle, every one of the four', () => {
    // ⚠ Spelling by itself, the three views from one table: two `aria-pressed` buttons in the
    // source, both strip buttons.
    const pressed = [...LANE.matchAll(/<button\b[^>]*?aria-pressed=[^>]*>/gs)].map((m) => m[0]);
    expect(pressed).toHaveLength(2);
    for (const button of pressed) expect(button).toContain('className="wavelyne-strip-button"');
    for (const id of ['lyric-spelling', 'lyric-${which}']) expect(LANE).toContain(id);
    expect(LANE).not.toContain('wavelyne-lyric-toggle"');
  });

  it('⛔ draw no toggle state of the lane’s own', () => {
    expect(CSS).not.toMatch(/aria-pressed/);
    expect(CSS).not.toMatch(/\.wavelyne-lyric-toggle(?!s)\b/);
  });

  it('are gray at rest, white under the pointer, green while on — the strip’s rules', () => {
    expect(rule(STRIP, '.wavelyne-strip-button')).toMatch(/\bcolor: var\(--color-text-2\);/);
    expect(rule(STRIP, '.wavelyne-strip-button:hover:not(:disabled)')).toMatch(
      /\bcolor: var\(--color-text\);/,
    );
    const on = rule(
      STRIP,
      ".wavelyne-strip-button[aria-pressed='true'],\n.wavelyne-strip-button[aria-pressed='true']:hover:not(:disabled)",
    );
    expect(on).toMatch(/\bcolor: var\(--color-primary-ink\);/);
    expect(on).not.toMatch(/--color-signal|--color-warning/);
  });
});
