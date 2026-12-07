/**
 * ⛔ **The virtual window's arithmetic** — TASK-382's *"virtualised rows"*,
 * held to its numbers without a layout (jsdom has none).
 */

import { describe, expect, it } from 'vitest';

import { FALLBACK_ROW_PX, OVERSCAN, rowsDrawn, windowOf } from './virtualRows';

describe('⛔ rowsDrawn — the window, and the kept row outside it (R5-3)', () => {
  it('draws the window alone when the kept row is in it, or there is none', () => {
    const window = [4, 5, 6].map((index) => ({ index, skipped: 0 }));
    expect(rowsDrawn(4, 7, 100)).toEqual(window);
    expect(rowsDrawn(4, 7, 100, 5)).toEqual(window);
    expect(rowsDrawn(4, 7, 100, -1)).toEqual(window);
    expect(rowsDrawn(4, 7, 100, 100)).toEqual(window);
  });

  it('⛔ keeps a row above the window first, the rows between stood for by space', () => {
    expect(rowsDrawn(40, 42, 100, 2)).toEqual([
      { index: 2, skipped: 0 },
      { index: 40, skipped: 37 },
      { index: 41, skipped: 0 },
    ]);
  });

  it('⛔ keeps a row below the window last, the same way', () => {
    expect(rowsDrawn(0, 2, 100, 90)).toEqual([
      { index: 0, skipped: 0 },
      { index: 1, skipped: 0 },
      { index: 90, skipped: 88 },
    ]);
  });

  // ⛔ The rest of R5-3, round two: the selected row AND the row holding focus.
  it('⛔ keeps every row asked for, each in its place, once', () => {
    expect(rowsDrawn(40, 42, 100, [90, 2, 41, 90])).toEqual([
      { index: 2, skipped: 0 },
      { index: 40, skipped: 37 },
      { index: 41, skipped: 0 },
      { index: 90, skipped: 48 },
    ]);
    expect(rowsDrawn(40, 42, 100, [5, 2])).toEqual([
      { index: 2, skipped: 0 },
      { index: 5, skipped: 2 },
      { index: 40, skipped: 34 },
      { index: 41, skipped: 0 },
    ]);
  });
});

describe('⛔ windowOf — the rows worth drawing', () => {
  it('draws the rows in view and the overscan either side, never past the ends', () => {
    // 1,648 rows of 50 px, a 500 px view scrolled to row 100.
    const { from, to } = windowOf(1_648, 50, 100 * 50, 500);
    expect(from).toBe(100 - OVERSCAN);
    expect(to).toBe(110 + OVERSCAN);
  });

  it('starts at the top and stops at the bottom', () => {
    expect(windowOf(1_648, 50, 0, 500)).toEqual({ from: 0, to: 10 + OVERSCAN });
    expect(windowOf(1_648, 50, 1_648 * 50, 500)).toEqual({
      from: 1_648 - OVERSCAN,
      to: 1_648,
    });
  });

  it('draws a short list whole, and an empty one as nothing', () => {
    expect(windowOf(3, 50, 0, 500)).toEqual({ from: 0, to: 3 });
    expect(windowOf(0, 50, 0, 500)).toEqual({ from: 0, to: 0 });
  });

  it('⚠ a row height not yet measured is the fallback, never a divide by zero', () => {
    const { to } = windowOf(1_648, 0, 0, FALLBACK_ROW_PX * 4);
    expect(to).toBe(4 + OVERSCAN);
  });

  it('⚠ a view above the list (a negative top) is the list’s top', () => {
    expect(windowOf(100, 50, -300, 500).from).toBe(0);
  });
});
