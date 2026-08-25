/**
 * Gate 2 of 4 — **WCAG 2.1 AA, asserted over every token pair, in BOTH themes.**
 *
 * ⛔ It reads the `--light-*` block, not just the explicit
 * `[data-theme='light']` selector. Testing only the explicit selector is how a
 * one-sided edit ships an out-of-contrast theme with a completely green suite:
 * the OS-preference path would never be looked at.
 *
 * ⛔ The colour values are byte-identical to Freally MIDI Master and are not
 * ours to change (the charter). So where a pair does not clear a ratio, the
 * answer is **a rule about where that pair may be used**, recorded below and
 * asserted — never a nudged hex.
 */

import { describe, expect, it } from 'vitest';

import { contrastRatio, declarationsIn, readTokensCss, resolveColour } from './tokens.parse';

/** WCAG 2.1 AA, normal text. */
const TEXT = 4.5;
/** WCAG 2.1 AA, large text (≥24 px, or ≥18.66 px bold) and non-text UI. */
const LARGE_OR_NON_TEXT = 3;

const css = readTokensCss();
const dark = declarationsIn(css, ':root');
const lightMapping = declarationsIn(css, ":root[data-theme='light']");
const lightByPreference = declarationsIn(css, ':root:not([data-theme])');

/** The three grounds anything can sit on. */
const GROUNDS = ['--color-bg', '--color-surface', '--color-surface-2'] as const;

/** Foregrounds that carry ordinary body copy. */
const BODY_TEXT = ['--color-text', '--color-text-2'] as const;

/**
 * ⛔ The muted tier. ≥3:1 only — large text and non-text UI, **never small body
 * copy**, and never combined with `--text-micro`. In the dark theme it measures
 * 3.69–4.33:1, which is precisely why the rule exists.
 */
const MUTED_TEXT = ['--color-text-3'] as const;

/** Accent and status colours where they are used **as text**. */
const ACCENT_TEXT = [
  '--color-primary',
  '--color-primary-hot',
  '--color-signal',
  '--color-success',
  '--color-warning',
  '--color-error',
  '--color-info',
] as const;

/**
 * Everything that is a shape, a meter segment, a cursor or a ring rather than a
 * character. WCAG 1.4.11 — 3:1.
 *
 * ⚠ Every one of these is also paired with a non-colour signal in the UI (a
 * handle, a latched marker, an icon shape). "No colour-only meaning" is what
 * makes 3:1 the right bar here rather than a shortcut.
 */
const NON_TEXT = [
  '--color-primary',
  '--color-signal',
  '--meter-low',
  '--meter-mid',
  '--meter-hot',
  '--meter-clip',
  '--track-audio',
  '--track-midi',
  '--track-group',
  '--peer-1',
  '--peer-2',
  '--peer-3',
  '--peer-4',
  '--blade',
] as const;

/**
 * ⚠ **Recorded limits, not exemptions.** Each entry is a pair that does not
 * clear the text bar, and each is a rule about where the pair may be used.
 *
 * ⛔ Adding a line here is a product decision. It says "this colour is not text
 * on this ground", and the UI has to honour it.
 */
const NOT_TEXT_ON: ReadonlyArray<{
  theme: 'dark' | 'light';
  token: string;
  ground: string;
  reason: string;
}> = [
  {
    theme: 'dark',
    token: '--color-primary',
    ground: '--color-surface-2',
    reason:
      '4.21:1. Purple is the focus ring, the selection and the brand on raised surfaces — a shape, not a sentence. Body copy on a raised surface is --color-text.',
  },
  {
    theme: 'light',
    token: '--color-success',
    ground: '--color-surface-2',
    reason:
      '4.48:1 — under by 0.02. Status on a raised surface is a marker or an icon, never small copy. The hex is Freally MIDI Master’s and is not ours to nudge.',
  },
  {
    theme: 'light',
    token: '--color-warning',
    ground: '--color-surface-2',
    reason: '4.49:1 — the same case as --color-success, and the same rule.',
  },
];

function ratio(token: string, ground: string, theme: 'dark' | 'light'): number {
  const mapping = theme === 'dark' ? new Map<string, string>() : lightMapping;
  const fg = resolveColour(token, dark, mapping);
  const bg = resolveColour(ground, dark, mapping);
  if (fg === null || bg === null) return Number.NaN;
  return contrastRatio(fg, bg);
}

function isRecordedLimit(theme: 'dark' | 'light', token: string, ground: string): boolean {
  return NOT_TEXT_ON.some((e) => e.theme === theme && e.token === token && e.ground === ground);
}

describe.each(['dark', 'light'] as const)('tokens.contrast — %s theme', (theme) => {
  it.each(BODY_TEXT)(`%s clears ${TEXT}:1 on every ground`, (token) => {
    for (const ground of GROUNDS) {
      expect(ratio(token, ground, theme), `${token} on ${ground}`).toBeGreaterThanOrEqual(TEXT);
    }
  });

  it.each(MUTED_TEXT)(`%s clears ${LARGE_OR_NON_TEXT}:1 on every ground`, (token) => {
    for (const ground of GROUNDS) {
      expect(ratio(token, ground, theme), `${token} on ${ground}`).toBeGreaterThanOrEqual(
        LARGE_OR_NON_TEXT,
      );
    }
  });

  it.each(ACCENT_TEXT)(`%s clears ${TEXT}:1 wherever it is allowed to be text`, (token) => {
    for (const ground of GROUNDS) {
      if (isRecordedLimit(theme, token, ground)) continue;
      expect(ratio(token, ground, theme), `${token} on ${ground}`).toBeGreaterThanOrEqual(TEXT);
    }
  });

  it.each(NON_TEXT)(`%s clears ${LARGE_OR_NON_TEXT}:1 on every ground`, (token) => {
    for (const ground of GROUNDS) {
      expect(ratio(token, ground, theme), `${token} on ${ground}`).toBeGreaterThanOrEqual(
        LARGE_OR_NON_TEXT,
      );
    }
  });
});

describe('tokens.contrast — the light theme is checked twice, on purpose', () => {
  it('resolves every colour identically by OS preference and by explicit choice', () => {
    // ⛔ THE test this file exists for. Both light paths must land on the same
    // hex; a token mapped in one selector and forgotten in the other ships a
    // theme that is only correct when the OS happens to agree with the user.
    for (const token of lightMapping.keys()) {
      const byChoice = resolveColour(token, dark, lightMapping);
      const byPreference = resolveColour(token, dark, lightByPreference);
      expect(byPreference, `${token} differs between the two light paths`).toBe(byChoice);
      expect(byChoice, `${token} does not resolve to a value`).not.toBeNull();
    }
  });

  it('resolves the light theme to different colours from the dark theme', () => {
    // Guards against the mapping silently resolving to the dark values, which
    // would make every assertion above pass while the light theme did nothing.
    const changed = [...lightMapping.keys()].filter(
      (token) =>
        resolveColour(token, dark, lightMapping) !== resolveColour(token, dark, new Map()),
    );
    expect(changed.length).toBeGreaterThan(20);
  });
});

describe('the recorded limits', () => {
  it('are all still true', () => {
    // ⛔ An exemption that outlives its reason is an exemption nobody rechecks.
    // If a pair starts clearing the bar, the line has to go.
    for (const entry of NOT_TEXT_ON) {
      const measured = ratio(entry.token, entry.ground, entry.theme);
      expect(
        measured,
        `${entry.theme}: ${entry.token} on ${entry.ground} now clears ${TEXT}:1 — delete its NOT_TEXT_ON entry`,
      ).toBeLessThan(TEXT);
      // Still has to clear the non-text bar, or it is not usable at all.
      expect(measured, `${entry.theme}: ${entry.token} on ${entry.ground}`).toBeGreaterThanOrEqual(
        LARGE_OR_NON_TEXT,
      );
      expect(entry.reason.length, 'a recorded limit with no reason is an exemption').toBeGreaterThan(
        40,
      );
    }
  });
});
