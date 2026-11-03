/**
 * ⛔ A sheet's bars on Wavelyne's maps (Phase M4, TASK-391): the metre map's bars, counted from
 * each mark; the key each bar is written in; and the sections the markers open, by `grade.rs`'
 * rule 2 on those bars.
 */
import { describe, expect, it } from 'vitest';

import type { TimeSigMark } from '../bindings/TimeSigMark';
import { barsBetween } from '../lib/bars';
import { PPQ } from '../score/state/transport';
import { MAX_SHEET_BARS, barIndexAt, barsOf, keysOf, sectionsOf, spanOf } from './metre';

const mark = (tick: number, numerator: number, denominator: number) => ({
  tick,
  numerator,
  denominator,
});
const SEVEN = 7 * 480;

describe('the bars of the metre map (TASK-391)', () => {
  it('counts each metre from its mark: 4/4, then 7/8, then 3/4', () => {
    const metres = [mark(0, 4, 4), mark(3840, 7, 8), mark(3840 + 2 * SEVEN, 3, 4)];
    const bars = barsOf(metres, 3840 + 2 * SEVEN + 2 * 2880);
    expect(bars.map((b) => [b.start, b.length, b.sig.join('/')])).toEqual([
      [0, 3840, '4/4'],
      [3840, SEVEN, '7/8'],
      [3840 + SEVEN, SEVEN, '7/8'],
      [3840 + 2 * SEVEN, 2880, '3/4'],
      [3840 + 2 * SEVEN + 2880, 2880, '3/4'],
    ]);
    expect(spanOf(bars)).toBe(3840 + 2 * SEVEN + 2 * 2880);
    expect(barIndexAt(bars, 3840 + SEVEN + 1)).toBe(2);
  });

  it('is 4/4 with no map; before the first mark, the first mark’s metre (the ruler’s); one bar at least', () => {
    expect(barsOf([], 1).map((b) => b.sig.join('/'))).toEqual(['4/4']);
    expect(barsOf([mark(3840, 3, 4)], 2 * 2880).map((b) => [b.start, b.sig.join('/')])).toEqual([
      [0, '3/4'],
      [2880, '3/4'],
    ]);
  });

  it('⛔ starts a mark that falls inside a bar at the next bar line, and ignores one it cannot engrave', () => {
    // The bar the mark falls in runs whole, as the ruler draws it; the 3/4 starts at the next line.
    const bars = barsOf([mark(0, 4, 4), mark(1920, 3, 4), mark(960, 0, 4)], 3840 + 2880);
    expect(bars.map((b) => [b.start, b.length, b.sig.join('/')])).toEqual([
      [0, 3840, '4/4'],
      [3840, 2880, '3/4'],
    ]);
  });

  it('⛔ draws its bar lines where the ruler does (`barsBetween`), whatever the map', () => {
    const maps: TimeSigMark[][] = [
      [mark(0, 4, 4)],
      [mark(0, 4, 4), mark(3840, 7, 8), mark(3840 + 2 * SEVEN, 3, 4)],
      // A mark off a bar line, two in one bar, and a first mark after tick 0.
      [mark(0, 4, 4), mark(1920, 3, 4)],
      [mark(0, 4, 4), mark(1000, 5, 8), mark(2000, 6, 8)],
      [mark(3840, 7, 8), mark(3840 + 4 * SEVEN, 2, 2)],
    ];
    const end = 40 * 3840;
    for (const metres of maps) {
      const ruler = barsBetween(0, end, PPQ, metres).map((line) => line.tick);
      const sheet = barsOf(metres, end);
      expect(
        sheet.map((b) => b.start),
        JSON.stringify(metres),
      ).toEqual(ruler);
      // Each bar runs to the next one's line, the metre in force there its own.
      sheet.forEach((b, i) => {
        if (i + 1 < sheet.length) expect(b.start + b.length).toBe(sheet[i + 1]!.start);
      });
    }
  });

  it('is the even bars of one metre when the map has one mark', () => {
    expect(barsOf([mark(0, 6, 8)], 4 * 2880)).toEqual(
      [0, 1, 2, 3].map((i) => ({ start: i * 2880, length: 2880, sig: [6, 8] })),
    );
  });

  it('⛔ is bounded, whatever the map', () => {
    expect(barsOf([mark(0, 1, 64)], 1e9)).toHaveLength(MAX_SHEET_BARS);
  });
});

describe('the key of each bar (TASK-391)', () => {
  const bars = barsOf([mark(0, 4, 4)], 4 * 3840);

  it('is the mark in force at its start, a mark mid-bar the next bar’s', () => {
    const keys = keysOf(
      [
        { tick: 0, root: 0, scale: 'major' },
        { tick: 3840 + 100, root: 2, scale: 'major' },
        { tick: 3 * 3840, root: 9, scale: 'natural_minor' },
      ],
      bars,
    );
    expect(keys.map((k) => k.vexKey)).toEqual(['C', 'C', 'D', 'C']);
  });

  it('is C major with no map', () => {
    expect(keysOf([], bars).map((k) => k.vexKey)).toEqual(['C', 'C', 'C', 'C']);
  });
});

describe('the sections the markers open (grade.rs rule 2, TASK-391)', () => {
  const bars = barsOf([mark(0, 4, 4), mark(2 * 3840, 7, 8)], 2 * 3840 + 4 * SEVEN);
  const marker = (tick: number, name: string) => ({ tick, name, color: 0 });

  it('opens each at the bar line nearest it, half a bar rounding later, to the next or the end', () => {
    expect(
      sectionsOf(
        [
          marker(0, 'Intro'),
          marker(3840 + 1920, 'Verse'),
          marker(2 * 3840 + SEVEN + 100, ' Hook '),
        ],
        bars,
      ),
    ).toEqual([
      { startBar: 0, bars: 2, label: 'Intro' },
      { startBar: 2, bars: 1, label: 'Verse' },
      { startBar: 3, bars: 3, label: 'Hook' },
    ]);
  });

  it('skips a nameless marker, a second in one bar and one past the end', () => {
    expect(
      sectionsOf(
        [marker(0, ''), marker(10, 'A'), marker(20, 'B'), marker(10 * 3840, 'Late')],
        bars,
      ),
    ).toEqual([{ startBar: 0, bars: 6, label: 'A' }]);
  });
});
