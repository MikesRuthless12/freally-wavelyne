/**
 * ⛔⛔ **A LINE SET AS WIDE AS ITS BARS NEED, AND STAVES SPACED BY WHAT THEY HOLD** — Phase M4
 * (TASK-391, TASK-392; the PDF's eye check, 2026-11-02).
 *
 * Two flaws the printed pages showed, held here on the real engraver (VexFlow through
 * `vexflow/bravura`), on Wavelyne's input (`track.ts`):
 *
 * - **The last line.** Every line of a track's sheet held four bars across the page, and the last
 *   crammed its four into 40% of it, the notes colliding: a last line as full as the others is set
 *   at their width, and a shorter one sets each bar at the width the line above gives the same bar
 *   — never at VexFlow's least, where the heads touch.
 * - **The staves' room.** In the full score the drums' hi-hats — x heads, stems and beams up —
 *   climbed into the staff above them, their beams drawn over it. Every staff, of a system and of
 *   the next system down, keeps a band no ink crosses between its lines and the next staff's: a
 *   drum staff's hands, a guitar's low notes over the TAB's strums, the words under a staff. Ink is
 *   what the engraver actually drew (every path, rectangle and word on the page's context), the
 *   system-long connectors aside.
 */
import { Flow } from 'vexflow/bravura';
import type { RenderContext } from 'vexflow/bravura';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { FretEvent, KitPlan, PlayedNote } from '../bindings/score';
import type { SongMaps, TrackSheet } from '../score/lib/bridge-types';
import { engrave, type Engraved, type SheetInput } from './engrave';
import { PAPER } from './look';
import { scoreInput, trackInput, type SheetWords, type TrackOf } from './track';

const WORDS: SheetWords = {
  pageLabel: (n, total) => `PAGE ${n}/${total}`,
  detail: () => 'C major',
  untitled: 'Untitled',
  score: 'Full score',
  lead: 'Lead sheet',
};

const BAR = 3840;

const MAPS: SongMaps = {
  ppq: 960,
  title: 'Spacing',
  tempos: [{ tick: 0, bpm: 120, curve: 'instant' }],
  metres: [{ tick: 0, numerator: 4, denominator: 4 }],
  keys: [{ tick: 0, root: 0, scale: 'major' }],
  markers: [],
};

const played = (list: [number, number, number][]): PlayedNote[] =>
  list.map(([startTick, lenTicks, pitch], id) => ({
    id,
    startTick,
    lenTicks,
    pitch,
    vel: 90,
    slideTo: null,
    slideMs: null,
  }));

const each = <T>(n: number, f: (i: number) => T[]): T[] =>
  Array.from({ length: n }, (_, i) => f(i)).flat();

function sheet(name: string, notes: PlayedNote[], more: Partial<TrackSheet> = {}): TrackSheet {
  return {
    name,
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

afterEach(() => vi.restoreAllMocks());

// ---------------------------------------------------------------------------------------------
// The last line
// ---------------------------------------------------------------------------------------------

/** `count` bars alike: four quarters, C E G C (no accidental, the same width every bar). */
const alike = (count: number) =>
  played(
    each(count, (bar) =>
      [0, 1, 2, 3].map(
        (beat) =>
          [bar * BAR + beat * 960, 960, [60, 64, 67, 72][beat]!] as [number, number, number],
      ),
    ),
  );

/** A track's sheet of `count` bars alike, engraved. */
function engravedBars(count: number): Engraved {
  const input = trackInput(
    { trackId: 'p', sheet: sheet('Piano', alike(count)) },
    MAPS,
    WORDS,
    PAPER,
  );
  return engrave(input, () => inkPage([], { on: false }));
}

/**
 * Each system's bars as set (page units): where each ends (its bar line, less the 4 the playhead
 * keeps), and the width of every bar but its first (whose width holds the clef and the key).
 */
function systemsOf(engraved: Engraved): { ends: number[]; widths: number[] }[] {
  const by = new Map<string, number[]>();
  for (const m of engraved.measures) {
    const key = `${m.page}|${m.top.toFixed(3)}`;
    const ends = by.get(key) ?? [];
    ends.push(m.points[m.points.length - 1]![1]);
    by.set(key, ends);
  }
  return [...by.values()].map((ends) => ({
    ends,
    widths: ends.slice(1).map((end, i) => end - ends[i]!),
  }));
}

describe('⛔ the last line: never narrower than its bars need', () => {
  it('sets a last line as full as the others at their width', () => {
    const systems = systemsOf(engravedBars(12));
    expect(systems.map((s) => s.ends.length)).toEqual([4, 4, 4]);
    // Its right edge is the others' — the page's.
    expect(Math.abs(systems[2]!.ends.at(-1)! - systems[0]!.ends.at(-1)!)).toBeLessThan(0.5);
    // Bar for bar as wide as the line above's (the first line's are narrower: it prints the metre).
    for (const [i, width] of systems[2]!.widths.entries())
      expect(Math.abs(width - systems[1]!.widths[i]!), `bar ${i + 2}`).toBeLessThan(0.5);
  });

  it('sets a shorter last line at the spacing of the line above: each bar its width there', () => {
    const systems = systemsOf(engravedBars(6));
    expect(systems.map((s) => s.ends.length)).toEqual([4, 2]);
    const above = systems[0]!.widths[0]!;
    for (const width of [...systems[0]!.widths, ...systems[1]!.widths])
      expect(Math.abs(width - above)).toBeLessThan(0.5);
    // ⚠ Not stretched across the page either: two bars of four.
    expect(systems[1]!.ends.at(-1)!).toBeLessThan(systems[0]!.ends.at(-1)! * 0.75);
  });

  it('sets a one-line sheet’s bars at the width a full line gives the same bars', () => {
    const full = systemsOf(engravedBars(8))[0]!.widths[0]!;
    const [line] = systemsOf(engravedBars(2));
    expect(line!.ends).toHaveLength(2);
    expect(Math.abs(line!.widths[0]! - full)).toBeLessThan(0.5);
  });
});

// ---------------------------------------------------------------------------------------------
// The staves' room
// ---------------------------------------------------------------------------------------------

/** Something drawn: its box (notation units). */
interface Ink {
  x0: number;
  x1: number;
  y0: number;
  y1: number;
}

/** A staff as drawn: its page, its bar's span across, its top and bottom lines. */
interface Lines {
  page: number;
  x0: number;
  x1: number;
  top: number;
  bottom: number;
}

/** A font's size in px, from a CSS font (`bold 12pt serif`). */
const fontPx = (font: string) => {
  const match = /([\d.]+)(pt|px)/.exec(font);
  if (!match) return 16;
  return Number(match[1]) * (match[2] === 'pt' ? 4 / 3 : 1);
};

/**
 * A page that keeps the box of everything its music draws — each path's points, each rectangle,
 * each word at its font's size — into `ink`, while `muted` is off; VexFlow's canvas context over
 * it. ⚠ The music only: the paper and the header come first, in the page's own units, and the
 * music starts where its scale is set (`engrave.ts`' `beginMusic`).
 */
function inkPage(ink: Ink[], muted: { on: boolean }): RenderContext {
  let path: [number, number][] = [];
  let px = 16;
  let music = false;
  const fonts: number[] = [];
  const keep = (points: [number, number][]) => {
    if (!music || muted.on || points.length === 0) return;
    const xs = points.map((p) => p[0]);
    const ys = points.map((p) => p[1]);
    ink.push({
      x0: Math.min(...xs),
      x1: Math.max(...xs),
      y0: Math.min(...ys),
      y1: Math.max(...ys),
    });
  };
  const add = (...xy: number[]) => {
    for (let i = 0; i + 1 < xy.length; i += 2) path.push([xy[i]!, xy[i + 1]!]);
  };
  const calls: Record<string, (...args: never[]) => unknown> = {
    beginPath: () => {
      path = [];
    },
    moveTo: (x: number, y: number) => add(x, y),
    lineTo: (x: number, y: number) => add(x, y),
    bezierCurveTo: (a: number, b: number, c: number, d: number, x: number, y: number) =>
      add(a, b, c, d, x, y),
    quadraticCurveTo: (a: number, b: number, x: number, y: number) => add(a, b, x, y),
    arc: (x: number, y: number, r: number) => add(x - r, y - r, x + r, y + r),
    rect: (x: number, y: number, w: number, h: number) => add(x, y, x + w, y + h),
    fill: () => keep(path),
    stroke: () => keep(path),
    fillRect: (x: number, y: number, w: number, h: number) =>
      keep([
        [x, y],
        [x + w, y + h],
      ]),
    fillText: (text: string, x: number, y: number) =>
      keep([
        [x, y - 0.8 * px],
        [x + String(text).length * 0.6 * px, y + 0.25 * px],
      ]),
    measureText: (text: string) => ({ width: String(text).length * 0.6 * px }),
    save: () => fonts.push(px),
    restore: () => {
      px = fonts.pop() ?? px;
    },
    scale: () => {
      music = true;
    },
  };
  const held: Record<string, unknown> = {};
  const page = new Proxy(held, {
    get(target, key) {
      if (typeof key !== 'string') return undefined;
      if (key in calls) return calls[key];
      if (key in target) return target[key];
      return () => undefined;
    },
    set(target, key, value) {
      if (typeof key !== 'string') return false;
      if (key === 'font') px = fontPx(String(value));
      target[key] = value;
      return true;
    },
  });
  return new Flow.CanvasContext(page as unknown as CanvasRenderingContext2D);
}

/** `proto`'s own method `key`, to be called on an instance. */
const ownMethod = <T, K extends keyof T>(proto: T, key: K) =>
  Object.getOwnPropertyDescriptor(proto, key)!.value as T[K];

/** `input` engraved onto ink pages: what each page holds, every staff as drawn, and the map. */
function inked(input: SheetInput): { engraved: Engraved; staves: Lines[]; ink: Ink[][] } {
  const ink: Ink[][] = [];
  const staves: Lines[] = [];
  const muted = { on: false };
  // The pages handed out: a staff drawn anywhere else (a pass the engraver keeps nothing of) is not
  // on the page.
  const pages = new Map<RenderContext | undefined, number>();
  const stave = ownMethod(Flow.Stave.prototype, 'draw');
  const staveSpy = vi.spyOn(Flow.Stave.prototype, 'draw').mockImplementation(function (
    this: InstanceType<typeof Flow.Stave>,
  ) {
    const page = pages.get(this.getContext());
    if (page !== undefined) {
      staves.push({
        page,
        x0: this.getX(),
        x1: this.getX() + this.getWidth(),
        top: this.getYForLine(0),
        bottom: this.getYForLine(this.getNumLines() - 1),
      });
    }
    return stave.call(this);
  });
  // ⚠ A system's own lines — its bar lines, its brace — run from its top staff to its last.
  const connector = ownMethod(Flow.StaveConnector.prototype, 'draw');
  const connectorSpy = vi.spyOn(Flow.StaveConnector.prototype, 'draw').mockImplementation(function (
    this: InstanceType<typeof Flow.StaveConnector>,
  ) {
    muted.on = true;
    try {
      return connector.call(this);
    } finally {
      muted.on = false;
    }
  });
  try {
    const engraved = engrave(input, (p) => {
      ink[p] = [];
      const context = inkPage(ink[p], muted);
      pages.set(context, p);
      return context;
    });
    return { engraved, staves, ink };
  } finally {
    staveSpy.mockRestore();
    connectorSpy.mockRestore();
  }
}

/** The tallest band between `top` and `bottom`, over `x0`–`x1`, that no ink crosses. */
function clearBand(ink: Ink[], x0: number, x1: number, top: number, bottom: number): number {
  const spans = ink
    .filter((i) => i.x1 > x0 + 0.5 && i.x0 < x1 - 0.5 && i.y1 > top && i.y0 < bottom)
    .map((i) => [Math.max(top, i.y0), Math.min(bottom, i.y1)] as const)
    .sort((a, b) => a[0] - b[0]);
  let widest = 0;
  let at = top;
  for (const [from, to] of spans) {
    widest = Math.max(widest, from - at);
    at = Math.max(at, to);
  }
  return Math.max(widest, bottom - at);
}

/** The least band between one staff's ink and the next's: half a staff space (notation units). */
const LEAST_CLEAR = 5;

/**
 * ⛔ Every staff and the staff under it — its system's next, or the next system's first — whose
 * band no ink crosses is narrower than [`LEAST_CLEAR`]: what crowds, named by page and place.
 */
function crowded({ staves, ink }: { staves: Lines[]; ink: Ink[][] }): string[] {
  const out: string[] = [];
  for (const a of staves) {
    const under = staves.filter(
      (b) =>
        b.page === a.page && b.top > a.bottom && Math.min(a.x1, b.x1) - Math.max(a.x0, b.x0) > 1,
    );
    if (under.length === 0) continue;
    const nearest = Math.min(...under.map((b) => b.top));
    for (const b of under.filter((b) => b.top === nearest)) {
      const x0 = Math.max(a.x0, b.x0);
      const x1 = Math.min(a.x1, b.x1);
      const band = clearBand(ink[a.page]!, x0, x1, a.bottom, b.top);
      if (band < LEAST_CLEAR)
        out.push(
          `page ${a.page + 1}, staff at ${a.top.toFixed(0)} over ${b.top.toFixed(0)}, x ${x0.toFixed(0)}: ${band.toFixed(1)} clear`,
        );
    }
  }
  return [...new Set(out)];
}

/** Eight bars of a melody that dips to G3 — two ledger lines under the treble — sung, a word a note. */
function vox(): TrackOf {
  const line = [55, 57, 60, 64];
  const notes = played(
    each(8, (bar) =>
      line.map((p, beat) => [bar * BAR + beat * 960, 960, p] as [number, number, number]),
    ),
  );
  return {
    trackId: 'vox',
    sheet: sheet('Vox', notes, {
      lyrics: {
        id: 'words',
        linkedTrackId: 'vox',
        name: 'Verse',
        lines: Array.from({ length: 8 }, (_, bar) => ({
          startTick: bar * BAR,
          endTick: (bar + 1) * BAR,
          text: 'down to the low',
          syllables: [],
        })),
      },
    }),
  };
}

/** Drop C: the low string a tone under E. */
const DROP_C = [36, 43, 48, 53, 57, 62];

/** Eight bars of a guitar in drop C: the open low C, then a chord, each strummed — over its TAB. */
function guitar(): TrackOf {
  const notes: PlayedNote[] = [];
  const frets: FretEvent[] = [];
  const strokes: TrackSheet['strokes'] = [];
  const add = (tick: number, len: number, string: number, fret: number) => {
    const id = notes.length;
    notes.push({
      id,
      startTick: tick,
      lenTicks: len,
      pitch: DROP_C[string]! + fret,
      vel: 90,
      slideTo: null,
      slideMs: null,
    });
    frets.push({
      noteId: id,
      startTick: tick,
      lenTicks: len,
      string,
      fret,
      finger: fret ? 1 : 0,
      barreTo: null,
      technique: 'pick',
      slideFrom: null,
    });
  };
  for (let bar = 0; bar < 8; bar++) {
    const at = bar * BAR;
    // The low C on its own, an eighth at a time, struck down.
    for (const eighth of [0, 1, 2, 3]) {
      add(at + eighth * 480, 480, 0, 0);
      strokes.push({
        tick: at + eighth * 480,
        strings: [0],
        direction: 'down',
        by: 'pick',
        vel: 90,
      });
    }
    // A power chord of three strings for the bar's second half, struck up.
    for (const [string, fret] of [
      [0, 0],
      [1, 0],
      [2, 0],
    ] as const)
      add(at + 1920, 1920, string, fret);
    strokes.push({ tick: at + 1920, strings: [0, 1, 2], direction: 'up', by: 'pick', vel: 90 });
  }
  return {
    trackId: 'gtr',
    sheet: sheet('Guitar', notes, {
      family: 'guitar',
      plays: 'chords',
      strings: 6,
      frets,
      strokes,
      fretted: {
        tuning: DROP_C,
        frets: 20,
        scaleLengthMm: 648,
        nutWidthMm: 43,
        techniques: [],
        defaultTechnique: 'pick',
        fretWire: null,
      },
    }),
  };
}

/** Eight bars of strings: a D-major triad held a bar. */
function strings(): TrackOf {
  return {
    trackId: 'str',
    sheet: sheet(
      'Strings',
      played(
        each(8, (bar) => [62, 66, 69].map((p) => [bar * BAR, BAR, p] as [number, number, number])),
      ),
      { plays: 'chords' },
    ),
  };
}

/** Eight bars of a beat: closed hi-hats in eighths (stems up), kick and snare under — each limb said. */
function drums(): TrackOf {
  const notes = played(
    each(8, (bar) => [
      ...each(8, (i) => [[bar * BAR + i * 480, 480, 42] as [number, number, number]]),
      [bar * BAR, 960, 36] as [number, number, number],
      [bar * BAR + 960, 960, 38] as [number, number, number],
      [bar * BAR + 1920, 960, 36] as [number, number, number],
      [bar * BAR + 2880, 960, 38] as [number, number, number],
    ]),
  );
  const limb = (pitch: number) =>
    pitch === 36 ? 'rightFoot' : pitch === 38 ? 'leftHand' : 'rightHand';
  const kit = {
    events: notes.map((n) => ({
      noteId: n.id,
      startTick: n.startTick,
      pitch: n.pitch,
      vel: 90,
      piece: 'snare',
      limb: limb(n.pitch),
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
  } as unknown as KitPlan;
  return {
    trackId: 'kit',
    sheet: sheet('Drums', notes, { family: 'drums', plays: null, kit }),
  };
}

describe('⛔ the staves’ room: each staff spaced by what it holds', () => {
  it('keeps a drum staff’s hi-hats — stems and beams up — out of the staff above', () => {
    const score = inked(scoreInput([strings(), drums()], MAPS, WORDS, PAPER));
    expect(score.staves.length).toBeGreaterThan(0);
    expect(crowded(score)).toEqual([]);
  });

  it('keeps a guitar’s low notes and the TAB’s strums apart, on its own sheet and in the score', () => {
    const own = inked(trackInput(guitar(), MAPS, WORDS, PAPER));
    expect(own.staves.some((s) => s.bottom - s.top > 50)).toBe(true); // the TAB: six lines, 13 apart
    expect(crowded(own)).toEqual([]);
    expect(crowded(inked(scoreInput([vox(), guitar()], MAPS, WORDS, PAPER)))).toEqual([]);
  });

  it('sets the words under their staff’s lowest notes, and keeps the next staff clear of them', () => {
    const own = inked(trackInput(vox(), MAPS, WORDS, PAPER));
    expect(own.engraved.syllables).toHaveLength(32);
    // No word over a note's head (page units, the highlight's boxes).
    for (const s of own.engraved.syllables) {
      for (const [id, heads] of own.engraved.heads) {
        for (const h of heads) {
          if (h.page !== s.page) continue;
          const apart =
            h.x + h.w <= s.x || s.x + s.w <= h.x || h.y + h.h <= s.y || s.y + s.h <= h.y;
          expect(apart, `“${s.text}” over note ${id}`).toBe(true);
        }
      }
    }
    expect(crowded(own)).toEqual([]);
    // In the score, the words between the Vox and the guitar's chord diagrams.
    const score = inked(scoreInput([vox(), strings(), guitar(), drums()], MAPS, WORDS, PAPER));
    expect(score.engraved.syllables).toHaveLength(32);
    expect(crowded(score)).toEqual([]);
  });
});
