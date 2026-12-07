/**
 * ⛔⛔ **THE EXPLORER'S GRIDS — THE INSTRUMENT LIST AND MY SOUNDS** — TASK-437I's axe pass.
 *
 * ▶ Both lists were `listbox`es whose rows carried their actions — Hear, the star, PACK, Add;
 * Remove and Add — beside the option. A listbox may hold only options, and an option may not hold
 * a control (axe's `aria-required-children`), so the layout pass named those two nodes as its one
 * allowed exception. ⛔ The fix is the APG *grid* pattern, not a quieter axe:
 *
 * - each row a `row` (selected, named, numbered in the WHOLE list by `aria-rowindex` — the
 *   instrument list is virtualised, so `aria-rowcount` on the grid says how long it is);
 * - its name and each of its actions a `gridcell`, numbered by `aria-colindex` so a ragged row (an
 *   effect has no Hear, a plugin no star) still says which column each is;
 * - the whole list **one tab stop** (a roving `tabindex`): the cell the walk last held;
 * - ↑/↓ move a row in the same column, ←/→ a cell (mirrored right to left), Home/End the row's
 *   ends, Ctrl+Home/Ctrl+End the list's, Enter acts.
 *
 * ⚠ **The cell is the widget's**: focus goes to its button, or — where the button is disabled and
 * takes no focus — to the cell itself, which says why on the kit's tooltip. So a producer walking
 * to an Add that cannot act is told why rather than skipped past it.
 *
 * ⚠ This module is the arithmetic, the DOM's two questions (which cell holds focus, and focus
 * that one) and the keys both lists share (`gridKeyDown`); what each move MEANS — selecting,
 * playing — is each list's own (`Browser.tsx`, `SoundsPlace.tsx`).
 */

import type { KeyboardEvent } from 'react';

import { pageIsRtl } from '../kit/layer';

/** ⛔ The name's column — every row's first, and the one a row's selection is heard from. */
export const NAME_COL = 1;

/** A cell, by its row's index in the whole list (from 0) and its column (`aria-colindex`, from 1). */
export interface GridCell {
  readonly row: number;
  readonly col: number;
}

/** ⛔ The cell the walk holds: its row by the row's key, and its column. */
export interface HeldCell {
  readonly key: string;
  readonly col: number;
}

/** ⚠ The nearest of `cols` at or before `col`, else the first — where ↑/↓ land in a ragged row. */
function columnNear(cols: readonly number[], col: number): number {
  let near = cols[0] ?? NAME_COL;
  for (const each of cols) if (each <= col) near = each;
  return near;
}

/**
 * ⛔ **Where `key` goes from `from`**, or `null` for a key that is not the grid's (it passes on).
 * At an edge the answer is `from` itself: the key is still the grid's, and must not reach the
 * window — ↓ on the last row moving the arrangement's clips is CRA8 again.
 *
 * ⚠ `columnsOf` answers from the DATA, ascending, so a row the virtual window has not drawn answers
 * too. ⚠ Modifiers other than Ctrl (or ⌘) are not read: a held Shift walks as the list always has.
 */
export function gridStep(
  key: string,
  modifiers: { readonly ctrl: boolean },
  from: GridCell,
  rowCount: number,
  columnsOf: (row: number) => readonly number[],
  rtl: boolean,
): GridCell | null {
  if (rowCount <= 0) return null;
  const cols = columnsOf(from.row);
  const forward = rtl ? 'ArrowLeft' : 'ArrowRight';
  const back = rtl ? 'ArrowRight' : 'ArrowLeft';
  switch (key) {
    case 'ArrowDown':
    case 'ArrowUp': {
      const row = from.row + (key === 'ArrowDown' ? 1 : -1);
      // ⚠ It stops at the ends rather than wrapping (CRA8's rule).
      if (row < 0 || row >= rowCount) return from;
      return { row, col: columnNear(columnsOf(row), from.col) };
    }
    case forward:
      return { row: from.row, col: cols.find((col) => col > from.col) ?? from.col };
    case back:
      return { row: from.row, col: cols.filter((col) => col < from.col).at(-1) ?? from.col };
    case 'Home':
      return modifiers.ctrl
        ? { row: 0, col: columnsOf(0)[0] ?? NAME_COL }
        : { row: from.row, col: cols[0] ?? NAME_COL };
    case 'End': {
      if (!modifiers.ctrl) return { row: from.row, col: cols.at(-1) ?? NAME_COL };
      const last = rowCount - 1;
      return { row: last, col: columnsOf(last).at(-1) ?? NAME_COL };
    }
    default:
      return null;
  }
}

/** A drawn row, as the tab stop asks of it: its key and the columns it has. */
export interface DrawnRow {
  readonly key: string;
  readonly cols: readonly number[];
}

/**
 * ⛔⛔ **THE GRID'S ONE PLACE IN THE TAB ORDER** — the cell the walk last held while its row is
 * drawn; else the selected row's name; else the first drawn row's. ⚠ Always a DRAWN row, or Tab
 * would pass over the whole list — which is why the held row is kept drawn wherever the panel is
 * scrolled (`virtualRows.ts`' `keep`).
 */
export function tabStop(
  held: HeldCell | null,
  selected: string | null,
  drawn: readonly DrawnRow[],
): HeldCell | null {
  const heldRow = held === null ? undefined : drawn.find((row) => row.key === held.key);
  if (held !== null && heldRow !== undefined) {
    return { key: held.key, col: heldRow.cols.includes(held.col) ? held.col : NAME_COL };
  }
  const chosen = drawn.find((row) => row.key === selected) ?? drawn[0];
  return chosen === undefined ? null : { key: chosen.key, col: NAME_COL };
}

/** ⛔ A cell's `tabIndex`: 0 for the grid's one stop (`tabStop`), -1 for every other cell. */
export function tabIndexAt(stop: HeldCell | null, key: string, col: number): 0 | -1 {
  return stop !== null && stop.key === key && stop.col === col ? 0 : -1;
}

/**
 * ⚠ **The walk now holds `key`'s column `col`** — a state updater, handing back the very hold it
 * had when that is the cell already, so a focus that moves nothing re-renders nothing.
 */
export const holding =
  (key: string, col: number) =>
  (was: HeldCell | null): HeldCell =>
    was !== null && was.key === key && was.col === col ? was : { key, col };

/** ⛔ The cell holding `target` and its row: the row's index (from `aria-rowindex`) and the column. */
export function cellAt(
  target: EventTarget | null,
): { readonly row: number; readonly col: number; readonly cell: HTMLElement } | null {
  if (!(target instanceof Element)) return null;
  const cell = target.closest<HTMLElement>('[role="gridcell"]');
  const row = cell?.closest<HTMLElement>('[role="row"]');
  if (cell === null || cell === undefined || row === null || row === undefined) return null;
  const col = Number(cell.getAttribute('aria-colindex'));
  const index = Number(row.getAttribute('aria-rowindex')) - 1;
  if (!Number.isInteger(col) || col < 1 || !Number.isInteger(index) || index < 0) return null;
  return { row: index, col, cell };
}

/**
 * ⛔ **What takes focus for a cell**: its enabled widget, or the cell itself — the name cell, and
 * a cell whose button is disabled (which takes no focus of its own).
 */
export function focusTargetOf(cell: HTMLElement): HTMLElement {
  return cell.querySelector<HTMLElement>('button:not(:disabled)') ?? cell;
}

/** ⛔ Focus column `col` of `row` (a row element); `false` when the row has no such cell. */
export function focusColumn(row: Element, col: number): boolean {
  const cell = row.querySelector<HTMLElement>(`[role="gridcell"][aria-colindex="${col}"]`);
  if (cell === null) return false;
  focusTargetOf(cell).focus();
  return true;
}

/** ⛔ Focus `at` in `grid`; `false` when its row is not in the document (virtualised away). */
export function focusCell(grid: Element, at: GridCell): boolean {
  const row = grid.querySelector(`[role="row"][aria-rowindex="${at.row + 1}"]`);
  return row !== null && focusColumn(row, at.col);
}

/**
 * ⛔ **Enter on an action presses it** — once. ⚠ The browser's own Enter on a button is cancelled
 * and the click made here, so the press is one path in the shipped window and in a test alike; a
 * disabled button refuses it as a pointer press would.
 */
export function pressCell(cell: HTMLElement): void {
  const widget = cell.querySelector<HTMLButtonElement>('button');
  if (widget !== null && !widget.disabled) widget.click();
}

/**
 * ⛔⛔ **THE GRID'S KEYS, AS BOTH LISTS SHARE THEM** — on the grid, for the cell `at`
 * (`cellAt`) of a list `rowCount` long:
 *
 * - **Enter** presses an action (`pressCell`); on a name it is `onName`'s (a list plays it);
 * - **the walk's keys** (`gridStep`): a step along the row moves focus here, and a step to
 *   another row is `onRow`'s — what arriving MEANS (selecting, playing, bringing a virtualised
 *   row into the window) is each list's.
 *
 * ⚠ A key the grid takes is kept from the window (`stopPropagation` — CRA8: ↓ on the last row
 * moving the arrangement's clips); any other passes on untouched.
 */
export function gridKeyDown(
  event: KeyboardEvent<HTMLElement>,
  at: GridCell & { readonly cell: HTMLElement },
  rowCount: number,
  columnsOf: (row: number) => readonly number[],
  onName: () => void,
  onRow: (to: GridCell, grid: HTMLElement) => void,
): void {
  if (event.key === 'Enter') {
    event.preventDefault();
    event.stopPropagation();
    if (at.col === NAME_COL) onName();
    else pressCell(at.cell);
    return;
  }
  const to = gridStep(
    event.key,
    { ctrl: event.ctrlKey || event.metaKey },
    at,
    rowCount,
    columnsOf,
    pageIsRtl(),
  );
  if (to === null) return;
  event.preventDefault();
  event.stopPropagation();
  if (to.row !== at.row) onRow(to, event.currentTarget);
  else if (to.col !== at.col) focusCell(event.currentTarget, to);
}
