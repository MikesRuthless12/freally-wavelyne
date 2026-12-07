import { describe, expect, it } from 'vitest';

import type { PlayedNote } from '../bindings/score';
import { fitLines } from './fit';
import { marks } from './marks';

describe('the Lyric Lane’s lines under a track’s notes (Wavelyne’s TASK-391)', () => {
  /** A quarter on every beat from `from` for `beats`. */
  const quarters = (from: number, beats: number, firstId = 0): PlayedNote[] =>
    Array.from({ length: beats }, (_, i) => ({
      id: firstId + i,
      startTick: from + i * 960,
      lenTicks: 960,
      pitch: 60 + (i % 5),
      vel: 90,
      slideTo: null,
      slideMs: null,
    }));

  it('fits a line of text alone to the onsets in its own span, by the marks', () => {
    // A line from beat 2: "Ma-ry had_ a" — `_` holds "had" over the next note.
    const placed = fitLines(
      [{ startTick: 1920, endTick: 7680, text: 'Ma-ry had_ a', syllables: [] }],
      quarters(0, 8),
    );
    expect(placed.map((p) => [p.text, p.noteId, p.wordStart, p.hyphen, p.held, p.line])).toEqual([
      ['Ma', 2, true, true, false, 0],
      ['ry', 3, false, false, false, 0],
      ['had', 4, true, false, true, 0],
      ['a', 6, true, false, false, 0],
    ]);
    expect(placed[2]!.endTick).toBe(6 * 960);
  });

  it('puts each stamped syllable on the first free onset from its stamp, its word read from the text', () => {
    const placed = fitLines(
      [
        {
          startTick: 0,
          endTick: 3840,
          text: 'Hel-lo world',
          // A stamp a hair early (by ear), and one between notes.
          syllables: [
            { tick: 0, text: 'Hel' },
            { tick: 930, text: 'lo' },
            { tick: 2000, text: 'world' },
          ],
        },
      ],
      quarters(0, 4),
    );
    expect(placed.map((p) => [p.text, p.noteId, p.wordStart, p.hyphen])).toEqual([
      ['Hel', 0, true, true],
      ['lo', 1, false, false],
      ['world', 3, true, false],
    ]);
  });

  it('leaves off what does not fit, and never hyphens a word to nothing', () => {
    const placed = fitLines(
      [{ startTick: 0, endTick: 1920, text: 'won-der-ful', syllables: [] }],
      quarters(0, 4),
    );
    expect(placed.map((p) => [p.text, p.hyphen])).toEqual([
      ['won', true],
      ['der', false],
    ]);
    expect(fitLines([{ startTick: 0, endTick: 960, text: 'la', syllables: [] }], [])).toEqual([]);
  });

  it('⛔ reads a line of text alone by the marks the lane splits it by (`marks.ts`): one reading', () => {
    // Each line's syllables, their words and their holds, as `marks()` reads them — a word going
    // on from the line before (`-ry`), a hold before any syllable (it holds nothing, and takes no
    // note), a word opening with a mark after a space, a rapper's bar line.
    const lines = ['-ry had a lit-tle lamb', '_ la la_ la', 'a -b c', 'ho-ld__ on /', 'won-der-'];
    for (const text of lines) {
      const placed = fitLines(
        [{ startTick: 0, endTick: 64 * 960, text, syllables: [] }],
        quarters(0, 64),
      );
      const read = marks(text);
      expect(
        placed.map((p) => [p.text, p.wordStart, p.hyphen, p.held]),
        text,
      ).toEqual(read.map((m) => [m.syllable, m.wordStart, m.hyphen, m.holds > 0]));
      // Each syllable's onset follows the one before and the notes it holds over.
      let onset = 0;
      read.forEach((m, i) => {
        expect(placed[i]!.noteId, `${text}: ${m.syllable}`).toBe(onset);
        onset += 1 + m.holds;
      });
    }
  });
});
