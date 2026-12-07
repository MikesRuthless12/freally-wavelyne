/**
 * ⛔⛔ **THE GRID SHOWS THE SNAP** — TASK-437F (the owner, 2026-11-04: *"when you switch
 * between note sizes, then the piano roll should have grids that show that"*).
 *
 * The roll draws a line at every snap step (it did, at 45 % of a beat line's grey — too
 * faint to see): bars strongest, beats next, the snap's steps wherever they are 6 px
 * apart or more; alternate bars shaded (alternate beats, zoomed in); triplets as
 * triplets; *Off* shows bars and beats. ⛔ The bar is the METRE's, read from the time
 * signature map — a 3/4 or a 7/8 bar is not `ppq * 4`.
 */

import { describe, expect, it } from 'vitest';

import {
  contrastRatio,
  declarationsIn,
  parseHex,
  readTokensCss,
  themeDeclarations,
} from '../../../styles/tokens.parse';
import { barBeatAt, barsBetween } from '../../../lib/bars';
import { barAt, gridOf, stepCell } from './grid';

const PPQ = 960;
const FOUR_FOUR = [{ tick: 0, numerator: 4, denominator: 4 }];

const ticksOf = (lines: readonly { tick: number; kind: string }[], kind: string): number[] =>
  lines.filter((line) => line.kind === kind).map((line) => line.tick);

describe('⛔ TASK-437F: the grid shows the snap', () => {
  it('draws a line at every snap step, bars and beats above them', () => {
    const { lines } = gridOf({
      firstTick: 0,
      lastTick: PPQ * 4,
      ppq: PPQ,
      step: PPQ / 4,
      pixelsPerTick: 0.1,
      signatures: FOUR_FOUR,
      offset: 0,
    });
    expect(ticksOf(lines, 'bar')).toEqual([0, 3840]);
    expect(ticksOf(lines, 'beat')).toEqual([960, 1920, 2880]);
    // a sixteenth at 0.1 px per tick is 24 px apart: every one drawn
    expect(ticksOf(lines, 'step')).toHaveLength(12);
  });

  it('hides the steps closer than 6 px, never the bars', () => {
    const { lines } = gridOf({
      firstTick: 0,
      lastTick: PPQ * 8,
      ppq: PPQ,
      step: PPQ / 4,
      pixelsPerTick: 0.02, // a sixteenth is 4.8 px
      signatures: FOUR_FOUR,
      offset: 0,
    });
    expect(ticksOf(lines, 'step')).toEqual([]);
    expect(ticksOf(lines, 'bar')).toEqual([0, 3840, 7680]);
  });

  it('⛔ triplets as triplets: three to a beat', () => {
    const { lines } = gridOf({
      firstTick: 0,
      lastTick: PPQ,
      ppq: PPQ,
      step: PPQ / 3,
      pixelsPerTick: 0.1,
      signatures: FOUR_FOUR,
      offset: 0,
    });
    expect(ticksOf(lines, 'step')).toEqual([320, 640]);
  });

  it('⛔ Off shows bars and beats, no steps', () => {
    const { lines } = gridOf({
      firstTick: 0,
      lastTick: PPQ * 4,
      ppq: PPQ,
      step: 0,
      pixelsPerTick: 0.1,
      signatures: FOUR_FOUR,
      offset: 0,
    });
    expect(ticksOf(lines, 'step')).toEqual([]);
    expect(ticksOf(lines, 'beat')).toEqual([960, 1920, 2880]);
  });

  it('⛔ a 3/4 bar and a 7/8 bar are the metre’s, not ppq × 4', () => {
    const waltz = gridOf({
      firstTick: 0,
      lastTick: PPQ * 6,
      ppq: PPQ,
      step: 0,
      pixelsPerTick: 0.1,
      signatures: [{ tick: 0, numerator: 3, denominator: 4 }],
      offset: 0,
    });
    expect(ticksOf(waltz.lines, 'bar')).toEqual([0, 2880, 5760]);
    const seven = gridOf({
      firstTick: 0,
      lastTick: PPQ * 7,
      ppq: PPQ,
      step: 0,
      pixelsPerTick: 0.1,
      signatures: [{ tick: 0, numerator: 7, denominator: 8 }],
      offset: 0,
    });
    // a 7/8 bar is seven eighths: 3360 ticks, its beats eighths
    expect(ticksOf(seven.lines, 'bar')).toEqual([0, 3360, 6720]);
    expect(ticksOf(seven.lines, 'beat').slice(0, 3)).toEqual([480, 960, 1440]);
  });

  it('⛔ follows the map: a change of metre inside the clip, counted where it starts', () => {
    // the clip starts at song tick 3840 (its source tick 0); 4/4, then 3/4 from song
    // tick 7680 — the source's tick 3840
    const { lines } = gridOf({
      firstTick: 0,
      lastTick: 3840 + 2880 * 2,
      ppq: PPQ,
      step: 0,
      pixelsPerTick: 0.1,
      signatures: [
        { tick: 0, numerator: 4, denominator: 4 },
        { tick: 7680, numerator: 3, denominator: 4 },
      ],
      offset: 3840,
    });
    expect(ticksOf(lines, 'bar')).toEqual([0, 3840, 6720, 9600]);
  });

  // ⛔⛔ R3-3 (488.2): **the roll's bars are the song's.** A mark that falls mid-bar takes
  // over at the NEXT bar line — the bar in progress finishes — as the arrangement's ruler
  // counts (`barsBetween`) and a song lands (`smf_import::bar_line_at_or_after`). The roll
  // started the new metre at the mark itself, so from there on its bars were not the song's,
  // and its ruler's numbers (`barBeatAt`) said one bar twice.
  it('⛔ a metre marked mid-bar starts at the next bar line, as the song counts it', () => {
    const map = [
      { tick: 0, numerator: 4, denominator: 4 },
      // half-way through bar 2
      { tick: 5_760, numerator: 3, denominator: 4 },
    ];
    for (const offset of [0, 3_840, 1_000]) {
      const span = 16_000;
      const { lines } = gridOf({
        firstTick: 0,
        lastTick: span,
        ppq: PPQ,
        step: 0,
        pixelsPerTick: 0.1,
        signatures: map,
        offset,
      });
      const song = barsBetween(offset, offset + span + 1, PPQ, map).map((bar) => bar.tick - offset);
      expect(ticksOf(lines, 'bar'), `offset ${String(offset)}`).toEqual(song);
    }
    const { lines } = gridOf({
      firstTick: 0,
      lastTick: 14_000,
      ppq: PPQ,
      step: 0,
      pixelsPerTick: 0.1,
      signatures: map,
      offset: 0,
    });
    expect(ticksOf(lines, 'bar')).toEqual([0, 3_840, 7_680, 10_560, 13_440]);
    // ⚠ And every bar numbered once, in order.
    expect(ticksOf(lines, 'bar').map((tick) => barBeatAt(tick, PPQ, map).bar)).toEqual([
      1, 2, 3, 4, 5,
    ]);
  });

  it('⛔ before the first mark, the first mark’s metre — from the song’s start', () => {
    const map = [{ tick: 1_920, numerator: 3, denominator: 4 }];
    const { lines } = gridOf({
      firstTick: 0,
      lastTick: 6_000,
      ppq: PPQ,
      step: 0,
      pixelsPerTick: 0.1,
      signatures: map,
      offset: 0,
    });
    expect(ticksOf(lines, 'bar')).toEqual(barsBetween(0, 6_001, PPQ, map).map((bar) => bar.tick));
  });

  // ⛔⛔ R3-8 (488.2): **a clip whose window starts before the song** (its source's tick 0 sits
  // before the song's 0) has the grid over that part too — the first metre's, counted back from
  // the song's start, as the snap counts it there. ▶ The grid drew nothing before the song's
  // start, while the notes there still snapped.
  it('⛔ before the song’s start, the first metre counted back', () => {
    const { lines, shades } = gridOf({
      firstTick: 0,
      lastTick: 4_000,
      ppq: PPQ,
      step: 0,
      pixelsPerTick: 0.05,
      signatures: FOUR_FOUR,
      offset: -1_920,
    });
    // the song's tick 0 is the source's 1 920; its beats before are the song's −1 920 and −960
    expect(ticksOf(lines, 'bar')).toEqual([1_920]);
    expect(ticksOf(lines, 'beat')).toEqual([0, 960, 2_880, 3_840]);
    // ⚠ The bar before the song's first is shaded, as bar 2 is: the alternation counts on.
    expect(shades).toEqual([{ from: -1_920, to: 1_920 }]);
  });

  // ⛔⛔ R3-8 (488.2): **the cells the snap lands in are the grid's own** (`barAt`, `stepCell`),
  // one walk of the metres for both, so the snap can never part from the lines drawn.
  it('⛔ the snap’s cells are the drawn bars and steps, whatever the metre and the offset', () => {
    const map = [
      { tick: 0, numerator: 4, denominator: 4 },
      { tick: 5_760, numerator: 3, denominator: 4 },
      { tick: 12_000, numerator: 7, denominator: 8 },
    ];
    for (const offset of [0, 1_000, -1_920]) {
      const { lines } = gridOf({
        firstTick: 0,
        lastTick: 24_000,
        ppq: PPQ,
        step: 480,
        pixelsPerTick: 0.1,
        signatures: map,
        offset,
      });
      const bars = new Set(ticksOf(lines, 'bar'));
      const drawn = new Set(lines.map((line) => line.tick));
      for (let tick = 0; tick < 23_000; tick += 37) {
        const bar = barAt(tick + offset, PPQ, map);
        const cell = stepCell(tick + offset, 480, PPQ, map);
        const where = `tick ${String(tick)}, offset ${String(offset)}`;
        // every bar the snap names is a bar line drawn (when on screen), and every cell edge a line
        if (bar.from - offset >= 0) expect(bars.has(bar.from - offset), where).toBe(true);
        if (cell.from - offset >= 0) expect(drawn.has(cell.from - offset), where).toBe(true);
        expect(cell.from).toBeLessThanOrEqual(tick + offset);
        expect(cell.to).toBeGreaterThan(tick + offset);
        expect(cell.to).toBeLessThanOrEqual(bar.to);
      }
    }
  });

  it('shades alternate bars, or alternate beats zoomed in', () => {
    const wide = gridOf({
      firstTick: 0,
      lastTick: PPQ * 16,
      ppq: PPQ,
      step: 0,
      pixelsPerTick: 0.05,
      signatures: FOUR_FOUR,
      offset: 0,
    });
    expect(wide.shades).toEqual([
      { from: 3840, to: 7680 },
      { from: 11520, to: 15360 },
    ]);
    const close = gridOf({
      firstTick: 0,
      lastTick: PPQ * 4,
      ppq: PPQ,
      step: 0,
      pixelsPerTick: 0.2, // a beat is 192 px
      signatures: FOUR_FOUR,
      offset: 0,
    });
    expect(close.shades).toEqual([
      { from: 960, to: 1920 },
      { from: 2880, to: 3840 },
    ]);
  });
});

describe('⛔ TASK-437F: the bar line at 3:1 against the roll’s ground, both themes', () => {
  /** An `rgb(r g b / a%)` laid over a hex ground. */
  function over(rgba: string, ground: string): string {
    const m = /rgb\((\d+) (\d+) (\d+) \/ ([\d.]+)%\)/.exec(rgba);
    const g = parseHex(ground);
    expect(m, `${rgba} is not an rgb() with alpha`).not.toBeNull();
    expect(g).not.toBeNull();
    const a = Number(m?.[4]) / 100;
    const mix = [1, 2, 3].map((i) => Math.round(Number(m?.[i]) * a + (g?.[i - 1] ?? 0) * (1 - a)));
    return `#${mix.map((v) => v.toString(16).padStart(2, '0')).join('')}`;
  }

  const root = declarationsIn(readTokensCss(), ':root');
  it('dark and light', () => {
    for (const [line, ground] of [
      ['--roll-grid-bar', '--roll-ground'],
      ['--light-roll-grid-bar', '--light-roll-ground'],
    ] as const) {
      const value = root.get(line);
      const base = root.get(ground);
      expect(value, `${line} is not declared`).toBeDefined();
      expect(base, `${ground} is not declared`).toBeDefined();
      const mixed = over(value ?? '', base ?? '#000000');
      const ratio = contrastRatio(mixed, base ?? '#000000');
      expect(ratio, `${line} on ${ground}`).toBeGreaterThanOrEqual(3);
    }
  });

  // ⛔ R3-9 (488.2): **the rows the roll PAINTS**, not `--roll-ground` alone — which `paintRows`
  // never paints. A black key's row is `--color-surface`, a white key's `--color-surface-2`, an
  // out-of-key row `--color-surface` washed at 55 % over its key colour, and an alternate bar
  // wears `--roll-bar-shade` over any of them (`draw.ts` `paintRows`, `paintGrid`). The bar line
  // is drawn over each, so it holds 3:1 on each, in both themes.
  it('on every row the roll paints, shaded or not, dark and light', () => {
    /** One hex laid over another at `alpha`. */
    function mixHex(top: string, alpha: number, ground: string): string {
      const t = parseHex(top);
      const g = parseHex(ground);
      expect(t, `${top} is not a hex`).not.toBeNull();
      expect(g, `${ground} is not a hex`).not.toBeNull();
      const mix = [0, 1, 2].map((i) =>
        Math.round((t?.[i] ?? 0) * alpha + (g?.[i] ?? 0) * (1 - alpha)),
      );
      return `#${mix.map((v) => v.toString(16).padStart(2, '0')).join('')}`;
    }
    for (const [theme, prefix] of [
      ['dark', '--'],
      ['light', '--light-'],
    ] as const) {
      const kit = themeDeclarations(theme);
      const black = kit.get('--color-surface') ?? '';
      const white = kit.get('--color-surface-2') ?? '';
      const line = root.get(`${prefix}roll-grid-bar`) ?? '';
      const shade = root.get(`${prefix}roll-bar-shade`) ?? '';
      const rows = [black, white, mixHex(black, 0.55, white), mixHex(black, 0.55, black)];
      for (const row of [...rows, ...rows.map((each) => over(shade, each))]) {
        const ratio = contrastRatio(over(line, row), row);
        expect(ratio, `${theme}: ${prefix}roll-grid-bar on ${row}`).toBeGreaterThanOrEqual(3);
      }
    }
  });
});
