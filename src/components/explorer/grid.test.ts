/**
 * ⛔⛔ **THE EXPLORER'S GRIDS, AS ARITHMETIC** — TASK-437I's axe pass: the instrument list and My
 * Sounds are ARIA grids (the APG *grid* pattern), so a row's actions are its own cells rather than
 * buttons a listbox may not hold. These hold where each key goes, without a layout; the walks
 * themselves are `devicewalk.test.tsx` and `soundswalk.test.tsx`.
 */

import { describe, expect, it } from 'vitest';

import { gridStep, holding, NAME_COL, tabIndexAt, tabStop } from './grid';

/** ⚠ Ragged rows, as the instrument list has: an effect has no Hear, a plugin no star or PACK. */
const COLUMNS: readonly (readonly number[])[] = [
  [1, 2, 3, 4, 5],
  [1, 5],
  [1, 2, 5],
  [1, 2, 3, 4, 5],
];
const columnsOf = (row: number): readonly number[] => COLUMNS[row] ?? [NAME_COL];

const step = (
  key: string,
  row: number,
  col: number,
  options: { ctrl?: boolean; rtl?: boolean } = {},
) =>
  gridStep(
    key,
    { ctrl: options.ctrl === true },
    { row, col },
    COLUMNS.length,
    columnsOf,
    options.rtl === true,
  );

describe('⛔ gridStep — where each key of the grid goes', () => {
  it('→ and ← step between a row’s own cells, and stop at its ends', () => {
    expect(step('ArrowRight', 0, 1)).toEqual({ row: 0, col: 2 });
    expect(step('ArrowRight', 0, 4)).toEqual({ row: 0, col: 5 });
    expect(step('ArrowRight', 0, 5)).toEqual({ row: 0, col: 5 });
    expect(step('ArrowLeft', 0, 2)).toEqual({ row: 0, col: 1 });
    expect(step('ArrowLeft', 0, 1)).toEqual({ row: 0, col: 1 });
    // ⚠ A row without the columns between steps over them.
    expect(step('ArrowRight', 1, 1)).toEqual({ row: 1, col: 5 });
  });

  it('⛔ right to left, ← steps on and → steps back', () => {
    expect(step('ArrowLeft', 0, 1, { rtl: true })).toEqual({ row: 0, col: 2 });
    expect(step('ArrowRight', 0, 2, { rtl: true })).toEqual({ row: 0, col: 1 });
  });

  it('↓ and ↑ move a row, in the same column, and stop at the list’s ends', () => {
    expect(step('ArrowDown', 0, 1)).toEqual({ row: 1, col: 1 });
    expect(step('ArrowDown', 2, 5)).toEqual({ row: 3, col: 5 });
    expect(step('ArrowUp', 0, 3)).toEqual({ row: 0, col: 3 });
    expect(step('ArrowDown', 3, 1)).toEqual({ row: 3, col: 1 });
  });

  it('⚠ a row without that column takes the nearest one before it', () => {
    // Row 1 has only the name and Add: the star's column lands on the name.
    expect(step('ArrowDown', 0, 3)).toEqual({ row: 1, col: 1 });
    expect(step('ArrowUp', 3, 4)).toEqual({ row: 2, col: 2 });
  });

  it('Home and End go to the row’s first and last cells; with Ctrl, the list’s', () => {
    expect(step('Home', 2, 5)).toEqual({ row: 2, col: 1 });
    expect(step('End', 2, 1)).toEqual({ row: 2, col: 5 });
    expect(step('Home', 3, 4, { ctrl: true })).toEqual({ row: 0, col: 1 });
    expect(step('End', 0, 1, { ctrl: true })).toEqual({ row: 3, col: 5 });
  });

  it('⚠ a key that is not the grid’s is left alone', () => {
    expect(step('a', 0, 1)).toBeNull();
    expect(step('Enter', 0, 1)).toBeNull();
    expect(step(' ', 0, 1)).toBeNull();
    expect(step('Delete', 0, 1)).toBeNull();
  });
});

describe('⛔ tabStop — the grid’s one place in the tab order', () => {
  const drawn = [
    { key: 'a', cols: [1, 2, 5] },
    { key: 'b', cols: [1, 5] },
    { key: 'c', cols: [1, 2, 5] },
  ];

  it('is the cell the walk last held, while its row is drawn', () => {
    expect(tabStop({ key: 'c', col: 2 }, 'a', drawn)).toEqual({ key: 'c', col: 2 });
  });

  it('⚠ falls to the name where the row has lost that column', () => {
    expect(tabStop({ key: 'b', col: 2 }, null, drawn)).toEqual({ key: 'b', col: NAME_COL });
  });

  it('is the selected row’s name when the held row is not drawn, else the first drawn row’s', () => {
    expect(tabStop({ key: 'gone', col: 5 }, 'b', drawn)).toEqual({ key: 'b', col: NAME_COL });
    expect(tabStop(null, 'gone', drawn)).toEqual({ key: 'a', col: NAME_COL });
    expect(tabStop(null, null, [])).toBeNull();
  });

  it('⚠ only the stop’s own cell is 0; every other cell, and every cell of no stop, is -1', () => {
    const stop = { key: 'b', col: 5 };
    expect(tabIndexAt(stop, 'b', 5)).toBe(0);
    expect(tabIndexAt(stop, 'b', 1)).toBe(-1);
    expect(tabIndexAt(stop, 'a', 5)).toBe(-1);
    expect(tabIndexAt(null, 'b', 5)).toBe(-1);
  });
});

describe('⛔ holding — the walk’s hold moved to a cell', () => {
  it('is the cell, and the very same hold when it is the cell already (nothing re-renders)', () => {
    const was = { key: 'a', col: 2 };
    expect(holding('a', 2)(was)).toBe(was);
    expect(holding('a', 5)(was)).toEqual({ key: 'a', col: 5 });
    expect(holding('b', 2)(was)).toEqual({ key: 'b', col: 2 });
    expect(holding('a', 2)(null)).toEqual({ key: 'a', col: 2 });
  });
});
