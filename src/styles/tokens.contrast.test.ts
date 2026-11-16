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

import {
  contrastRatio,
  declarationsIn,
  parseHex,
  readTokensCss,
  resolveColour,
  themeDeclarations,
} from './tokens.parse';

/** WCAG 2.1 AA, normal text. */
const TEXT = 4.5;
/** WCAG 2.1 AA, large text (≥24 px, or ≥18.66 px bold) and non-text UI. */
const LARGE_OR_NON_TEXT = 3;

/** Wavelyne's own sheet: what the category scan below answers for. */
const css = readTokensCss();
/**
 * ⛔ **Each theme as the page resolves it: the Freally UI kit's palette
 * (`src/ui-kit/theme.css`) under Wavelyne's own tokens.** The kit's pairs are
 * measured here as Wavelyne uses them — every pair, in both themes.
 */
const dark = themeDeclarations('dark');
const lightMapping = themeDeclarations('light');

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

/**
 * Accent and status colours where they are used **as text**.
 *
 * ⛔ Green as text is `--color-primary-ink`, never the lime: the Freally UI
 * kit's rule, because lime on the light ground is 1.6:1.
 */
const ACCENT_TEXT = [
  '--color-primary-ink',
  '--color-stop',
  '--color-signal',
  '--color-success',
  '--color-warning',
  '--color-error',
  '--color-info',
  // ⛔ TASK-679C: each device family's accent — a picture's ink and a card's edge, and a
  // figure beside the picture, so held to the text bar on every ground.
  '--family-space',
  '--family-time',
  '--family-dynamics',
  '--family-tone',
  '--family-colour',
  '--family-motion',
  '--family-instrument',
  '--family-note',
  '--family-utility',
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
  // ⛔ The focus ring — the kit's own green for it, AA on every light surface.
  '--color-focus',
  '--color-signal',
  // ⚠ The bar meter's ladder (`--meter-low|mid|hot|clip`) and the fader cap
  // (`--fader-cap`, owner's report 2026-08-26: the control blended into the
  // strip) were measured here until both became the Freally renders
  // (2026-10-06). The LEDs are measured against their unlit LED below; the
  // fader's edge is the render's own lit bevel — `.wavelyne-fader` says why.
  '--track-audio',
  '--track-midi',
  '--track-group',
  '--peer-1',
  '--peer-2',
  '--peer-3',
  '--peer-4',
  '--blade',
  // ⛔ The layout pass (TASK-437B): a control's border, under the pointer, and
  // an LED's ring when it is off — each a state difference, 3:1 on every ground.
  '--color-ctl-line',
  '--color-ctl-line-hover',
  '--color-led-ring',
] as const;

/**
 * ⛔ **Freally green is a fill and a glow** (the Freally UI kit): a selected
 * block, a lit run, a primary key's face. What sits on it is
 * `--color-on-primary`, and that pair is the one measured.
 */
const FILLS = ['--color-primary', '--color-primary-hot'] as const;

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
  /*
   * ⛔ **THE DARK `--color-primary` ENTRY USED TO BE HERE, AT 4.21:1.**
   * ▶ Removed 2026-09-16 with the purple it described. The brand green
   * measures 11.66:1 on `--color-surface-2`, so the accent now clears the text
   * bar everywhere and needs no exemption at all. ⚠ This test is what said
   * so -- it fails an entry that has stopped being a limit, which is why the
   * removal is a consequence rather than a judgement call.
   */
  /*
   * ⛔ **THE LIGHT `--color-success` AND `--color-warning` ENTRIES USED TO BE
   * HERE**, at 4.48 and 4.49:1. ▶ Removed 2026-10-06 with the palette they
   * described: the Freally UI kit's measure 5.5:1 and up on every surface.
   */
  /*
   * ⛔ **THE LIGHT `--color-signal` AND DARK `--color-stop` ENTRIES WERE HERE**
   * for an hour on 2026-10-06, at 4.48 and 4.37:1 on `--color-surface-2`.
   * ▶ This gate found them in the Freally UI kit; the kit fixed them at the
   * source (`445805aa8861`), and the test below is what said to delete them.
   */
];

/**
 * Colour tokens that are deliberately not in any category above.
 *
 * ⚠ Each is a colour that is never drawn *against* one of the three grounds, so
 * a contrast ratio against them would be a number with no meaning. Anything not
 * listed here must be categorised, and the test below proves each of these
 * still exists.
 */
const EXEMPT_FROM_CONTRAST = new Set([
  // ⛔ Wavelyne Grain Layers' rock (TASK-465): the cross-section's own picture — eight rock
  // families, one a layer, the same in both themes — drawn against one another inside the
  // column and never read against a ground. ⚠ Never colour alone: the drill's spoken value names
  // the layer it is in (`grainLayers.drillAt`), and each layer is named in the face's layers panel.
  '--color-rock-1',
  '--color-rock-2',
  '--color-rock-3',
  '--color-rock-4',
  '--color-rock-5',
  '--color-rock-6',
  '--color-rock-7',
  '--color-rock-8',
  // Dividers and grid lines. WCAG 1.4.11 covers components and state, not
  // decorative separation — and at 1.2–1.4:1 these are deliberately quiet.
  '--color-border',
  '--grid-bar',
  '--grid-beat',
  // ⛔⛔ **THE HIGH-CONTRAST PROMPTER'S PAIR** — TASK-119, § F-14. They are
  // drawn against **each other** and against nothing else: white words on a
  // black stage that covers the region entirely, so a ratio against
  // `--color-surface` would describe a combination that never reaches a
  // screen. ⚠ The pair itself is 21:1 and is measured *as rendered* by
  // `e2e/prompter.spec.ts`, which is the check that can actually fail if the
  // mode stops applying.
  '--prompter-ink',
  '--prompter-ground',
  // ⛔⛔ **THE SWITCH'S WORD AND ITS BACKING** — the on/off switch (owner,
  // 2026-10-06: the same Blender-rendered controls in every Freally app). The
  // word is drawn on the rendered track, and only there, on a backing the
  // colour of the track's centre; so each word is measured against its own
  // backing, below, and against no ground.
  '--switch-lit',
  '--switch-unlit',
  '--switch-word-on',
  '--switch-word-off',
  // ⛔ The ink on a green fill: measured against FILLS, below, and only there.
  '--color-on-primary',
  // The Freally UI kit's ground while a machine works (Flipcopy's scan):
  // Wavelyne does not draw with it.
  '--color-bg-dim',
  // ⛔ The LED meter (Flipcopy's, owner 2026-10-06): its LEDs are drawn on
  // their own unlit LEDs in a dark well, in both themes — measured against
  // `--color-meter-off`, below, and against no ground.
  '--color-meter-green',
  '--color-meter-yellow',
  '--color-meter-red',
  '--color-meter-off',
  // ⚠ The slider's groove: a recess, and a recess reads by its edges, not by
  // its area — on a near-black ground it could not read any other way: there
  // is no colour 3:1 *darker* than `--color-bg`, the maths has no solution.
  // The part that must be unmistakably not-the-background is the thumb, which
  // is the playbook's render.
  '--hw-groove',
  // The wordmark's green shoulder: drawn on the wordmark's own face, behind it.
  '--wordmark-shoulder',
  // ⛔ The layout pass's grounds (TASK-437B): each is drawn under a known few
  // inks, never every one, so `kit.contrast.test.ts` measures those pairs in
  // both themes instead of this matrix measuring pairs that never appear.
  '--color-well',
  '--color-cap-top',
  '--color-cap-bot',
  '--color-cap-latched',
  '--color-display-bg',
  '--color-menu-bg',
  '--color-menu-hover',
  '--color-led-off',
  // ⛔ TASK-437F: the piano roll's ground — its bar line measured on it in
  // `pianoroll/grid.test.ts`, its notes in the roll's own colours.
  '--roll-ground',
]);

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

describe.each(['dark', 'light'] as const)('Freally green as a fill — %s theme', (theme) => {
  it.each(FILLS)(`carries its ink at ${TEXT}:1: --color-on-primary on %s`, (fill) => {
    expect(ratio('--color-on-primary', fill, theme)).toBeGreaterThanOrEqual(TEXT);
  });
});

describe.each(['dark', 'light'] as const)('the LED meter — %s theme', (theme) => {
  it.each(['--color-meter-green', '--color-meter-yellow', '--color-meter-red'])(
    `%s lit reads at ${LARGE_OR_NON_TEXT}:1 against an unlit LED`,
    (led) => {
      expect(ratio(led, '--color-meter-off', theme)).toBeGreaterThanOrEqual(LARGE_OR_NON_TEXT);
    },
  );
});

describe.each(['dark', 'light'] as const)("the switch's word on its track — %s theme", (theme) => {
  it(`says ON and OFF at ${TEXT}:1 on the render's own lit and unlit track`, () => {
    expect(ratio('--switch-word-on', '--switch-lit', theme)).toBeGreaterThanOrEqual(TEXT);
    expect(ratio('--switch-word-off', '--switch-unlit', theme)).toBeGreaterThanOrEqual(TEXT);
  });
});

describe('tokens.contrast — the light theme', () => {
  it('resolves every colour the light blocks change to a value', () => {
    for (const token of lightMapping.keys()) {
      expect(resolveColour(token, dark, lightMapping), `${token} does not resolve`).not.toBeNull();
    }
  });

  it('resolves the light theme to different colours from the dark theme', () => {
    // Guards against the mapping silently resolving to the dark values, which
    // would make every assertion above pass while the light theme did nothing.
    const changed = [...lightMapping.keys()].filter(
      (token) => resolveColour(token, dark, lightMapping) !== resolveColour(token, dark, new Map()),
    );
    expect(changed.length).toBeGreaterThan(20);
  });
});

describe('the categories themselves', () => {
  it('assigns every colour token to a category', () => {
    // ⛔ THE silent hole. The five arrays above are hand-maintained beside a
    // file that grows: a new `--meter-*` or `--peer-*` token that nobody adds
    // to one of them is never contrast-checked, in either theme, forever — and
    // nothing goes red to say so. `motion.reduced` already derives its token
    // list from the CSS for exactly this reason; this is the same idea.
    // ⚠ Widened to `string`: the five arrays are `as const`, so the Set would
    // otherwise be typed as their union and `has()` would reject any token not
    // already in it — which is precisely the question being asked.
    const categorised = new Set<string>([
      ...GROUNDS,
      ...BODY_TEXT,
      ...MUTED_TEXT,
      ...ACCENT_TEXT,
      ...NON_TEXT,
      ...FILLS,
    ]);
    // ⚠ "Is this a colour?" is answered from the VALUE, not the name. A name
    // pattern flagged `--track-height-min`, which is a pixel dimension that
    // happens to start with `--track`, and would go on doing that for every
    // token family whose prefix is reused for a measurement.
    // ⚠ The kit's base block and Wavelyne's together: a kit colour Wavelyne
    // never categorised would otherwise go unmeasured here as well.
    const base = new Map([...dark, ...declarationsIn(css, ':root', false)]);
    const colourTokens = [...base.entries()]
      .filter(([token, value]) => parseHex(value) !== null && !token.startsWith('--light-'))
      .map(([token]) => token);

    expect(colourTokens.length, 'no colour tokens found — the parser is broken').toBeGreaterThan(
      20,
    );

    const uncategorised = colourTokens.filter(
      (token) => !categorised.has(token) && !EXEMPT_FROM_CONTRAST.has(token),
    );
    expect(
      uncategorised,
      `these colour tokens are never contrast-checked: ${uncategorised.join(', ')}`,
    ).toEqual([]);
  });

  it('has no exemption for a token that no longer exists', () => {
    for (const token of EXEMPT_FROM_CONTRAST) {
      expect(dark.has(token), `EXEMPT_FROM_CONTRAST names a token that is gone: ${token}`).toBe(
        true,
      );
    }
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
      expect(
        entry.reason.length,
        'a recorded limit with no reason is an exemption',
      ).toBeGreaterThan(40);
    }
  });
});
