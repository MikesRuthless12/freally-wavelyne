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
