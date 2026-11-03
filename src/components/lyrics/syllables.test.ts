import { describe, expect, it } from 'vitest';

import { holds, pieces, syllablesFor } from './syllables';

describe('marking a line into syllables', () => {
  it('drops the hyphen and keeps the space', () => {
    // ⛔ The asymmetry IS the rule, so it is asserted directly rather than
    // inferred from a rendered string.
    expect(pieces('Hel-lo dark-ness my old friend')).toEqual([
      'Hel',
      'lo ',
      'dark',
      'ness ',
      'my ',
      'old ',
      'friend',
    ]);
  });

  it('reads back as the line the vocalist sees, with the hyphens gone', () => {
    // ⛔⛔ THE OBSERVABLE THAT MATTERS. PrompterView concatenates the pieces with
    // nothing between them, so this join is what a singer actually reads off a
    // second monitor. A space lost in `pieces` is a word run together on stage.
    const line = 'Hel-lo dark-ness my old friend';
    expect(pieces(line).join('')).toBe('Hello darkness my old friend');
  });

  it('splits per word when nobody typed a hyphen', () => {
    // ⚠ So an imported .txt is never a no-op: word-level lighting beats
    // highlighting the whole line, and the control always does something.
    expect(pieces('one two three')).toEqual(['one ', 'two ', 'three']);
  });

  it('spreads them across the line and never past its end', () => {
    const out = syllablesFor('Hel-lo world', 1_000, 2_000);
    expect(out.map((s) => s.text)).toEqual(['Hel', 'lo ', 'world']);
    // ⛔ The first lands exactly on the start, so the line lights the instant it
    // begins rather than one syllable late.
    expect(out[0]?.tick).toBe(1_000);
    // ⛔ And the last lands strictly inside the line — a syllable lit after its
    // own line has ended is the bug this bound exists for.
    expect(out.at(-1)?.tick).toBeLessThan(2_000);
    expect(out.map((s) => s.tick)).toEqual([...out.map((s) => s.tick)].sort((a, b) => a - b));
  });

  it('refuses a split that would change nothing', () => {
    // ⚠ One piece is not a split, and an edit that changes nothing must not
    // become an undo step the producer has to press past.
    expect(syllablesFor('friend', 0, 960)).toEqual([]);
    expect(syllablesFor('   ', 0, 960)).toEqual([]);
    expect(syllablesFor('', 0, 960)).toEqual([]);
  });

  it('refuses a line with no span rather than stacking every syllable on one tick', () => {
    // ⚠ Should not occur — a line's end is exclusive and after its start — but a
    // sheet can be hand-edited, and syllables sharing a tick would light all at
    // once for ever.
    expect(syllablesFor('Hel-lo world', 500, 500)).toEqual([]);
    expect(syllablesFor('Hel-lo world', 500, 100)).toEqual([]);
  });

  it('⛔ reads `_` as a hold: the mark goes, the syllable stays one, the space rides on it', () => {
    // TASK-395: `_` holds the syllable before it over one more note. It is
    // markup like the hyphen, so it never reaches a singer, and the space after
    // it must ride on the held syllable or the next word runs into it.
    expect(pieces('Ma-ry had a lamb_ that')).toEqual(['Ma', 'ry ', 'had ', 'a ', 'lamb ', 'that']);
    expect(pieces('lamb__ that').join('')).toBe('lamb that');
    expect(holds('Ma-ry had a lamb__ that')).toEqual([0, 0, 0, 0, 2, 0]);
  });

  it('⛔ drops a rapper’s bar line at the end, as the fit does', () => {
    expect(pieces('flow on the beat /')).toEqual(['flow ', 'on ', 'the ', 'beat']);
  });

  it('⛔ gives a held syllable the time of the notes it holds when spread evenly', () => {
    // Three syllables, the last held over one more: four slots across the line.
    const out = syllablesFor('Hel-lo dark_', 0, 4_000);
    expect(out).toEqual([
      { tick: 0, text: 'Hel' },
      { tick: 1_000, text: 'lo ' },
      { tick: 2_000, text: 'dark' },
    ]);
  });

  it('survives the markup a producer actually types', () => {
    // ⚠ Doubled hyphens, a leading or trailing one, and padded spacing all come
    // from real typing and none of them may produce an empty syllable — an empty
    // piece renders as nothing and silently swallows a beat of the line.
    for (const line of ['-Hel--lo-', '  Hel-lo  world  ', 'Hel - lo']) {
      const out = pieces(line);
      expect(out.every((piece) => piece.trim() !== '')).toBe(true);
    }
  });
});
