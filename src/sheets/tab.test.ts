/**
 * A guitar's sheet (PRD FR-061): the treble clef 8vb over the TAB, every number the plan's string
 * and fret, a chord diagram where the chord changes, the strums' arrows, slides and H/P slurs, the
 * fretting fingers with finger numbers on — each number lit with its head, and no hole cleared in
 * the paper. Built against hand-made plans (the core's planner fills the real ones), on Wavelyne's
 * input: a guitar or a bass track's sheet (`track.ts`), its plan the stage's.
 *
 * ⚠ The snapshots were Freally Handscore's path (its fixed gaps) until that path was deleted
 * (Phase M4's /simplify, ALT#2); they are re-pointed at the track's sheet on the same plans.
 */
import { Flow } from 'vexflow/bravura';
import { describe, expect, it } from 'vitest';

import type { FretEvent, PartKind, PlayedNote, StrokeEvent } from '../bindings/score';
import type { TrackSheet } from '../score/lib/bridge-types';
import { baseFret } from './chordDiagram';
import { engrave, MUSIC_SCALE, stavesFor, type HeadBox } from './engrave';
import { engraveSvg, RecordedPage } from './engraver';
import { barsOf } from './metre';
import { quantize } from './quantize';
import { fretStaff, tabFret } from './tab';
import { keysSheet, mapsOf, WORDS } from './test/tracks';
import { frettedOf, lineOf, timeFor, trackInput } from './track';

/** One staff as `stavesFor` sets it. */
type Staffed = ReturnType<typeof stavesFor>[number];

const COLOURS = { paper: '#f4efe3', ink: '#1b1a17' };
/** Standard tuning, low to high. */
const TUNING = [40, 45, 50, 55, 59, 64];
const BAR = 3840;

/** A part's notes, the plan's frets for them and its strokes. */
interface Played {
  notes: PlayedNote[];
  frets: FretEvent[];
  strokes: StrokeEvent[];
}

/** Notes played on `strings` at `frets`: each its note and its fret event. */
function play(out: Played, tick: number, len: number, strings: [number, number, number][]) {
  for (const [string, fret, finger] of strings) {
    const id = out.notes.length;
    out.notes.push({
      id,
      startTick: tick,
      lenTicks: len,
      pitch: TUNING[string]! + fret,
      vel: 90,
      slideTo: null,
      slideMs: null,
    });
    out.frets.push({
      noteId: id,
      startTick: tick,
      lenTicks: len,
      string,
      fret,
      finger,
      barreTo: null,
      technique: 'pick',
      slideFrom: null,
    });
  }
}

const stroke = (tick: number, strings: number[], direction: string): StrokeEvent => ({
  tick,
  strings,
  direction,
  by: 'pick',
  vel: 90,
});

/** Four chords, two beats each: ↓ a quarter, ↓ an eighth, ↑ an eighth on the top strings. */
function strummed(): Played {
  const out: Played = { notes: [], frets: [], strokes: [] };
  // [string, fret, finger] per chord, the lowest string first.
  const shapes: [number, number, number][][] = [
    [
      [1, 3, 3],
      [2, 2, 2],
      [3, 0, 0],
      [4, 1, 1],
      [5, 0, 0],
    ], // C
    [
      [0, 3, 2],
      [1, 2, 1],
      [2, 0, 0],
      [3, 0, 0],
      [4, 0, 0],
      [5, 3, 3],
    ], // G
    [
      [1, 0, 0],
      [2, 2, 2],
      [3, 2, 3],
      [4, 1, 1],
      [5, 0, 0],
    ], // Am
    [
      [0, 1, 1],
      [1, 3, 3],
      [2, 3, 4],
      [3, 2, 2],
      [4, 1, 1],
      [5, 1, 1],
    ], // F, barred at the first fret
  ];
  shapes.forEach((shape, c) => {
    const at = c * 1920;
    const top = shape.filter(([s]) => s >= 2);
    const strum = (tick: number, len: number, on: typeof shape, way: string) => {
      const first = out.frets.length;
      play(out, tick, len, on);
      // The F's index finger lies across all six strings.
      if (c === 3 && on[0]![0] === 0) out.frets[first]!.barreTo = 5;
      out.strokes.push(
        stroke(
          tick,
          on.map(([s]) => s),
          way,
        ),
      );
    };
    strum(at, 960, shape, 'down');
    strum(at + 960, 480, shape, 'down');
    strum(at + 1440, 480, top, 'up');
  });
  return out;
}

/** A single line up the top strings, a note held over a beat, and a half note. */
function melody(): Played {
  const out: Played = { notes: [], frets: [], strokes: [] };
  const line: [number, number, number][] = [
    [3, 0, 0],
    [3, 2, 2],
    [4, 0, 0],
    [4, 1, 1],
    [4, 3, 3],
    [5, 0, 0],
    [5, 1, 1],
    [5, 3, 3],
  ];
  line.forEach((note, i) => play(out, i * 480, 480, [note]));
  play(out, BAR + 480, 960, [[5, 3, 3]]);
  play(out, BAR + 1440, 480, [[5, 0, 0]]);
  play(out, BAR + 1920, 1920, [[4, 1, 1]]);
  out.strokes = out.frets.map((f, i) => stroke(f.startTick, [f.string], i % 2 ? 'up' : 'down'));
  return out;
}

/** Hammer-on and pull-offs on the G string, then slides up and back on the B. */
function legato(): Played {
  const out: Played = { notes: [], frets: [], strokes: [] };
  const run: [number, number, number, FretEvent['technique'], number | null][] = [
    [3, 2, 1, 'pick', null],
    [3, 4, 3, 'hammer', null],
    [3, 2, 1, 'pull', null],
    [3, 0, 0, 'pull', null],
    [4, 3, 1, 'pick', null],
    [4, 5, 1, 'slide', 3],
    [4, 7, 1, 'slide', 5],
    [4, 5, 1, 'slide', 7],
  ];
  run.forEach(([string, fret, finger, technique, from], i) => {
    play(out, i * 480, 480, [[string, fret, finger]]);
    Object.assign(out.frets[i]!, { technique, slideFrom: from });
  });
  out.strokes = out.frets
    .filter((f) => f.technique === 'pick')
    .map((f) => stroke(f.startTick, [f.string], 'down'));
  return out;
}

const MAPS = mapsOf({ title: 'Guitar', tempos: [{ tick: 0, bpm: 96, curve: 'instant' }] });

/** How a track is set: played as `kind`, fretted (a guitar's, a bass's) or not, fingered. */
interface Setting {
  fretted?: boolean;
  fingering?: boolean;
  /** A bass of this many strings (a guitar's six without). */
  bass?: number;
}

/** A track playing `p` as `kind`: a guitar's (or a bass's) with its plan, or a keyboard's. */
function track(kind: PartKind, p: Played, { fretted = true, bass }: Setting = {}): TrackSheet {
  return keysSheet(p.notes, {
    name: 'Guitar',
    family: !fretted ? 'keys' : bass ? 'bass' : 'guitar',
    plays: kind,
    strings: bass ?? 6,
    frets: fretted ? p.frets : [],
    strokes: fretted ? p.strokes : [],
  });
}

/** `kind`'s sheet of `p`, engraved to SVG: its pages' markup and the element map. */
function sheet(kind: PartKind, p: Played, setting: Setting = {}) {
  const input = trackInput({ trackId: 'g', sheet: track(kind, p, setting) }, MAPS, WORDS, COLOURS, {
    fingering: setting.fingering ?? false,
  });
  const { pages, engraved } = engraveSvg(input);
  return { svg: pages.join('\n'), map: engraved, input };
}

/** The staves `kind`'s line of `p` is set on. */
const stavesOf = (kind: PartKind, p: Played, setting: Setting = {}) =>
  stavesFor(lineOf({ trackId: 'g', sheet: track(kind, p, setting) }), timeFor(MAPS, p.notes));

/** `p`'s notes quantised over its own bars. */
const measuresOf = (p: Played) => {
  const end = Math.max(...p.notes.map((n) => n.startTick + n.lenTicks));
  const bars = barsOf(MAPS.metres, end);
  return quantize(p.notes, bars, bars.length * BAR);
};

const count = (svg: string, pattern: RegExp) => svg.match(pattern)?.length ?? 0;

/** The plan a guitar track of `p` is set from (`track.ts`' `frettedOf`). */
const planOf = (kind: PartKind, p: Played) => frettedOf(track(kind, p))!;

const FIXTURES: [string, PartKind, Played, number][] = [
  ['a strummed progression', 'chords', strummed(), 2],
  ['a single-line melody', 'melody', melody(), 2],
  ['a legato run', 'melody', legato(), 1],
];

describe('the guitar sheet (PRD FR-061)', () => {
  for (const [name, kind, played, bars] of FIXTURES) {
    it(`engraves ${name} the same every time, every TAB number the plan's`, () => {
      const { svg, map } = sheet(kind, played);
      expect(svg).toMatchSnapshot();
      expect(map.tabs.size).toBe(played.frets.length);
      for (const f of played.frets) {
        expect(map.tabs.get(f.noteId), `${f.noteId}`).toEqual({
          string: f.string,
          fret: f.fret,
        });
      }
      // A TAB note where notes are struck — a held note's tie is not one.
      const struck = new Set(played.frets.map((f) => f.startTick)).size;
      expect(count(svg, /class="vf-tabnote"/g)).toBe(struck);
      expect(map.measures.length).toBe(bars);
    });
  }

  it('lights each TAB number with its note head: one id, the head over the staff, its number on its string', () => {
    const played = strummed();
    const { map } = sheet('chords', played);
    for (const f of played.frets) {
      const boxes = map.heads.get(f.noteId)!;
      expect(boxes, `${f.noteId}`).toHaveLength(2);
      const [head, number] = boxes as [HeadBox, HeadBox];
      expect(number.y).toBeGreaterThan(head.y + head.h);
    }
    // The first chord's numbers a TAB line apart per string, the highest string the top line.
    const first = played.frets.filter((f) => f.startTick === 0);
    const low = first[0]!;
    const y = (f: FretEvent) => map.heads.get(f.noteId)![1]!.y;
    for (const f of first) {
      expect(y(low) - y(f), `string ${f.string}`).toBeCloseTo(
        (f.string - low.string) * 13 * MUSIC_SCALE,
        5,
      );
    }
  });

  it('writes the staff an octave above its sound, over a TAB of the neck’s strings', () => {
    const played = melody();
    const [staff, tab] = stavesOf('melody', played) as [Staffed, Staffed];
    expect([staff.clef, tab.clef]).toEqual(['treble', 'tab']);
    expect(staff.measures[0]!.events[0]!.keys[0]!.pitch).toBe(played.notes[0]!.pitch + 12);
    expect(tab.measures).toBe(staff.measures);
    // A guitar with no frets in its plan is set as a keyboard's line is (VexFlow's ids aside).
    const ids = (svg: string) => svg.replace(/vf-auto\d+/g, '');
    const plain = sheet('melody', played, { fretted: false }).svg;
    expect(ids(sheet('melody', { ...played, frets: [] }).svg)).toBe(ids(plain));
    expect(plain).not.toContain('vf-tabnote');
  });

  it('draws a chord diagram where the chord changes, from the frets struck together', () => {
    const played = strummed();
    const { diagrams } = fretStaff(measuresOf(played), planOf('chords', played));
    // Four chords, each once: the up strums on the top strings are the same chord.
    expect([...diagrams.keys()]).toEqual([0, 1920, 3840, 5760]);
    expect([...diagrams.values()].map((d) => d.frets)).toEqual([
      [null, 3, 2, 0, 1, 0],
      [3, 2, 0, 0, 0, 3],
      [null, 0, 2, 2, 1, 0],
      [1, 3, 3, 2, 1, 1],
    ]);
    expect(diagrams.get(5760)!.barre).toEqual({ fret: 1, from: 0, to: 5 });
    expect(diagrams.get(0)!.barre).toBeUndefined();
    expect(count(sheet('chords', played).svg, /class="vf-chord-diagram"/g)).toBe(4);
    // A single line has none.
    expect(sheet('melody', melody()).svg).not.toContain('vf-chord-diagram');
    // A shape up the neck starts at its lowest fret; one by the nut at the nut.
    expect(baseFret({ frets: [null, 5, 7, 7, 7, 5] })).toBe(5);
    expect(baseFret({ frets: [3, 2, 0, 0, 0, 3] })).toBe(1);
  });

  it('arrows each strum ↓ or ↑, and no single-string stroke', () => {
    const played = strummed();
    const { strums } = fretStaff(measuresOf(played), planOf('chords', played));
    expect([...strums.entries()].slice(0, 3)).toEqual([
      [0, 'down'],
      [960, 'down'],
      [1440, 'up'],
    ]);
    expect(count(sheet('chords', played).svg, /class="vf-strum"/g)).toBe(12);
    expect(sheet('melody', melody()).svg).not.toContain('vf-strum');
  });

  it('marks slides "sl." and hammer-ons and pull-offs H and P', () => {
    const { svg } = sheet('melody', legato());
    expect(count(svg, />H<\/text>/g)).toBe(1);
    expect(count(svg, />P<\/text>/g)).toBe(2);
    expect(count(svg, />sl\.<\/text>/g)).toBe(3);
    expect(sheet('melody', melody()).svg).not.toMatch(/>(H|P|sl\.)<\/text>/);
  });

  it('puts the fretting fingers by the heads with finger numbers on, and none with them off', () => {
    const played = melody();
    const fingers = /font-size="9pt" font-weight="bold"[^>]*>([0-9T])<\/text>/g;
    const on = sheet('melody', played, { fingering: true }).svg;
    expect([...on.matchAll(fingers)].map((m) => m[1])).toEqual(
      played.frets.map((f) => `${f.finger}`),
    );
    expect(count(sheet('melody', played).svg, fingers)).toBe(0);
  });

  it('paints the paper behind each TAB number: no clearRect reaches the page', () => {
    const played = strummed();
    const { input } = sheet('chords', played);
    const pages: RecordedPage[] = [];
    engrave(input, (n) => {
      pages[n] = new RecordedPage();
      return new Flow.CanvasContext(pages[n].context);
    });
    const calls: string[] = [];
    const replay = new Proxy(
      {},
      {
        get:
          (_, key) =>
          (...args: unknown[]) =>
            void calls.push(`${String(key)}(${args.join(',')})`),
        set: (_, key, value) => {
          calls.push(`${String(key)}=${String(value)}`);
          return true;
        },
      },
    ) as unknown as CanvasRenderingContext2D;
    for (const page of pages) page.paint(replay);
    expect(calls.some((c) => c.startsWith('clearRect('))).toBe(false);
    // The page's paper, then each number's box in the paper's colour.
    const kept: string[] = [];
    let fill = '';
    let papered = 0;
    for (const c of calls) {
      if (c.startsWith('fillStyle=')) fill = c.slice('fillStyle='.length);
      else if (c === 'save()') kept.push(fill);
      else if (c === 'restore()') fill = kept.pop() ?? fill;
      else if (c.startsWith('fillRect(') && fill === COLOURS.paper) papered++;
    }
    expect(papered).toBe(1 + played.frets.length);
    // On SVG too: no white box behind a number.
    expect(sheet('chords', played).svg).not.toContain('fill="white"');
  });

  it('reads the plan’s frets by note, and none from a track the plan does not fret', () => {
    const played = legato();
    const fretted = frettedOf(track('melody', played), true)!;
    expect(fretted.frets.get(5)).toBe(played.frets[5]);
    expect([fretted.strings, fretted.fingering, fretted.strokes]).toEqual([
      6,
      true,
      played.strokes,
    ]);
    expect(frettedOf(track('melody', played, { fretted: false }), true)).toBeUndefined();
    expect(frettedOf(track('melody', { ...played, frets: [] }), true)).toBeUndefined();
  });
});

/** A bass's notes on its `tuning` (low to high), each `[string, fret, technique, slideTo]`. */
function bassLine(
  tuning: number[],
  line: [number, number, FretEvent['technique'], number | null][],
  strokes: [string, string][],
): Played {
  const out: Played = { notes: [], frets: [], strokes: [] };
  line.forEach(([string, fret, technique, slideTo], i) => {
    out.notes.push({
      id: i,
      startTick: i * 480,
      lenTicks: 480,
      pitch: tuning[string]! + fret,
      vel: 90,
      slideTo: slideTo === null ? null : tuning[string]! + slideTo,
      slideMs: null,
    });
    out.frets.push({
      noteId: i,
      startTick: i * 480,
      lenTicks: 480,
      string,
      fret,
      finger: fret ? 1 : 0,
      barreTo: null,
      technique,
      slideFrom: null,
      ...(slideTo === null ? {} : { slideTo }),
    });
    const [direction, by] = strokes[i]!;
    out.strokes.push({ tick: i * 480, strings: [string], direction, by, vel: 90, notes: [i] });
  });
  return out;
}

const BASS = [28, 33, 38, 43];
const BASS_FIVE = [23, 28, 33, 38, 43];

describe('the bass sheet (PRD FR-061)', () => {
  const slapped = bassLine(
    BASS,
    [
      [0, 0, 'pick', null],
      [2, 2, 'pick', null],
      [0, 0, 'ghost', null],
      [0, 3, 'pick', 5],
      [1, 0, 'pick', null],
      [3, 2, 'pick', null],
      [1, 0, 'ghost', null],
      [1, 2, 'pick', null],
    ],
    [
      ['slap', 'p'],
      ['pop', 'i'],
      ['ghost', 'p'],
      ['slap', 'p'],
      ['slap', 'p'],
      ['pop', 'i'],
      ['ghost', 'p'],
      ['slap', 'p'],
    ],
  );

  it('is the bass clef an octave above its sound over a 4-line TAB: x a ghost, 3/5 a glide, T and P under it, no diagram', () => {
    const { svg, map } = sheet('bass', slapped, { bass: 4 });
    expect(svg).toMatchSnapshot();
    const [notation, tab] = stavesOf('bass', slapped, { bass: 4 }) as [Staffed, Staffed];
    expect(notation.clef).toBe('bass');
    expect(tab.clef).toBe('tab');
    expect(tab.fretted?.diagrams.size).toBe(0);
    // every number the plan's, ghosts and glides included
    for (const f of slapped.frets) {
      expect(map.tabs.get(f.noteId)).toEqual({ string: f.string, fret: f.fret });
    }
    // a ghost note's x is VexFlow's dead-note cross, a glyph, not a number
    expect(slapped.frets.filter((f) => tabFret(f) === 'x')).toHaveLength(2);
    expect(count(svg, /class="vf-tabnote"/g)).toBe(slapped.frets.length);
    expect(count(svg, />3\/5</g)).toBe(1);
    expect(count(svg, />T</g)).toBe(6);
    expect(count(svg, />P</g)).toBe(2);
  });

  it('draws as many TAB lines as the neck has strings: five on the 5-string', () => {
    const low = bassLine(
      BASS_FIVE,
      [
        [0, 1, 'pick', null],
        [0, 3, 'pick', null],
        [1, 0, 'pick', null],
        [1, 3, 'pick', null],
      ],
      Array.from({ length: 4 }, () => ['rest', 'i']),
    );
    const { map } = sheet('bass', low, { bass: 5 });
    for (const f of low.frets) {
      expect(map.tabs.get(f.noteId)).toEqual({ string: f.string, fret: f.fret });
    }
    // The neck's tuning says the strings, whatever the track's count.
    const neck = { ...track('bass', low, { bass: 4 }), fretted: { tuning: BASS_FIVE } as never };
    expect(frettedOf(neck)?.strings).toBe(5);
  });
});
