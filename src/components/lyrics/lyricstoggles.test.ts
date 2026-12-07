/**
 * ⛔⛔ **THE LANE'S FOUR TOGGLES: GRAY OFF, WHITE UNDER THE POINTER, GREEN ON** — TASK-395
 * (Spelling, Stress, Rhymes, Flow), the owner's rule for every Freally toggle (TASK-340).
 *
 * ⛔ THE LAYOUT PASS (TASK-437I): they are the kit's icon toggles (`IconToggle`, an LED pip each),
 * whose four looks `kit.css` draws and `src/styles/toggles.test.ts` holds — never a toggle family
 * of the lane's own (M4's `/simplify`, 2026-11-02: it had one, a fifth selector set the rule had to
 * be pinned on), and no longer the strip's text buttons. This pins both halves: the four are the
 * kit's toggles, and the lane's stylesheet draws no toggle state of its own that could outrank them.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { stripComments } from '../../styles/tokens.parse';

const LANE = readFileSync(join(__dirname, 'LyricLane.tsx'), 'utf8');
const CSS = stripComments(readFileSync(join(__dirname, 'lyrics.css'), 'utf8'));
const KIT = stripComments(readFileSync(join(__dirname, '../../styles/kit.css'), 'utf8'));

/** The declarations of the rule whose selector list is exactly `selectors`, at a line's start. */
function rule(css: string, selectors: string): string {
  const at = css.indexOf(`\n${selectors} {`);
  expect(at, `no rule for ${selectors}`).toBeGreaterThanOrEqual(0);
  return css.slice(at, css.indexOf('}', at));
}

describe('⛔ the Lyric Lane’s toggles', () => {
  it('are the kit’s icon toggles, every one of the four', () => {
    // ⚠ Spelling by itself, the three views from one table: two `IconToggle`s in the source.
    const toggles = [...LANE.matchAll(/<IconToggle\b[^>]*?>/gs)].map((m) => m[0]);
    expect(toggles).toHaveLength(2);
    for (const id of ['testId="lyric-spelling"', 'testId={`lyric-${which}`}']) {
      expect(LANE).toContain(id);
    }
    // ⛔ No hand-made toggle is left in the lane: no raw `aria-pressed` button, no strip button.
    expect(LANE).not.toMatch(/<button\b[^>]*?aria-pressed=/s);
    expect(LANE).not.toContain('wavelyne-strip-button');
    expect(LANE).not.toContain('wavelyne-lyric-toggle"');
  });

  it('⛔ draw no toggle state of the lane’s own', () => {
    expect(CSS).not.toMatch(/aria-pressed/);
    expect(CSS).not.toMatch(/\.wavelyne-lyric-toggle(?!s)\b/);
  });

  it('are gray at rest, white under the pointer, green while on — the kit’s rules', () => {
    expect(rule(KIT, '.wavelyne-kit-cap')).toMatch(/\bcolor: var\(--color-text-2\);/);
    expect(KIT).toMatch(
      /\.wavelyne-kit-cap:hover:not\(:disabled\)[^{]*\{[^}]*color: var\(--color-text\);/,
    );
    expect(KIT).toMatch(
      /\.wavelyne-kit-cap\[aria-pressed='true'\][^{]*\.wavelyne-kit-cap\[aria-pressed='true'\]:hover:not\(:disabled\)[^{]*\{[^}]*color: var\(--color-primary-ink\);/s,
    );
  });
});
