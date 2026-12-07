/**
 * ⛔ **A typed line read by its marks, as the score reads it** — TASK-395.
 *
 * The cases are `wavelyne_score::lyrics`' own (`a_line_reads_into_its_marked_
 * syllables`, `a_line_reads_into_syllables_and_holds`): the page's count of sung
 * syllables must be the fit's, or the ticks `lyrics_craft` places for a line
 * would land on the wrong pieces.
 */

import { describe, expect, it } from 'vitest';

import { marks } from './marks';

const shape = (text: string) =>
  marks(text).map((m) => [m.syllable, m.wordStart, m.hyphen, m.holds] as const);

describe('⛔ a typed line, read by its marks (the score’s own cases)', () => {
  it('reads `-` between syllables and `_` as holds, a trailing `/` dropped', () => {
    expect(shape('Ma-ry had a lamb__ /')).toEqual([
      ['Ma', true, true, 0],
      ['ry', false, false, 0],
      ['had', true, false, 0],
      ['a', true, false, 0],
      ['lamb', true, false, 2],
    ]);
  });

  it('holds nothing with a hold before any syllable, and keeps a full stop as the words’ own', () => {
    expect(marks('_ /')).toEqual([]);
    expect(shape('so. _')).toEqual([['so.', true, false, 1]]);
  });

  it('carries a word across a line’s end: `Ma-` goes on, `-ry` goes on from before', () => {
    expect(shape('little Ma-')).toEqual([
      ['little', true, false, 0],
      ['Ma', true, true, 0],
    ]);
    expect(shape('-ry had')).toEqual([
      ['ry', false, false, 0],
      ['had', true, false, 0],
    ]);
  });

  it('lets the space after a word ride on its last syllable, so the pieces read as the line', () => {
    const line = 'Hel-lo dark_ ness, my old friend';
    expect(
      marks(line)
        .map((m) => m.text)
        .join(''),
    ).toBe('Hello dark ness, my old friend');
  });
});
