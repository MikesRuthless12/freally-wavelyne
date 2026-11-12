/**
 * ⛔⛔ **THE PERFORMANCE METER'S PAIRS, MEASURED IN BOTH THEMES** — TASK-638:
 * *"AA in both themes"*. The line stands on the bar's ground (`--color-bg`),
 * the detail on the menu's (`--color-menu-bg`), its graphs in a well. Text
 * 4.5:1; a bar's segment, a graph's line, the ▾'s glyph 3:1 (WCAG 2.2 AA,
 * 1.4.3 and 1.4.11).
 *
 * ⚠ Why the line is NOT in a display window: amber and red text on the light
 * display's reflective green fall under 4.5:1 (4.25 and 4.38), and the audio
 * figure must be able to say both. On the ground they clear it in both themes.
 */

import { describe, expect, it } from 'vitest';

import { contrastRatio, resolveColour, themeDeclarations } from './tokens.parse';

const dark = themeDeclarations('dark');
const light = themeDeclarations('light');

function ratio(ink: string, ground: string, theme: 'dark' | 'light'): number {
  const mapping = theme === 'dark' ? new Map<string, string>() : light;
  const fg = resolveColour(ink, dark, mapping);
  const bg = resolveColour(ground, dark, mapping);
  if (fg === null || bg === null) return Number.NaN;
  return contrastRatio(fg, bg);
}

/** [ink, ground, the least ratio, why the pair is drawn]. */
const PAIRS: readonly (readonly [string, string, number, string])[] = [
  ['--color-text', '--color-bg', 4.5, 'a figure’s value on the bar'],
  ['--color-text-2', '--color-bg', 4.5, 'a figure’s label on the bar'],
  ['--color-warning', '--color-bg', 4.5, 'the audio figure near the line'],
  ['--color-error', '--color-bg', 4.5, 'the audio figure once a block was late'],
  ['--color-primary-ink', '--color-bg', 3, 'a lit segment'],
  ['--color-warning', '--color-bg', 3, 'a lit segment near the line'],
  ['--color-error', '--color-bg', 3, 'a lit segment once a block was late'],
  ['--color-ctl-line', '--color-bg', 3, 'a segment that is off, and the rule between figures'],
  ['--color-text', '--color-bg', 3, 'the audio thread’s peak, as a tick'],
  ['--color-text-2', '--color-cap-top', 3, 'the ▾ at rest'],
  ['--color-text', '--color-cap-bot', 3, 'the ▾ under the pointer'],
  ['--color-primary-ink', '--color-cap-latched', 3, 'the ▾ open'],
  ['--color-text', '--color-menu-bg', 4.5, 'the detail’s figures'],
  ['--color-text-2', '--color-menu-bg', 4.5, 'the detail’s names and headings'],
  ['--color-primary-ink', '--color-well', 3, 'a graph’s first line'],
  ['--color-text-2', '--color-well', 3, 'a graph’s second line'],
  ['--color-primary-ink', '--color-menu-bg', 3, 'a thread’s load'],
];

describe('⛔ the performance meter’s pairs (TASK-638)', () => {
  for (const theme of ['dark', 'light'] as const) {
    for (const [ink, ground, least, why] of PAIRS) {
      it(`${theme}: ${ink} on ${ground} ≥ ${String(least)}:1 — ${why}`, () => {
        const measured = ratio(ink, ground, theme);
        expect(measured, `${ink} on ${ground} did not resolve`).not.toBeNaN();
        expect(measured).toBeGreaterThanOrEqual(least);
      });
    }
  }
});
