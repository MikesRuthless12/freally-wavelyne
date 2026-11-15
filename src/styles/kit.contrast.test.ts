/**
 * ⛔⛔ **THE LAYOUT PASS'S PAIRS, MEASURED IN BOTH THEMES** — TASK-437B (the
 * owner's pick, direction C Hardware Modern; `design-system/freally-wavelyne/
 * MASTER.md`).
 *
 * The pass's grounds — a well, a cap, a latched cap, a display window, a menu,
 * a tooltip — are each drawn under a known few inks, so each pair is measured
 * here rather than in `tokens.contrast.test.ts`'s every-ink-on-every-ground
 * matrix (which exempts these grounds by name and points here). Text 4.5:1;
 * an icon, a border or a state 3:1 (WCAG 2.2 AA, 1.4.3 and 1.4.11).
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
  ['--color-text', '--color-well', 4.5, 'a selector window’s value'],
  ['--color-text-2', '--color-well', 4.5, 'a table’s cells in a well'],
  ['--color-text', '--color-menu-bg', 4.5, 'a dropdown’s options'],
  ['--color-text', '--color-menu-hover', 4.5, 'the option under the pointer'],
  ['--color-text-2', '--color-menu-bg', 4.5, 'an option’s second line'],
  ['--color-primary-ink', '--color-menu-bg', 3, 'the chosen option’s tick'],
  ['--color-text-3', '--color-cap-top', 3, 'an icon at rest, on its cap'],
  ['--color-text-3', '--color-cap-bot', 3, 'an icon at rest, the cap’s foot'],
  ['--color-text', '--color-cap-bot', 4.5, 'an icon under the pointer; a text cap'],
  ['--color-primary-ink', '--color-cap-latched', 3, 'an icon toggle that is on'],
  ['--color-display-ink', '--color-display-bg', 4.5, 'a readout’s figures'],
  ['--color-display-label', '--color-display-bg', 4.5, 'a readout’s label'],
  ['--color-tip-ink', '--color-tip-bg', 4.5, 'a tooltip'],
  ['--color-on-primary', '--color-primary', 4.5, 'a count badge'],
  ['--color-ctl-line', '--color-well', 2, 'a well’s edge (its shadow and lit edge carry it too)'],
  ['--color-led-ring', '--color-surface', 3, 'an LED that is off'],
  // ⚠ Not the lime fill: in light it is 1.25:1 on an unlit LED. A lit LED's
  // ring is `--color-primary-ink` (the dark green in light), and that is what
  // tells it from an unlit one — with its word beside it, always.
  ['--color-primary-ink', '--color-led-off', 3, 'a lit LED’s ring against one unlit'],
  // ⛔ TASK-679C: a look face's picture is drawn in its family's accent on the display window.
  ['--family-space', '--color-display-bg', 4.5, 'the space family’s picture and its figures'],
  ['--family-time', '--color-display-bg', 4.5, 'the time family’s picture and its figures'],
  ['--family-dynamics', '--color-display-bg', 4.5, 'the dynamics family’s picture and its figures'],
  ['--family-tone', '--color-display-bg', 4.5, 'the tone family’s picture and its figures'],
  ['--family-colour', '--color-display-bg', 4.5, 'the colour family’s picture and its figures'],
  ['--family-motion', '--color-display-bg', 4.5, 'the motion family’s picture and its figures'],
  [
    '--family-instrument',
    '--color-display-bg',
    4.5,
    'the instrument family’s picture and its figures',
  ],
  ['--family-note', '--color-display-bg', 4.5, 'the note family’s picture and its figures'],
  ['--family-utility', '--color-display-bg', 4.5, 'the utility family’s picture and its figures'],
];

describe('⛔ the layout pass’s pairs (TASK-437B)', () => {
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
