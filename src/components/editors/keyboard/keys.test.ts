/**
 * The virtual keyboard's arithmetic.
 *
 * ⛔ **Ported alongside `keys.ts` from Freally MIDI Master**, because a geometry
 * without its gates is a geometry nobody can change. Every assertion here is
 * about a failure that is invisible until somebody tries to play the thing.
 */

import { describe, expect, it } from 'vitest';

import {
  BLACK_HEIGHT,
  MAX_NOTE,
  OCTAVE_RANGES,
  TYPING_BED,
  clampStart,
  keyAt,
  layout,
  typedNote,
  velocityAt,
  WHITE_SEMIS,
} from './keys';

describe('the keyboard geometry', () => {
  it('draws seven white keys and five black ones per octave', () => {
    const keys = layout(60, 1);
    expect(keys.filter((key) => !key.black)).toHaveLength(7);
    expect(keys.filter((key) => key.black)).toHaveLength(5);
  });

  it('⛔ puts the black keys in the 2-then-3 grouping a piano has', () => {
    // ⚠ The failure this catches is `BLACK_AFTER_WHITE` holding semitones
    // rather than white-key indices, which produces a keyboard with the black
    // keys evenly spaced — and that is not a piano, it is a xylophone.
    const black = layout(60, 1)
      .filter((key) => key.black)
      .map((key) => key.note % 12)
      .sort((a, b) => a - b);
    expect(black).toEqual([1, 3, 6, 8, 10]);
  });

  it('⚠ white keys tile the width exactly, with no gap and no overlap', () => {
    const keys = layout(36, 4).filter((key) => !key.black);
    const total = keys.reduce((sum, key) => sum + key.w, 0);
    expect(total).toBeCloseTo(1, 6);
    for (let index = 1; index < keys.length; index += 1) {
      const previous = keys[index - 1];
      const current = keys[index];
      if (previous === undefined || current === undefined) continue;
      expect(current.x).toBeCloseTo(previous.x + previous.w, 6);
    }
  });

  it('⛔ never draws a key past 127', () => {
    // ⚠ Ten octaves from C0 runs past the top of MIDI. The keys that would be
    // out of range are omitted rather than clamped onto 127, which would stack
    // several keys on one note.
    for (const octaves of OCTAVE_RANGES) {
      for (const key of layout(clampStart(120, octaves), octaves)) {
        expect(key.note).toBeLessThanOrEqual(MAX_NOTE);
        expect(key.note).toBeGreaterThanOrEqual(0);
      }
    }
  });
});

describe('hit-testing', () => {
  it('⛔⛔ answers the BLACK key when the pointer is on its upper half', () => {
    // ⛔ **The whole of `keyAt`.** Black keys overlap the whites either side, so
    // testing in draw order answers "white" for every press on a black key —
    // and the note a producer sees under the pointer differs by a semitone from
    // the one that sounds.
    const keys = layout(60, 1);
    const black = keys.find((key) => key.note === 61);
    expect(black).toBeDefined();
    if (black === undefined) return;

    const middle = black.x + black.w / 2;
    const hit = keyAt(keys, middle, BLACK_HEIGHT / 2);
    expect(hit?.note).toBe(61);
  });

  it('⚠ answers the WHITE key below the same point, lower down', () => {
    // A black key only occupies the upper part of the board. A press near the
    // bottom is always a white key, even directly beneath a black one.
    const keys = layout(60, 1);
    const black = keys.find((key) => key.note === 61);
    expect(black).toBeDefined();
    if (black === undefined) return;

    const middle = black.x + black.w / 2;
    const hit = keyAt(keys, middle, BLACK_HEIGHT + 0.2);
    expect(hit?.black).toBe(false);
  });

  it('answers nothing outside the board', () => {
    const keys = layout(60, 1);
    expect(keyAt(keys, -0.1, 0.5)).toBeNull();
    expect(keyAt(keys, 1.5, 0.5)).toBeNull();
  });

  it('⚠ every point across the board hits something', () => {
    // The failure this catches is a rounding gap between two white keys, which
    // is a dead stripe a producer can press and hear nothing from.
    const keys = layout(48, 3);
    for (let step = 0; step < 400; step += 1) {
      const x = step / 400;
      expect(keyAt(keys, x, 0.9), `no key at ${x}`).not.toBeNull();
    }
  });
});

describe('velocity', () => {
  it('⛔ is louder further down the key', () => {
    expect(velocityAt(10, 100)).toBeLessThan(velocityAt(90, 100));
  });

  it('⛔ is never zero, because zero velocity is a note-OFF', () => {
    // ⚠ A press at the very top of a key would otherwise be a silent note that
    // never releases.
    expect(velocityAt(0, 100)).toBeGreaterThanOrEqual(1);
    expect(velocityAt(-50, 100)).toBeGreaterThanOrEqual(1);
  });

  it('stays inside 1..=127 however absurd the input', () => {
    for (const [y, height] of [
      [0, 100],
      [100, 100],
      [1e9, 100],
      [-1e9, 100],
      [50, 0],
      [Number.NaN, 100],
      [50, Number.NaN],
    ]) {
      const velocity = velocityAt(y as number, height as number);
      expect(velocity).toBeGreaterThanOrEqual(1);
      expect(velocity).toBeLessThanOrEqual(127);
    }
  });
});

describe('the typing bed', () => {
  it('⛔ is keyed on physical position, not on the letter produced', () => {
    // ⛔ `code`, not `key` — so the bed keeps its piano shape on AZERTY and
    // Dvorak, and a held Shift cannot change it.
    for (const code of Object.keys(TYPING_BED)) {
      expect(code).toMatch(/^(Key[A-Z]|Semicolon|Quote)$/);
    }
  });

  it('runs up the scale across the home row', () => {
    const home = ['KeyA', 'KeyS', 'KeyD', 'KeyF', 'KeyG', 'KeyH', 'KeyJ'];
    const notes = home.map((code) => typedNote(code, 48));
    for (let index = 1; index < notes.length; index += 1) {
      const previous = notes[index - 1] ?? null;
      const current = notes[index] ?? null;
      if (previous === null || current === null) continue;
      expect(current).toBeGreaterThan(previous);
    }
    // ⚠ And they are the white keys of one octave — C D E F G A B.
    const semis = home.map((code) => TYPING_BED[code]);
    expect(semis).toEqual([...WHITE_SEMIS]);
  });

  it('⚠ answers null out of range rather than clamping', () => {
    // Clamping would make the top of the bed play the same note several keys
    // running, which reads as a stuck keyboard rather than as the edge.
    expect(typedNote('KeyA', 116)).toBeNull();
    expect(typedNote('Backquote', 48)).toBeNull();
  });
});

describe('clampStart', () => {
  it('⛔ snaps to a C', () => {
    // ⚠ A keyboard starting on F♯ draws a black key at its left edge with no
    // white key under it, which is not a piano.
    for (const start of [1, 5, 13, 61, 70, 99]) {
      expect(clampStart(start, 3) % 12).toBe(0);
    }
  });

  it('keeps the whole board below 127', () => {
    for (const octaves of OCTAVE_RANGES) {
      const start = clampStart(127, octaves);
      expect(start + octaves * 12 - 1).toBeLessThanOrEqual(MAX_NOTE);
      expect(start).toBeGreaterThanOrEqual(0);
    }
  });
});
