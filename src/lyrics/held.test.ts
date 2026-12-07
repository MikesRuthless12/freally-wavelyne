/**
 * ⛔⛔ **A `_` HOLD UNDER THE NOTES, ON A LINE THE LANE HAS SPLIT** — TASK-395 (one lyrics feature),
 * on TASK-391's sheets.
 *
 * The Lyric Lane splits a typed line onto its notes (`lyrics_craft`'s `place`): each syllable a
 * stamp on its note's onset, and a `_` holding the syllable before it over one more note — that
 * note taking no word. `fitLines` set a stamped line's syllables with `held: false` always, so the
 * hold was lost on every split line: no extender under the notes, and the held note's head lit
 * with no word under it. Read from the line's own marks (`marks.ts`) now, as an unsplit line's
 * always were.
 */
import { describe, expect, it } from 'vitest';

import type { PlayedNote } from '../bindings/score';
import type { SongMaps, TrackSheet } from '../score/lib/bridge-types';
import { engraveSvg } from '../sheets/engraver';
import { PAPER } from '../sheets/look';
import { trackInput, type SheetWords } from '../sheets/track';
import { fitLines, type LaneLine } from './fit';

/** A quarter on every beat. */
const quarters = (beats: number): PlayedNote[] =>
  Array.from({ length: beats }, (_, i) => ({
    id: i,
    startTick: i * 960,
    lenTicks: 960,
    pitch: 64 + (i % 3),
    vel: 90,
    slideTo: null,
    slideMs: null,
  }));

/** "Ma-ry had_ a lamb" split as the lane splits it: one stamp per syllable, the hold skipped. */
const SPLIT: LaneLine = {
  startTick: 0,
  endTick: 6 * 960,
  text: 'Ma-ry had_ a lamb',
  syllables: [
    { tick: 0, text: 'Ma' },
    { tick: 960, text: 'ry ' },
    { tick: 1920, text: 'had ' },
    // ⚠ Beat 4 is held by "had": no stamp there.
    { tick: 3840, text: 'a ' },
    { tick: 4800, text: 'lamb' },
  ],
};

describe('⛔ a `_` hold on a split line (TASK-395)', () => {
  it('holds its syllable to the end of the next note, which takes no word', () => {
    const placed = fitLines([SPLIT], quarters(6));
    expect(placed.map((p) => [p.text, p.noteId, p.held, p.endTick])).toEqual([
      ['Ma', 0, false, 960],
      ['ry', 1, false, 1920],
      ['had', 2, true, 3840],
      ['a', 4, false, 4800],
      ['lamb', 5, false, 5760],
    ]);
  });

  it('draws its extender under the notes on the sheet', () => {
    const maps: SongMaps = {
      ppq: 960,
      title: 'Held',
      tempos: [{ tick: 0, bpm: 100, curve: 'instant' }],
      metres: [{ tick: 0, numerator: 4, denominator: 4 }],
      keys: [{ tick: 0, root: 0, scale: 'major' }],
      markers: [],
    };
    const words: SheetWords = {
      pageLabel: (n, total) => `PAGE ${n}/${total}`,
      detail: () => 'C major',
      untitled: 'Untitled',
      score: 'Full score',
      lead: 'Lead sheet',
    };
    const lyrics = {
      id: 'l1',
      linkedTrackId: 't',
      name: 'Verse',
      lines: [SPLIT],
    } as unknown as TrackSheet['lyrics'];
    const sheet: TrackSheet = {
      name: 'Vox',
      family: 'keys',
      plays: 'melody',
      strings: 0,
      notes: quarters(6),
      fretted: null,
      frets: [],
      strokes: [],
      kit: null,
      symbols: [],
      lyrics,
    };
    const { pages, engraved } = engraveSvg(trackInput({ trackId: 't', sheet }, maps, words, PAPER));
    // ⛔ The extender: a thin rule from "had" on under the held note (`engrave.ts`' `joinWords`).
    expect(pages.join('').match(/height="0\.9"/g)?.length ?? 0).toBeGreaterThan(0);
    // …and "had" is sung on both notes: its own and the one it holds over.
    const had = engraved.syllables.find((s) => s.text === 'had');
    expect(had?.ids).toEqual([2, 3]);
  });
});
