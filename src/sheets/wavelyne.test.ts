/**
 * ⛔⛔ **ANY MIDI TRACK ENGRAVED, ON WAVELYNE'S MAPS** — Phase M4, TASK-391, TASK-392 (PRD FR-105,
 * FR-106). What `sheets_get` answers (`TrackSheet`, `SongMaps`) engraved as the Sheets panel and the
 * stage's desk engrave it (`track.ts`), checked on the SVG and the element map:
 *
 * - a song in 4/4 → 7/8 → 3/4, **bar for bar**: each bar's metre, its notes and its rests;
 * - a key change, printed where it comes in with the old key cancelled;
 * - treble, bass or grand staff from the track's range;
 * - rehearsal marks from the markers, multi-measure rests for every run of silent bars — never
 *   across a change of metre — and pages like paper (a title, *page n of N*);
 * - a guitar's six-line TAB, a bass's four (five on the 5-string), the drums' R / L / RF / LF;
 * - the words under their notes; a lead sheet's chord symbols; a score of any number of tracks.
 */
import { describe, expect, it } from 'vitest';

import type { FretEvent, KitPlan, PlayedNote } from '../bindings/score';
import type { SongMaps, TrackSheet } from '../score/lib/bridge-types';
import { engraveSvg } from './engraver';
import { pageAt } from './measures';
import { staffByRange } from './engrave';
import { PAPER } from './look';
import { barsOf } from './metre';
import { quantize } from './quantize';
import {
  leadInput,
  scoreInput,
  trackInput,
  withNotes,
  type SheetWords,
  type TrackOf,
} from './track';

const SEVEN = 7 * 480;
const WORDS: SheetWords = {
  pageLabel: (n, total) => `PAGE ${n}/${total}`,
  detail: () => 'C major',
  untitled: 'Untitled',
  score: 'Full score',
  lead: 'Lead sheet',
};

let next = 0;
const note = (startTick: number, lenTicks: number, pitch: number): PlayedNote => ({
  id: next++,
  startTick,
  lenTicks,
  pitch,
  vel: 90,
  slideTo: null,
  slideMs: null,
});

function maps(more: Partial<SongMaps> = {}): SongMaps {
  return {
    ppq: 960,
    title: 'Odd Time',
    tempos: [{ tick: 0, bpm: 100, curve: 'instant' }],
    metres: [{ tick: 0, numerator: 4, denominator: 4 }],
    keys: [{ tick: 0, root: 0, scale: 'major' }],
    markers: [],
    ...more,
  };
}

function sheet(notes: PlayedNote[], more: Partial<TrackSheet> = {}): TrackSheet {
  return {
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
  };
}

const count = (svg: string, pattern: RegExp) => svg.match(pattern)?.length ?? 0;

/** Each event of `measure` as `value + dots + (r for a rest) + (~ tied on)`. */
const shape = (events: ReturnType<typeof quantize>[number]['events']) =>
  events.map(
    (e) => `${e.value}${e.dots ? '.' : ''}${e.keys.length === 0 ? 'r' : ''}${e.tie ? '~' : ''}`,
  );

describe('a song in 4/4 → 7/8 → 3/4, engraved bar for bar (TASK-391)', () => {
  next = 0;
  const odd = maps({
    metres: [
      { tick: 0, numerator: 4, denominator: 4 },
      { tick: 3840, numerator: 7, denominator: 8 },
      { tick: 3840 + 2 * SEVEN, numerator: 3, denominator: 4 },
    ],
  });
  const three = 3840 + 2 * SEVEN;
  const notes = [
    // Bar 1, 4/4: four quarters.
    ...[0, 960, 1920, 2880].map((t, i) => note(t, 960, 60 + i)),
    // Bar 2, 7/8: seven eighths.
    ...Array.from({ length: 7 }, (_, i) => note(3840 + i * 480, 480, 67 + (i % 3))),
    // Bar 3, 7/8: a dotted half and an eighth.
    note(3840 + SEVEN, 2880, 72),
    note(3840 + SEVEN + 2880, 480, 71),
    // Bar 4, 3/4: three quarters; bar 5 rests; bar 6 a dotted half.
    ...[0, 960, 1920].map((t) => note(three + t, 960, 69)),
    note(three + 2 * 2880, 2880, 67),
  ];
  const track: TrackOf = { trackId: 't', sheet: sheet(notes) };
  const input = trackInput(track, odd, WORDS, PAPER);
  const { pages, engraved } = engraveSvg(input);
  const svg = pages.join('\n');

  it('sets each bar in its own metre, the time signature printed where it changes', () => {
    expect(engraved.columns.map((c) => [c.bar, c.bars, c.sig.join('/')])).toEqual([
      [0, 1, '4/4'],
      [1, 1, '7/8'],
      [2, 1, '7/8'],
      [3, 1, '3/4'],
      [4, 1, '3/4'],
      [5, 1, '3/4'],
    ]);
    expect(count(svg, /class="vf-timesignature"/g)).toBe(3);
    expect(engraved.measures.map((m) => [m.start, m.end - m.start])).toEqual([
      [0, 3840],
      [3840, SEVEN],
      [3840 + SEVEN, SEVEN],
      [three, 2880],
      [three + 2880, 2880],
      [three + 2 * 2880, 2880],
    ]);
  });

  it('fills each bar with exactly its own ticks: its notes and its rests', () => {
    const measures = quantize(notes, barsOf(odd.metres, three + 3 * 2880), three + 3 * 2880);
    expect(measures.map((m) => shape(m.events))).toEqual([
      ['q', 'q', 'q', 'q'],
      ['8', '8', '8', '8', '8', '8', '8'],
      ['h.', '8'],
      ['q', 'q', 'q'],
      ['wr'],
      ['h.'],
    ]);
    for (const m of measures) {
      expect(
        m.events.reduce((sum, e) => sum + e.dur, 0),
        `bar ${m.index + 1}`,
      ).toBe(m.length);
    }
  });

  it('heads every note, each in its own bar, in order', () => {
    for (const n of notes) {
      const box = engraved.heads.get(n.id)?.[0];
      expect(box, `${n.id}`).toBeDefined();
      const bar = engraved.measures.find((m) => n.startTick >= m.start && n.startTick < m.end)!;
      expect(pageAt(engraved, n.startTick)).toBe(bar.page);
    }
  });

  it('is a page like paper: its title, its name, page n of N', () => {
    expect(engraved.pages).toBe(1);
    expect(svg).toContain('>Keys<');
    expect(svg).toContain('>C major<');
    // The title in the dot print: drawn dot by dot, never as text.
    expect(svg).not.toContain('>ODD TIME<');
  });
});

describe('a key that changes (TASK-391)', () => {
  next = 0;
  // F♯4 in every bar: a sharp in C, nothing in D.
  const notes = [0, 3840, 7680, 11520].map((t) => note(t, 3840, 66));
  const keyed = maps({
    keys: [
      { tick: 0, root: 0, scale: 'major' },
      { tick: 7680, root: 2, scale: 'major' },
    ],
  });
  const { pages, engraved } = engraveSvg(
    trackInput({ trackId: 'k', sheet: sheet(notes) }, keyed, WORDS, PAPER),
  );
  const svg = pages.join('\n');

  it('prints the new key where it comes in, and writes each bar in its key', () => {
    expect(engraved.columns.map((c) => c.key)).toEqual(['C', 'C', 'D', 'D']);
    // The opening's C (no glyphs, still a signature) and the change to D inside the system.
    expect(count(svg, /class="vf-keysignature"/g)).toBe(2);
  });
});

describe('the staff from the track’s range (TASK-391)', () => {
  const run = (lo: number, hi: number) =>
    Array.from({ length: 20 }, (_, i) => note(i * 240, 240, lo + Math.round(((hi - lo) * i) / 19)));

  it('is the treble for a line up high, the bass down low, a grand staff across both', () => {
    expect(staffByRange(run(57, 81))).toBe('treble');
    expect(staffByRange(run(28, 55))).toBe('bass');
    expect(staffByRange(run(36, 84))).toBe('grand');
    expect(staffByRange([])).toBe('treble');
  });

  it('engraves a wide track on two braced staves', () => {
    const { pages } = engraveSvg(
      trackInput({ trackId: 'w', sheet: sheet(run(36, 84)) }, maps(), WORDS, PAPER),
    );
    expect(count(pages[0]!, /class="vf-clef"/g)).toBeGreaterThanOrEqual(2);
  });
});

describe('rehearsal marks and multi-measure rests (TASK-391)', () => {
  next = 0;
  // Plays bar 1, rests bars 2–7 (7/8 from bar 6), plays bar 8.
  const metres = [
    { tick: 0, numerator: 4, denominator: 4 },
    { tick: 5 * 3840, numerator: 7, denominator: 8 },
  ];
  const last = 5 * 3840 + 2 * SEVEN;
  const notes = [note(0, 3840, 60), note(last, SEVEN, 62)];
  const marked = maps({
    metres,
    markers: [
      { tick: 0, name: 'Intro', color: 0 },
      { tick: 3840, name: 'Verse', color: 0 },
    ],
  });
  const { pages, engraved } = engraveSvg(
    trackInput({ trackId: 'r', sheet: sheet(notes) }, marked, WORDS, PAPER),
  );
  const svg = pages.join('\n');

  it('marks each section, and rests every silent run as one rest — split where the metre changes', () => {
    expect(engraved.columns.map((c) => [c.bar, c.bars, c.mark ?? ''])).toEqual([
      [0, 1, 'Intro'],
      [1, 4, 'Verse'],
      [5, 2, ''],
      [7, 1, ''],
    ]);
    expect(svg).toContain('>Intro<');
    expect(svg).toContain('>Verse<');
    // One measure box a column: a multi-measure rest is one stretch for the playhead.
    expect(engraved.measures.map((m) => m.end - m.start)).toEqual([
      3840,
      4 * 3840,
      2 * SEVEN,
      SEVEN,
    ]);
    // Every tick of the song is in a measure: the playhead is never lost.
    for (let tick = 0; tick < last + SEVEN; tick += 480) {
      expect(
        engraved.measures.some((m) => tick >= m.start && tick < m.end),
        `${tick}`,
      ).toBe(true);
    }
  });

  it('runs a long track onto more pages, each its page n of N', () => {
    next = 0;
    const long = Array.from({ length: 96 }, (_, bar) =>
      [0, 960, 1920, 2880].map((t) => note(bar * 3840 + t, 960, 60 + (bar % 12))),
    ).flat();
    const { pages: many, engraved: map } = engraveSvg(
      trackInput({ trackId: 'l', sheet: sheet(long) }, maps(), WORDS, PAPER),
    );
    expect(map.pages).toBeGreaterThan(2);
    expect(many).toHaveLength(map.pages);
  });
});

/** Notes on `tuning`'s strings, each `[tick, string, fret]`, and the plan's frets for them. */
function fretted(tuning: number[], played: [number, number, number][]) {
  const notes: PlayedNote[] = [];
  const frets: FretEvent[] = [];
  played.forEach(([tick, string, fret], i) => {
    notes.push({
      id: i,
      startTick: tick,
      lenTicks: 480,
      pitch: tuning[string]! + fret,
      vel: 90,
      slideTo: null,
      slideMs: null,
    });
    frets.push({
      noteId: i,
      startTick: tick,
      lenTicks: 480,
      string,
      fret,
      finger: fret ? 1 : 0,
      barreTo: null,
      technique: 'pick',
      slideFrom: null,
    });
  });
  return { notes, frets };
}

describe('TAB: a guitar’s six lines, a bass’s four or five (TASK-392)', () => {
  it('sets a guitar over a six-line TAB, every number the plan’s, a chord diagram where it changes', () => {
    const guitar = fretted(
      [40, 45, 50, 55, 59, 64],
      [
        [0, 1, 3],
        [0, 2, 2],
        [0, 3, 0],
        [0, 4, 1],
        [0, 5, 0],
        [1920, 0, 3],
        [1920, 1, 2],
        [1920, 2, 0],
        [1920, 3, 0],
        [1920, 4, 0],
        [1920, 5, 3],
      ],
    );
    const s = sheet(guitar.notes, {
      family: 'guitar',
      plays: 'chords',
      strings: 6,
      frets: guitar.frets,
      strokes: [
        { tick: 0, strings: [1, 2, 3, 4, 5], direction: 'down', by: 'pick', vel: 90 },
        { tick: 1920, strings: [0, 1, 2, 3, 4, 5], direction: 'up', by: 'pick', vel: 90 },
      ],
      fretted: {
        tuning: [40, 45, 50, 55, 59, 64],
        frets: 20,
        scaleLengthMm: 648,
        nutWidthMm: 43,
        techniques: [],
        defaultTechnique: 'pick',
        fretWire: null,
      },
    });
    const { pages, engraved } = engraveSvg(
      trackInput({ trackId: 'g', sheet: s }, maps(), WORDS, PAPER),
    );
    const svg = pages.join('');
    for (const f of guitar.frets)
      expect(engraved.tabs.get(f.noteId)).toEqual({ string: f.string, fret: f.fret });
    expect(count(svg, /class="vf-chord-diagram"/g)).toBe(2);
    expect(count(svg, /class="vf-strum"/g)).toBe(2);
    expect(count(svg, /class="vf-tabnote"/g)).toBe(2);
  });

  for (const [strings, tuning] of [
    [4, [28, 33, 38, 43]],
    [5, [23, 28, 33, 38, 43]],
  ] as const) {
    it(`sets a ${strings}-string bass on the bass clef over a ${strings}-line TAB, no diagram`, () => {
      const bass = fretted(
        [...tuning],
        [
          [0, 0, 3],
          [480, 1, 2],
          [960, strings - 1, 0],
          [1440, 0, 0],
        ],
      );
      const s = sheet(bass.notes, {
        family: 'bass',
        plays: 'bass',
        strings,
        frets: bass.frets,
        fretted: {
          tuning: [...tuning],
          frets: 20,
          scaleLengthMm: 864,
          nutWidthMm: 40,
          techniques: [],
          defaultTechnique: 'pick',
          fretWire: null,
        },
      });
      const input = trackInput({ trackId: 'b', sheet: s }, maps(), WORDS, PAPER);
      expect(input.music.lines[0]!.fretted?.strings).toBe(strings);
      expect(input.music.lines[0]!.fretted?.bass).toBe(true);
      const { pages, engraved } = engraveSvg(input);
      for (const f of bass.frets)
        expect(engraved.tabs.get(f.noteId)).toEqual({ string: f.string, fret: f.fret });
      expect(pages.join('')).not.toContain('vf-chord-diagram');
      // The highest string on the top line: a TAB of exactly `strings` lines.
      const lowest = engraved.heads.get(bass.frets[0]!.noteId)!.at(-1)!;
      const highest = engraved.heads.get(bass.frets[2]!.noteId)!.at(-1)!;
      expect(lowest.y - highest.y).toBeCloseTo((strings - 1) * 13 * 0.62, 3);
    });
  }
});

describe('the drum sheet’s sticking: R, L, RF, LF (TASK-392)', () => {
  it('writes each hit’s limb under it, from the kit’s plan', () => {
    next = 0;
    const hits = [
      note(0, 60, 36),
      note(0, 60, 42),
      note(480, 60, 42),
      note(960, 60, 38),
      note(1440, 60, 44),
    ];
    const limbs = ['rightFoot', 'rightHand', 'rightHand', 'leftHand', 'leftFoot'] as const;
    const kit: KitPlan = {
      events: hits.map((h, i) => ({
        noteId: h.id,
        startTick: h.startTick,
        pitch: h.pitch,
        vel: 90,
        piece: 'snare',
        limb: limbs[i]!,
        stroke: 'tap',
        technique: 'normal',
        level: 'normal',
        heightCm: 5,
        layered: [],
      })) as unknown as KitPlan['events'],
      hats: [],
      implement: 'sticks',
      doublePedal: false,
      notOnKit: [],
      unplayable: [],
    };
    const s = sheet(hits, { name: 'Drums', family: 'drums', plays: null, kit });
    const input = trackInput({ trackId: 'd', sheet: s }, maps(), WORDS, PAPER);
    expect(input.kind).toBe('drums');
    const { pages, engraved } = engraveSvg(input);
    const svg = pages.join('');
    for (const said of ['R', 'L', 'RF', 'LF']) expect(svg).toContain(`>${said}<`);
    expect(count(svg, />R</g)).toBe(2);
    for (const h of hits) expect(engraved.heads.get(h.id), `${h.id}`).toBeDefined();
    expect(count(svg, /class="vf-keysignature"/g)).toBe(0);
  });
});

describe('words, a lead sheet and a score of every track (TASK-391)', () => {
  next = 0;
  const melody = [0, 960, 1920, 2880].map((t) => note(t, 960, 72));
  const chords = [0, 1920].flatMap((t, i) =>
    (i === 0 ? [60, 64, 67] : [65, 69, 72]).map((p) => note(t, 1920, p)),
  );
  const lyrics = {
    id: 'l',
    linkedTrackId: 'm',
    name: 'Verse',
    lines: [{ startTick: 0, endTick: 3840, text: 'Ma-ry had a', syllables: [] }],
  };
  const sung: TrackOf = { trackId: 'm', sheet: sheet(melody, { name: 'Vox', lyrics: lyrics }) };
  const played: TrackOf = {
    trackId: 'c',
    sheet: sheet(chords, {
      name: 'Piano',
      plays: 'chords',
      symbols: [
        [0, 'C'],
        [1920, 'F'],
      ],
    }),
  };

  it('sets the Lyric Lane’s words under their notes', () => {
    const { engraved } = engraveSvg(trackInput(sung, maps(), WORDS, PAPER));
    expect(engraved.syllables.map((s) => s.text)).toEqual(['Ma', 'ry', 'had', 'a']);
  });

  it('prints a lead sheet: the melody, its words, the chords’ symbols over it', () => {
    const { pages, engraved } = engraveSvg(leadInput(sung, played, maps(), WORDS, PAPER));
    const svg = pages.join('');
    expect(svg).toContain('>C<');
    expect(svg).toContain('>F<');
    expect(svg).toContain('>Lead sheet · Vox<');
    expect(engraved.syllables).toHaveLength(4);
  });

  it('scores any number of tracks, each its own staff and name, the drums at the foot', () => {
    const many: TrackOf[] = Array.from({ length: 12 }, (_, i) => ({
      trackId: `t${i}`,
      sheet: sheet([note(i * 240, 240, 60 + i)], { name: `Track ${i + 1}` }),
    }));
    const drums: TrackOf = {
      trackId: 'd',
      sheet: sheet([note(0, 60, 36)], { name: 'Kit', family: 'drums', plays: null }),
    };
    const input = scoreInput([drums, ...many], maps(), WORDS, PAPER);
    expect(input.music.lines.map((l) => l.id)).toEqual([...many.map((t) => t.trackId), 'd']);
    const { pages, engraved } = engraveSvg(input);
    for (const t of many) expect(pages[0]).toContain(`>${t.sheet.name}<`);
    expect(pages[0]).toContain('>Kit<');
    // Each track's note under its id in the score (`noteOffsets`: each track's ids its own).
    for (const t of [...many, drums]) {
      const id = t.sheet.notes[0]!.id + input.noteOffsets!.get(t.trackId)!;
      expect(engraved.heads.get(id), t.trackId).toHaveLength(1);
    }
    // Only the tracks that hold a note get a sheet (owner, 2026-11-02).
    expect(withNotes([...many, { trackId: 'e', sheet: sheet([]) }])).toHaveLength(12);
  });
});

describe('⛔ the full score’s note ids: each track’s its own (TASK-391, TASK-394)', () => {
  /** Notes numbered from 0, as `sheets_get` numbers every track's. */
  const own = (pitches: number[]): PlayedNote[] =>
    pitches.map((pitch, id) => ({
      id,
      startTick: id * 960,
      lenTicks: 960,
      pitch,
      vel: 90,
      slideTo: null,
      slideMs: null,
    }));
  const keys: TrackOf = { trackId: 'keys', sheet: sheet(own([72, 74, 76]), { name: 'Keys' }) };
  const tuning = [40, 45, 50, 55, 59, 64];
  const strung = fretted(tuning, [
    [0, 1, 3],
    [960, 2, 2],
  ]);
  const guitar: TrackOf = {
    trackId: 'gtr',
    sheet: sheet(strung.notes, {
      name: 'Guitar',
      family: 'guitar',
      plays: 'melody',
      strings: 6,
      frets: strung.frets,
      strokes: [{ tick: 0, strings: [1], direction: 'down', by: 'pick', vel: 90, notes: [0] }],
      fretted: {
        tuning,
        frets: 20,
        scaleLengthMm: 648,
        nutWidthMm: 43,
        techniques: [],
        defaultTechnique: 'pick',
        fretWire: null,
      },
    }),
  };
  const hits = own([36, 38]);
  const drums: TrackOf = {
    trackId: 'kit',
    sheet: sheet(hits, {
      name: 'Drums',
      family: 'drums',
      plays: null,
      kit: {
        events: hits.map((h) => ({
          noteId: h.id,
          startTick: h.startTick,
          pitch: h.pitch,
          vel: 90,
          piece: 'snare',
          limb: 'rightHand',
          stroke: 'tap',
          technique: 'normal',
          level: 'normal',
          heightCm: 5,
          layered: [],
        })),
        hats: [],
        implement: 'sticks',
        doublePedal: false,
        notOnKit: [],
        unplayable: [],
      } as unknown as KitPlan,
    }),
  };

  it('moves each track’s ids past those of the tracks before it, and says by how much', () => {
    const input = scoreInput([keys, guitar, drums], maps(), WORDS, PAPER);
    expect(input.noteOffsets).toEqual(
      new Map([
        ['keys', 0],
        ['gtr', 3],
        ['kit', 5],
      ]),
    );
    const lines = input.music.lines;
    const ids = lines.flatMap((line) => line.notes.map((n) => n.id));
    expect(new Set(ids).size).toBe(ids.length);
    // Every place a sheet names a note moves with it: the plan's frets and strokes, the kit's.
    const gtr = lines.find((line) => line.id === 'gtr')!;
    expect([...gtr.fretted!.frets.keys()]).toEqual([3, 4]);
    expect(gtr.fretted!.strokes[0]!.notes).toEqual([3]);
    expect([...lines.find((line) => line.id === 'kit')!.sticking!.keys()]).toEqual([5, 6]);
    // ⚠ A track's own sheet keeps the ids `sheets_get` gave it.
    expect(trackInput(guitar, maps(), WORDS, PAPER).noteOffsets).toBeUndefined();
  });

  it('heads each track’s note on its own: never two tracks’ notes under one id', () => {
    const input = scoreInput([keys, guitar, drums], maps(), WORDS, PAPER);
    const { engraved } = engraveSvg(input);
    for (const track of [keys, guitar, drums]) {
      const by = input.noteOffsets!.get(track.trackId)!;
      for (const n of track.sheet.notes) {
        // A fretted note has its head and its TAB number; every other, its head.
        expect(engraved.heads.get(n.id + by), `${track.trackId} ${n.id}`).toHaveLength(
          track === guitar ? 2 : 1,
        );
      }
    }
  });
});
