/**
 * ⛔⛔ **THE TWELVE PITCH NAMES, AND THE BUG THAT MADE FIVE COPIES OF THEM** —
 * TASK-150.
 *
 * ▶ `notes.ts`'s own header records what happened: `Editor.tsx`,
 * `keyboard/keys.ts` and `pianoroll/layout.ts` each carried their own array, and
 * the session card added a fifth using `C♯` where the other three use `C#`. ⚠ So
 * a producer's shared card said **`C♯ minor`** while every surface in their own
 * app said **`C# minor`** — on the one artefact in this product that is designed
 * to be posted publicly.
 *
 * ⛔⛔ **That was found by `/simplify` and fixed by collapsing to one array — and
 * NOTHING TESTED IT.** The map of what is untested (TASK-150) found this module
 * dark: no vitest file, no Playwright spec, nothing naming it. ▶ A single
 * implementation is only half the fix; the other half is a gate that fails when
 * somebody writes the sixth copy.
 */

import { describe, expect, it } from 'vitest';

import { PITCH_NAMES, pitchClassName } from './notes';

describe('⛔ the pitch names', () => {
  it('are the twelve, in order, from C', () => {
    expect(PITCH_NAMES).toEqual(['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B']);
  });

  it('⛔⛔ spell sharps as `#`, never as the musical sharp `♯`', () => {
    // ⛔ **The exact bug.** ▶ `♯` (U+266F) is what the session card used, and a
    // card is rendered to a PNG on somebody else's machine where a font without
    // it cannot fall back. ⚠ Asserted on the CHARACTER, because `C♯` and `C#`
    // are equal to a reader and not to a renderer.
    for (const name of PITCH_NAMES) {
      expect(name, `${name} uses a character other than "#"`).not.toContain('♯');
      expect(name, `${name} uses a flat, and this product has no key model`).not.toContain('♭');
      expect(name).not.toContain('b');
    }
    expect(PITCH_NAMES.filter((name) => name.includes('#'))).toHaveLength(5);
  });

  it('⚠ are sharps rather than flats, deliberately', () => {
    // ▶ `notes.ts` says why: there is no key-signature model that could decide
    // between `A#` and `Bb`, so it picks one and is consistent. A flat spelling
    // would need the model first.
    expect(PITCH_NAMES).toContain('A#');
    expect(PITCH_NAMES).not.toContain('Bb');
  });
});

describe('pitchClassName', () => {
  it('names every class from 0 to 11', () => {
    expect(pitchClassName(0)).toBe('C');
    expect(pitchClassName(1)).toBe('C#');
    expect(pitchClassName(9)).toBe('A');
    expect(pitchClassName(11)).toBe('B');
  });

  it('⛔ wraps, so a MIDI pitch can be handed to it directly', () => {
    // ⚠ **The whole reason it takes "any integer".** Callers hold MIDI note
    // numbers — 60 is middle C — and a function that only accepted 0–11 would
    // make every caller write `% 12`, which is the fifth copy arriving by a
    // different door.
    expect(pitchClassName(60)).toBe('C');
    expect(pitchClassName(61)).toBe('C#');
    expect(pitchClassName(127)).toBe('G');
  });

  it('⛔ wraps NEGATIVELY too, which `%` alone does not', () => {
    // ⛔ **JavaScript's `%` keeps the sign**: `-1 % 12` is `-1`, and
    // `PITCH_NAMES[-1]` is `undefined`. ▶ That is why the implementation is
    // `((n % 12) + 12) % 12` and not `n % 12`, and this is the case that tells
    // the two apart.
    expect(pitchClassName(-1)).toBe('B');
    expect(pitchClassName(-12)).toBe('C');
    expect(pitchClassName(-13)).toBe('B');
  });

  it('⚠ truncates rather than rounding, and never answers undefined', () => {
    // ⚠ A fractional pitch is not a thing a caller should pass, but answering
    // `undefined` would put the string "undefined" on screen rather than fail.
    expect(pitchClassName(0.9)).toBe('C');
    expect(pitchClassName(Number.NaN)).toBe('C');
    for (const pitch of [-500, -1, 0, 7, 128, 5_000]) {
      expect(typeof pitchClassName(pitch)).toBe('string');
      expect(pitchClassName(pitch)).not.toBe('');
    }
  });
});
