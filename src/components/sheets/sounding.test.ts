/**
 * ⛔⛔ **THE NOTE LIT AT A TICK IS THE ONE SOUNDING** — Phase M4, TASK-394 (PRD FR-108).
 *
 * The reader lights what `soundingAtTick` answers; this holds that answer to the stage's own rule
 * (`src/stage/sounding.ts`' `soundingAt`, the plugin's schedule's) at every tick, for a melodic
 * track and a drum track, heard and not — and the full score's ids to it: the engraver gives each
 * track's notes ids of their own (`scoreInput`'s `noteOffsets`), and each still sounds, under its
 * id in the score, when its own track's note does.
 */
import { describe, expect, it } from 'vitest';

import type { Arrangement, PlayedNote } from '../../bindings/score';
import type { TrackSheet } from '../../score/lib/bridge-types';
import { PAPER } from '../../sheets/look';
import { scoreInput, type SheetWords, type TrackOf } from '../../sheets/track';
import { soundingAt } from '../../stage/sounding';
import { soundingAtTick, soundingLines } from './sounding';

const note = (id: number, startTick: number, lenTicks: number, pitch = 60): PlayedNote => ({
  id,
  startTick,
  lenTicks,
  pitch,
  vel: 90,
  slideTo: null,
  slideMs: null,
});

const sheet = (notes: PlayedNote[], more: Partial<TrackSheet> = {}): TrackSheet => ({
  name: 'Keys',
  family: 'keys',
  plays: 'melody',
  strings: 0,
  notes,
  fretted: null,
  frets: [],
  strokes: [],
  kit: null,
  symbols: [],
  lyrics: null,
  ...more,
});

/** A melody with overlaps, a chord, a held note and a one-tick note. */
const MELODY = [
  note(0, 0, 960, 60),
  note(1, 0, 1920, 64),
  note(2, 480, 960, 67),
  note(3, 1920, 1, 72),
  note(4, 1921, 3000, 71),
  note(5, 3840, 480, 69),
];
/** Hits shorter than a sixteenth, and one longer. */
const DRUMS = [
  note(0, 0, 10, 36),
  note(1, 120, 10, 42),
  note(2, 960, 600, 38),
  note(3, 1200, 1, 42),
];

/** `notes` as Handscore's arrangement holds a part, for the stage's rule. */
const asMelody = (notes: PlayedNote[], muted = false) =>
  ({
    parts: [{ kind: 'melody', notes, muted, solo: false, locked: false }],
    drums: null,
  }) as unknown as Arrangement;
const asDrums = (notes: PlayedNote[], muted = false) =>
  ({ parts: [], drums: { notes, muted, solo: false } }) as unknown as Arrangement;

const sorted = (ids: Iterable<number>) => [...ids].sort((a, b) => a - b);
const TICKS = Array.from({ length: 1400 }, (_, i) => i * 4 - 20);

describe('⛔ the notes sounding at a tick: the stage’s rule (TASK-394)', () => {
  it('is the stage’s answer at every tick, for a melodic track', () => {
    const lines = soundingLines([{ trackId: 'a', sheet: sheet(MELODY) }]);
    for (const tick of TICKS) {
      expect(sorted(soundingAtTick(lines, tick, () => true)), `tick ${tick}`).toEqual(
        sorted(soundingAt(asMelody(MELODY), tick)),
      );
    }
  });

  it('is the stage’s answer at every tick, for drums: each hit lit a sixteenth at least', () => {
    const lines = soundingLines([
      { trackId: 'd', sheet: sheet(DRUMS, { family: 'drums', plays: null }) },
    ]);
    for (const tick of TICKS) {
      expect(sorted(soundingAtTick(lines, tick, () => true)), `tick ${tick}`).toEqual(
        sorted(soundingAt(asDrums(DRUMS), tick)),
      );
    }
  });

  it('lights nothing of a track the mixer does not hear, as the stage lights nothing muted', () => {
    const lines = soundingLines([{ trackId: 'a', sheet: sheet(MELODY) }]);
    for (const tick of TICKS) {
      expect(soundingAtTick(lines, tick, () => false).size).toBe(0);
      expect(soundingAt(asMelody(MELODY, true), tick).size).toBe(0);
    }
  });

  it('reads the notes in time whatever order they came in', () => {
    const shuffled = [...MELODY].reverse();
    const lines = soundingLines([{ trackId: 'a', sheet: sheet(shuffled) }]);
    for (const tick of TICKS) {
      expect(sorted(soundingAtTick(lines, tick, () => true))).toEqual(
        sorted(soundingAt(asMelody(MELODY), tick)),
      );
    }
  });
});

const WORDS: SheetWords = {
  pageLabel: (n, total) => `PAGE ${n}/${total}`,
  detail: () => '',
  untitled: 'Untitled',
  score: 'Full score',
  lead: 'Lead sheet',
};

const MAPS = {
  ppq: 960,
  title: 'Song',
  tempos: [{ tick: 0, bpm: 120, curve: 'instant' as const }],
  metres: [{ tick: 0, numerator: 4, denominator: 4 }],
  keys: [{ tick: 0, root: 0, scale: 'major' as const }],
  markers: [],
};

describe('⛔ the full score’s ids (TASK-394): no two notes share one', () => {
  const a: TrackOf = { trackId: 'a', sheet: sheet(MELODY) };
  const b: TrackOf = {
    trackId: 'b',
    sheet: sheet([note(0, 0, 960, 40), note(1, 960, 960, 43)], {
      family: 'guitar',
      plays: 'bass',
      frets: [
        {
          noteId: 1,
          startTick: 960,
          lenTicks: 960,
          string: 0,
          fret: 3,
          finger: 2,
          barreTo: null,
          technique: 'pick',
          slideFrom: null,
        },
      ],
      strokes: [
        {
          tick: 960,
          strings: [0],
          direction: 'down',
          by: 'pick',
          vel: 90,
          notes: [1],
        },
      ],
    }),
  };
  const d: TrackOf = { trackId: 'd', sheet: sheet(DRUMS, { family: 'drums', plays: null }) };
  // ⛔ The engraver's own numbering, as the reader engraves the score with it.
  const offsets = scoreInput([a, b, d], MAPS, WORDS, PAPER).noteOffsets!;

  it('reads each track’s notes under their ids in the score', () => {
    expect([...offsets]).toEqual([
      ['a', 0],
      ['b', 6],
      ['d', 8],
    ]);
    const lines = soundingLines([a, b, d], offsets);
    const ids = lines.flatMap((line) => line.notes.map((n) => n.id));
    expect(new Set(ids).size).toBe(ids.length);
    expect(lines.map((line) => line.notes.map((n) => n.id))).toEqual([
      [0, 1, 2, 3, 4, 5],
      [6, 7],
      [8, 9, 10, 11],
    ]);
    // ⚠ A track's own sheet: its ids as `sheets_get` gave them.
    expect(soundingLines([b])[0]!.notes.map((n) => n.id)).toEqual([0, 1]);
  });

  it('lights each track’s own notes, by the mixer’s answer for that track', () => {
    const lines = soundingLines([a, b, d], offsets);
    // At tick 0: the melody's 0 and 1, the bass's 0 (now 6), the kick (now 8).
    expect(sorted(soundingAtTick(lines, 0, () => true))).toEqual([0, 1, 6, 8]);
    // The melody muted: only the bass and the kit — never the melody's 0 by another's id.
    expect(sorted(soundingAtTick(lines, 0, (track) => track !== 'a'))).toEqual([6, 8]);
  });
});

describe('⛔⛔ the reader follows the notes the engine plays (step 4)', () => {
  const tagged = new Map([
    [101, { id: 0, tick: 0, trackId: 'a' }],
    [102, { id: 1, tick: 960, trackId: 'a' }],
    [201, { id: 2, tick: 960, trackId: 'b' }],
  ]);
  const everyone = () => true;

  it('pairs a sheet’s notes with their tags by their own tick and pitch, under the sheet’s ids', async () => {
    const { taggedNotes } = await import('./sounding');
    const notes = [
      { id: 0, startTick: 0, lenTicks: 960, pitch: 60, vel: 90, slideTo: null, slideMs: null },
      { id: 1, startTick: 960, lenTicks: 960, pitch: 62, vel: 90, slideTo: null, slideMs: null },
    ];
    const tracks = [
      {
        trackId: 't',
        sheet: {
          name: 'T',
          family: 'keys',
          plays: 'melody',
          strings: 0,
          notes,
          fretted: null,
          frets: [],
          strokes: [],
          kit: null,
          symbols: [],
          lyrics: null,
          tags: [
            [0, 60, 7],
            [960, 62, 8],
            [1920, 64, 9],
          ],
        },
      },
    ] as unknown as Parameters<typeof taggedNotes>[0];
    expect([...taggedNotes(tracks, new Map([['t', 10]]))]).toEqual([
      [7, { id: 10, tick: 0, trackId: 't' }],
      [8, { id: 11, tick: 960, trackId: 't' }],
    ]);
  });

  it('underlines what plays on a heard track, and stands at the last note started', async () => {
    const { playedOn } = await import('./sounding');
    const heardA = (track: string) => track === 'a';
    const played = playedOn(tagged, new Set([101, 201]), [102], null, heardA);
    expect([...played.sounding]).toEqual([0]);
    expect(played.last).toEqual({ id: 1, tick: 960, trackId: 'a' });
    // Nothing new started: it stays where it was.
    expect(playedOn(tagged, new Set(), [], played.last, everyone).last).toEqual(played.last);
    // A first reading: the furthest note sounding.
    expect(playedOn(tagged, new Set([101, 102]), [], null, everyone).last?.id).toBe(1);
  });

  it('⛔ turns the page once the page’s last note has started, and not before', async () => {
    const { pageEnds, standAt } = await import('./sounding');
    const paper = {
      heads: new Map([
        [0, [{ page: 0 }]],
        [1, [{ page: 0 }]],
        [2, [{ page: 1 }]],
      ]),
      measures: [
        { page: 0, start: 0 },
        { page: 1, start: 1920 },
      ],
    };
    const notes = new Map([
      [1, { id: 0, tick: 0, trackId: 'a' }],
      [2, { id: 1, tick: 960, trackId: 'a' }],
      [3, { id: 2, tick: 1920, trackId: 'a' }],
    ]);
    const ends = pageEnds(notes, paper);
    expect(standAt(paper, ends, null)).toBe(0);
    expect(standAt(paper, ends, notes.get(1)!)).toBe(0);
    // Page 0's last note: the reader is on page 1's first measure already.
    expect(standAt(paper, ends, notes.get(2)!)).toBe(1920);
    // The last page's last note has nowhere further to go.
    expect(standAt(paper, ends, notes.get(3)!)).toBe(1920);
  });
});
