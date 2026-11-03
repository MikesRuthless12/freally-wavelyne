import { afterEach, describe, expect, it, vi } from 'vitest';

import CLASSICS from '../../crates/wavelyne-score/tests/page/ipc-classics.json';
import GENERATIONS from '../score/test/ipc-generations.json';
import SONG from './test/ipc-song.json';
import type { Arrangement } from '../bindings/score';
import { fitLines } from '../lyrics/fit';
import { soundingAt } from '../stage/sounding';
import type { SheetInput } from './engrave';
import { engraveSvg } from './engraver';
import { SheetView, type Rect } from './highlight';
import { measureAt } from './measures';
import { PAGE_H, PAGE_W } from './page';
import { trackOf, tracksOf, WORDS } from './test/tracks';
import { scoreInput, trackInput } from './track';

const arrangement = (i: number) =>
  (GENERATIONS.records[i] as unknown as { playable: { arrangement: Arrangement } }).playable
    .arrangement;

/** A track's sheet of `a` (its part `kind`'s) or the score of them all, as the app sets it. */
function inputOf(a: Arrangement, kind: string, sections?: Parameters<typeof tracksOf>[2]) {
  const { tracks, maps } = tracksOf(a, 'T', sections);
  const colours = { paper: '#fff', ink: '#000' };
  const input: SheetInput =
    kind === 'score'
      ? scoreInput(tracks, maps, WORDS, colours)
      : trackInput(trackOf(tracks, kind), maps, WORDS, colours);
  // ⚠ The fixtures number every part's notes apart already: the score's ids are the parts' own.
  for (const by of input.noteOffsets?.values() ?? []) expect(by).toBe(0);
  return input;
}

/** A part's sheet or the score, engraved (the SVG backend; the canvases are stand-ins). */
function sheetOf(a: Arrangement, kind: string) {
  // The score's notes are every part's and the drums' (its last staff, FR-140).
  const notes =
    kind === 'score'
      ? [...a.parts.flatMap((p) => p.notes), ...(a.drums?.notes ?? [])]
      : a.parts.find((p) => p.kind === kind)!.notes;
  const { engraved } = engraveSvg(inputOf(a, kind));
  const pages = Array.from({ length: engraved.pages }, () => {
    const c = document.createElement('canvas');
    c.width = 724;
    c.height = 1024;
    return c;
  });
  const colours = { highlight: '#000', halo: '#000', playhead: '#000' };
  return {
    view: new SheetView((n) => pages[n]!, 724, engraved, colours),
    ids: new Set(notes.map((n) => n.id)),
    engraved,
    /** Another view of the same pages, fresh from them. */
    fresh: () => new SheetView((n) => pages[n]!, 724, engraved, colours),
  };
}

describe('the lit note heads (PRD FR-027; owner instruction 91)', () => {
  for (const [i, kind] of [
    [0, 'melody'],
    [0, 'chords'],
    [2, 'bass'],
    [4, 'counter'],
    // The full score lights every part's (owner instruction 104).
    [0, 'score'],
    [4, 'score'],
  ] as const) {
    it(`are exactly the sounding notes of record ${i}'s ${kind}, at 200 ticks`, () => {
      const a = arrangement(i);
      const { view, ids, engraved } = sheetOf(a, kind);
      for (let s = 0; s < 200; s++) {
        const tick = Math.floor((s * a.loopTicks) / 200 + (s % 7) * 11) % a.loopTicks;
        const sounding = soundingAt(a, tick);
        view.draw(tick, sounding);
        // Lit on the playhead's page: a note snapped over a page's last bar line is lit there.
        const page = measureAt(engraved, tick)?.page ?? 0;
        const expected = [...sounding]
          .filter((id) => ids.has(id))
          .filter((id) => engraved.heads.get(id)?.some((b) => b.page === page))
          .sort((x, y) => x - y);
        expect(view.highlighted(), `tick ${tick}`).toEqual(expected);
      }
    });
  }

  it('lights nothing of a muted part', () => {
    const a = structuredClone(arrangement(0));
    a.parts.find((p) => p.kind === 'melody')!.muted = true;
    const { view } = sheetOf(a, 'melody');
    for (let tick = 0; tick < a.loopTicks; tick += 480) {
      view.draw(tick, soundingAt(a, tick));
      expect(view.highlighted()).toEqual([]);
    }
  });
});

describe('the lit words (owner instruction 92)', () => {
  it('are exactly the syllables of the sounding notes, at 200 ticks, the sung ones dimmed', () => {
    const ode = (CLASSICS as unknown as { id: string; arrangement: Arrangement }[]).find(
      (c) => c.id === 'ode-to-joy',
    )!.arrangement;
    const melody = trackOf(tracksOf(ode).tracks, 'melody');
    const placed = fitLines(melody.sheet.lyrics!.lines, melody.sheet.notes);
    const { engraved } = engraveSvg(inputOf(ode, 'melody'));
    const pages = Array.from({ length: engraved.pages }, () => {
      const c = document.createElement('canvas');
      c.width = 724;
      c.height = 1024;
      return c;
    });
    const view = new SheetView((n) => pages[n]!, 724, engraved, {
      highlight: '#000',
      halo: '#000',
      playhead: '#000',
      paper: '#fff',
    });
    let litAny = false;
    for (let s = 0; s < 200; s++) {
      const tick = Math.floor((s * ode.loopTicks) / 200 + (s % 7) * 11) % ode.loopTicks;
      const sounding = soundingAt(ode, tick);
      view.draw(tick, sounding);
      const expected = placed
        .filter((p) => tick >= p.tick && tick < p.endTick && sounding.size > 0)
        .filter((p) =>
          ode.parts
            .find((x) => x.kind === 'melody')!
            .notes.some(
              (n) => sounding.has(n.id) && n.startTick >= p.tick && n.startTick < p.endTick,
            ),
        )
        .map((p) => p.text);
      expect(view.litWords(), `tick ${tick}`).toEqual(expected);
      if (expected.length) litAny = true;
    }
    expect(litAny).toBe(true);
  });
});

type Box = { x: number; y: number; w: number; h: number };
type Shape =
  ({ kind: 'rect' } & Box) | { kind: 'ellipse'; cx: number; cy: number; rx: number; ry: number };

/**
 * A 2D context that keeps, for each pixel, how many times each compositing
 * that does not repeat cleanly (`multiply`, `screen`, a part-transparent wash)
 * has fallen on it since the pixel was last put back from its page.
 */
class Composites {
  readonly counts: Uint8Array;
  globalCompositeOperation = 'source-over';
  globalAlpha = 1;
  fillStyle = '#000';
  private clips: Box[][] = [];
  private stack: { op: string; alpha: number; clips: Box[][] }[] = [];
  private path: Shape[] = [];

  constructor(
    readonly width: number,
    readonly height: number,
  ) {
    this.counts = new Uint8Array(width * height * 3);
  }

  save() {
    this.stack.push({
      op: this.globalCompositeOperation,
      alpha: this.globalAlpha,
      clips: this.clips,
    });
  }
  restore() {
    const top = this.stack.pop()!;
    this.globalCompositeOperation = top.op;
    this.globalAlpha = top.alpha;
    this.clips = top.clips;
  }
  beginPath() {
    this.path = [];
  }
  rect(x: number, y: number, w: number, h: number) {
    this.path.push({ kind: 'rect', x, y, w, h });
  }
  ellipse(cx: number, cy: number, rx: number, ry: number) {
    this.path.push({ kind: 'ellipse', cx, cy, rx, ry });
  }
  clip() {
    const rects = this.path.filter((s): s is { kind: 'rect' } & Box => s.kind === 'rect');
    this.clips = [...this.clips, rects];
  }
  fill() {
    for (const shape of this.path) this.paint(shape);
  }
  fillRect(x: number, y: number, w: number, h: number) {
    this.paint({ kind: 'rect', x, y, w, h });
  }
  /** A turn's shadow: a see-through fill, counted as one. */
  createLinearGradient() {
    return { addColorStop() {} };
  }
  drawImage(_page: unknown, ...args: number[]) {
    const [x, y, w, h] = (args.length === 2 ? [0, 0, this.width, this.height] : args.slice(4)) as [
      number,
      number,
      number,
      number,
    ];
    this.each(
      { x, y, w, h },
      () => true,
      (i) => this.counts.fill(0, i * 3, i * 3 + 3),
    );
  }

  private paint(shape: Shape) {
    const k =
      this.globalCompositeOperation === 'multiply'
        ? 0
        : this.globalCompositeOperation === 'screen'
          ? 1
          : this.globalAlpha < 1 || typeof this.fillStyle === 'object'
            ? 2
            : -1;
    if (k < 0) return;
    const box =
      shape.kind === 'rect'
        ? shape
        : { x: shape.cx - shape.rx, y: shape.cy - shape.ry, w: shape.rx * 2, h: shape.ry * 2 };
    const inside =
      shape.kind === 'rect'
        ? () => true
        : (px: number, py: number) =>
            ((px - shape.cx) / shape.rx) ** 2 + ((py - shape.cy) / shape.ry) ** 2 <= 1;
    this.each(box, inside, (i) => {
      this.counts[i * 3 + k] = Math.min(255, this.counts[i * 3 + k]! + 1);
    });
  }

  /** Every pixel whose centre lies in `box`, `inside` it and inside the clip. */
  private each(box: Box, inside: (x: number, y: number) => boolean, at: (i: number) => void) {
    const x0 = Math.max(0, Math.floor(box.x));
    const y0 = Math.max(0, Math.floor(box.y));
    const x1 = Math.min(this.width, Math.ceil(box.x + box.w));
    const y1 = Math.min(this.height, Math.ceil(box.y + box.h));
    const within = (b: Box, px: number, py: number) =>
      px >= b.x && px < b.x + b.w && py >= b.y && py < b.y + b.h;
    for (let y = y0; y < y1; y++) {
      for (let x = x0; x < x1; x++) {
        const px = x + 0.5;
        const py = y + 0.5;
        if (!within(box, px, py) || !inside(px, py)) continue;
        if (!this.clips.every((rects) => rects.some((r) => within(r, px, py)))) continue;
        at(y * this.width + x);
      }
    }
  }
}

describe('a lit head, crossed by the playhead', () => {
  afterEach(() => vi.restoreAllMocks());

  it('is composited once, as a sheet drawn fresh from its page would be', () => {
    const contexts = new WeakMap<HTMLCanvasElement, Composites>();
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (
      this: HTMLCanvasElement,
    ) {
      if (!contexts.has(this)) contexts.set(this, new Composites(this.width, this.height));
      return contexts.get(this) as unknown as CanvasRenderingContext2D;
    });
    const a = arrangement(0);
    const { view, fresh } = sheetOf(a, 'melody');
    const live = contexts.get(view.live)!;
    let crossed = 0;
    // Playback, frame by frame, through the first two bars.
    for (let tick = 0; tick < Math.min(a.loopTicks, 3840); tick += 24) {
      const sounding = soundingAt(a, tick);
      view.draw(tick, sounding);
      const clean = fresh();
      clean.draw(tick, sounding);
      const want = contexts.get(clean.live)!.counts;
      const at = live.counts.findIndex((c, i) => c !== want[i]);
      expect(
        at,
        `tick ${tick}: pixel ${Math.floor(at / 3)} composited ${live.counts[at]}×, fresh ${want[at]}×`,
      ).toBe(-1);
      if (view.highlighted().length) crossed++;
    }
    expect(crossed).toBeGreaterThan(20);
  }, 30_000);
});

describe('a song across pages (PRD FR-116)', () => {
  afterEach(() => vi.restoreAllMocks());
  const fixture = SONG as unknown as {
    doc: { song: { sections: { type: string; startBar: number; bars: number }[] } };
    stage: { arrangement: Arrangement };
  };
  const a = fixture.stage.arrangement;
  const sections = fixture.doc.song.sections.map((s) => ({
    startBar: s.startBar,
    bars: s.bars,
    label: s.type,
  }));

  /** The song's `kind` sheet, its sections marked; and the pages it was asked to paint. */
  function songSheet(kind: string) {
    const { engraved } = engraveSvg(inputOf(a, kind, sections));
    const painted: number[] = [];
    const view = new SheetView(
      (n) => {
        painted.push(n);
        const c = document.createElement('canvas');
        c.width = 724;
        c.height = 1024;
        return c;
      },
      724,
      engraved,
      { highlight: '#000', halo: '#000', playhead: '#000' },
    );
    const notes =
      kind === 'score'
        ? a.parts.flatMap((p) => p.notes)
        : a.parts.find((p) => p.kind === kind)!.notes;
    return { view, engraved, painted, ids: new Set(notes.map((n) => n.id)) };
  }

  it('shows the next page in the top half once the playhead is in the bottom half, the highlight following across pages', () => {
    const { view, engraved, ids } = songSheet('melody');
    expect(engraved.pages).toBeGreaterThan(1);
    const pages = new Set<number>();
    let ahead = 0;
    for (let tick = 0; tick < a.loopTicks; tick += 120) {
      const sounding = soundingAt(a, tick);
      view.draw(tick, sounding);
      const m = measureAt(engraved, tick)!;
      const bottom = m.top >= engraved.split && m.page + 1 < engraved.pages;
      expect(view.shown(), `tick ${tick}`).toEqual(
        bottom ? [m.page + 1, m.page] : [m.page, m.page],
      );
      if (bottom) ahead++;
      pages.add(m.page);
      // Only sounding notes are lit, and every one with a head in the playhead's system is.
      const lit = view.highlighted();
      for (const id of lit) expect(sounding.has(id), `tick ${tick}: ${id}`).toBe(true);
      for (const id of sounding) {
        const here = engraved.heads
          .get(id)
          ?.some((b) => b.page === m.page && b.y >= m.top && b.y < m.bottom);
        if (ids.has(id) && here) expect(lit, `tick ${tick}: ${id}`).toContain(id);
      }
    }
    expect(ahead).toBeGreaterThan(0);
    expect(pages.size).toBe(engraved.pages);
  });

  it("turns a half over its time by the clock's ms, the lit notes untouched by it", () => {
    const { view, engraved } = songSheet('melody');
    view.setTurnMs(400);
    const m = engraved.measures.find((x) => x.page === 0 && x.top >= engraved.split)!;
    const at = (tick: number, now: number) => view.draw(tick, soundingAt(a, tick), now);
    at(m.start - 240, 1000);
    expect(view.turning).toBe(false);
    at(m.start, 1100);
    expect(view.shown()).toEqual([1, 0]);
    expect(view.turning).toBe(true);
    const lit = view.highlighted();
    at(m.start, 1300);
    expect(view.turning).toBe(true);
    expect(view.highlighted()).toEqual(lit);
    at(m.start, 1500);
    expect(view.turning).toBe(false);
    expect(view.highlighted()).toEqual(lit);
  });

  it('sends up only the rows a turn sweeps each frame, never its whole half (PRD § 7)', () => {
    const { view, engraved } = songSheet('melody');
    view.setTurnMs(400);
    const m = engraved.measures.find((x) => x.page === 0 && x.top >= engraved.split)!;
    view.draw(m.start - 240, soundingAt(a, m.start - 240), 1000);
    view.takeChanged();
    // The top half's rows, in the canvas's pixels.
    const half = Math.round(engraved.split * (724 / PAGE_W));
    const covered = new Array<boolean>(half).fill(false);
    for (let now = 1100; now <= 1516; now += 16) {
      view.draw(m.start, soundingAt(a, m.start), now);
      const rects = view.takeChanged();
      expect(rects, `${now} ms`).not.toBe('all');
      const rows = (rects as Rect[]).filter((r) => r.y < half);
      expect(
        rows.reduce((n, r) => n + r.h, 0),
        `${now} ms`,
      ).toBeLessThan(half / 3);
      for (const r of rows) for (let y = r.y; y < Math.min(half, r.y + r.h); y++) covered[y] = true;
    }
    expect(view.turning).toBe(false);
    // Swept a strip at a time, the whole half went up all the same.
    expect(covered.indexOf(false)).toBe(-1);
  });

  it('shades each row of a turning half once, and none once it lands', () => {
    const contexts = new WeakMap<HTMLCanvasElement, Composites>();
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (
      this: HTMLCanvasElement,
    ) {
      if (!contexts.has(this)) contexts.set(this, new Composites(this.width, this.height));
      return contexts.get(this) as unknown as CanvasRenderingContext2D;
    });
    const { view, engraved } = songSheet('melody');
    const live = contexts.get(view.live)!;
    view.setTurnMs(400);
    const m = engraved.measures.find((x) => x.page === 0 && x.top >= engraved.split)!;
    const half = Math.round(engraved.split * (724 / PAGE_W));
    const shaded = () => {
      let most = 0;
      for (let i = 0; i < half * 724; i++) most = Math.max(most, live.counts[i * 3 + 2]!);
      return most;
    };
    view.draw(m.start - 240, soundingAt(a, m.start - 240), 1000);
    let shading = 0;
    for (let now = 1100; now <= 1516; now += 16) {
      view.draw(m.start, soundingAt(a, m.start), now);
      const most = shaded();
      expect(most, `${now} ms`).toBeLessThanOrEqual(1);
      shading += most;
    }
    expect(shading).toBeGreaterThan(10);
    expect(view.turning).toBe(false);
    expect(shaded()).toBe(0);
    vi.restoreAllMocks();
  }, 30_000);

  it('pins a page for the sheet reader at its own width: lit as the stand lights it, the playhead only while there, never another page (TASK-378)', () => {
    const { engraved, ids } = songSheet('melody');
    expect(engraved.pages).toBeGreaterThan(1);
    const asked: [number, number][] = [];
    const paintAt = (n: number, w: number) => {
      asked.push([n, w]);
      return Object.assign(document.createElement('canvas'), {
        width: w,
        height: Math.round((w * PAGE_H) / PAGE_W),
      });
    };
    const colours = { highlight: '#000', halo: '#000', playhead: '#000' };
    const desk = new SheetView(paintAt, 724, engraved, colours);
    const pinned = desk.pinned(1, 1440);
    expect(pinned.live.width).toBe(1440);
    const playhead = () => (pinned as unknown as { playhead: unknown }).playhead;
    let on = 0;
    let off = 0;
    for (let tick = 0; tick < a.loopTicks; tick += 120) {
      const sounding = soundingAt(a, tick);
      pinned.draw(tick, sounding);
      expect(pinned.shown()).toEqual([1]);
      const expected = [...sounding]
        .filter((id) => ids.has(id) && engraved.heads.get(id)?.some((b) => b.page === 1))
        .sort((x, y) => x - y);
      expect(pinned.highlighted(), `tick ${tick}`).toEqual(expected);
      const here = measureAt(engraved, tick)?.page === 1;
      expect(playhead() !== null, `tick ${tick}`).toBe(here);
      if (here) on++;
      else off++;
    }
    expect(on).toBeGreaterThan(0);
    expect(off).toBeGreaterThan(0);
    expect(pinned.turning).toBe(false);
    // Only its own page was painted at the reader's width.
    expect(asked.filter(([, w]) => w === 1440).map(([n]) => n)).toEqual([1]);
  });

  it('paints each page once, as the playhead comes to it, and keeps only those near it', () => {
    // A context that draws nothing, so the paper asks for its pages.
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(
      () =>
        new Proxy(
          {},
          {
            get: (_, key) =>
              key === 'createLinearGradient' ? () => ({ addColorStop() {} }) : () => {},
            set: () => true,
          },
        ) as never,
    );
    const { view, engraved, painted } = songSheet('score');
    expect(painted).toEqual([0]);
    for (let tick = 0; tick < a.loopTicks; tick += 240) view.draw(tick, soundingAt(a, tick));
    expect(painted).toEqual(Array.from({ length: engraved.pages }, (_, i) => i));
    // Back to the top: page 0 painted again, the last pages let go long since.
    view.draw(0, soundingAt(a, 0));
    expect(painted.at(-1)).toBe(0);
  });
});

describe('only what changed is handed to the stage (the app leg, 2026-10-25)', () => {
  it('the whole canvas first, then a moving playhead’s strips alone — never the page', () => {
    const { view } = sheetOf(arrangement(0), 'melody');
    expect(view.takeChanged()).toBe('all');
    view.draw(0, new Set(), 0);
    expect(view.takeChanged()).not.toBe('all');
    // A beat on: the playhead's old strip put back and its new one drawn, nothing else.
    expect(view.draw(480, new Set(), 16)).toBe(true);
    const rects = view.takeChanged() as Rect[];
    expect(rects.length).toBeGreaterThan(0);
    const area = rects.reduce((sum, r) => sum + r.w * r.h, 0);
    expect(area).toBeGreaterThan(0);
    expect(area).toBeLessThan(0.02 * 724 * 1024);
    for (const r of rects) {
      expect(r.x).toBeGreaterThanOrEqual(0);
      expect(r.y).toBeGreaterThanOrEqual(0);
      expect(r.x + r.w).toBeLessThanOrEqual(724);
      expect(r.y + r.h).toBeLessThanOrEqual(1024);
    }
    // Taken: none until the next change.
    expect(view.takeChanged()).toEqual([]);
  });
});

describe('the stage’s sheets leave the playhead to the stage (PRD § 7, 2026-10-25)', () => {
  it('a moving playhead changes nothing on the page, and says where it stands', () => {
    const { view } = sheetOf(arrangement(0), 'melody');
    view.paintsPlayhead(false);
    view.takeChanged();
    view.draw(0, new Set(), 0);
    const first = view.playheadAt();
    expect(first).not.toBeNull();
    // A beat on, nothing lit: the page untouched, the line moved along.
    expect(view.draw(480, new Set(), 16)).toBe(false);
    expect(view.takeChanged()).toEqual([]);
    expect(view.playheadAt()!.x).toBeGreaterThan(first!.x);
    expect(view.playheadAt()!.w).toBe(1);
  });
});
