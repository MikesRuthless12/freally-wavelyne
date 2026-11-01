/**
 * ⛔⛔ **VIRTUALISED ROWS — ONLY WHAT IS ON SCREEN IS IN THE DOCUMENT** —
 * TASK-382, § 8.13: *"all 1,648 instruments … in virtualised rows"*.
 *
 * ▶ A shelf is 248 or 350 cards and the Starred place can hold every one of
 * the 1,648; each card is a row, a ▶, a star, a PACK key and a rendered *Add*
 * key. Drawing all of them is thousands of elements laid out on every filter
 * keystroke, which is the stall MIDI Master's browser was virtualised against
 * (*"It must be virtualized and the numbers say why"*, its TASK-148). This
 * draws the rows inside the scroller's viewport and a few either side, and two
 * spacers that keep the scrollbar the length of the whole list.
 *
 * ⛔ **The scroller is the panel's, not a box of the list's own.** The explorer
 * already scrolls as one column (`.wavelyne-plugins-scroll`, EXP-03's *"one
 * scroller"* rule), so the window is worked out from where the list sits inside
 * that scroller — a second scrollbar inside the first is the two-pane layout
 * § 3 rules out.
 *
 * ⚠ **The row height is MEASURED, not declared.** A card wraps its name over
 * its keys at a width the rail decides, so a constant in this file would be a
 * second opinion the stylesheet contradicts the moment the rail is resized —
 * the drift MIDI Master's `FileTree` records. It is read from two rendered
 * rows (the gap between their tops, which carries the card's margin), and
 * until there are two it is [`FALLBACK_ROW_PX`].
 *
 * ⚠ **jsdom lays nothing out**: no scroller is found and every height is zero,
 * so the window is the first [`FALLBACK_VIEW_PX`] worth of rows. A test of a
 * three-row list sees all three; a test of 1,648 sees a screenful.
 */

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react';

/** ⚠ A card's height before one is measured — a name over its keys. */
export const FALLBACK_ROW_PX = 56;

/** ⚠ How tall the view is taken to be when nothing can be measured. */
export const FALLBACK_VIEW_PX = 720;

/** Rows drawn above and below the view, so a flick shows rows rather than gaps. */
export const OVERSCAN = 6;

/** ⛔ The window: which rows to draw, and how much space stands for the rest. */
export interface VirtualWindow {
  /** The first row of the view's window. */
  readonly from: number;
  /** One past the last row of the view's window. */
  readonly to: number;
  /**
   * ⛔ **The rows to draw, in order** — the window's, and the kept rows
   * wherever they are (see [`rowsDrawn`]) — each with the space standing for the
   * rows skipped just above it (0 inside the window).
   */
  readonly rows: readonly { readonly index: number; readonly space: number }[];
  /** The space standing for the rows above the first drawn. */
  readonly before: number;
  /** The space standing for the rows below the last drawn. */
  readonly after: number;
  /** ⛔ Scroll the panel just far enough that row `index` is in view. */
  readonly reveal: (index: number) => void;
}

/** ⚠ The nearest ancestor that scrolls vertically, or `null`. */
function scrollerOf(node: HTMLElement | null): HTMLElement | null {
  for (let at = node?.parentElement ?? null; at !== null; at = at.parentElement) {
    const { overflowY } = getComputedStyle(at);
    if (overflowY === 'auto' || overflowY === 'scroll') return at;
  }
  return null;
}

/** ⛔ The pure arithmetic, so it can be held to its numbers without a layout. */
export function windowOf(
  count: number,
  rowPx: number,
  viewTop: number,
  viewPx: number,
): { from: number; to: number } {
  const row = rowPx > 0 ? rowPx : FALLBACK_ROW_PX;
  const first = Math.floor(Math.max(0, viewTop) / row);
  const last = Math.ceil((Math.max(0, viewTop) + Math.max(0, viewPx)) / row);
  const from = Math.max(0, Math.min(count, first - OVERSCAN));
  const to = Math.max(from, Math.min(count, last + OVERSCAN));
  return { from, to };
}

/**
 * ⛔⛔ **THE ROWS DRAWN: THE WINDOW, AND THE ROWS KEPT OUTSIDE IT** — R5-3, M3's
 * closeout (2026-10-31).
 *
 * ▶ The walk's keys are heard on the focused row, and a row scrolled out of the
 * window left the document with focus in it: focus fell to the body, and the
 * next ↑/↓ reached the window's own shortcuts and moved the arrangement's
 * selected clips — CRA8 by a new road. ⚠ So `keep` (the selected row, and the
 * row holding focus) is drawn wherever the panel is scrolled, on its own with
 * the space for the rows between it and its neighbours drawn; each row comes
 * with how many rows `skipped` its space stands for, just above it.
 *
 * ⛔ **`keep` is a list** — the rest of R5-3, round two of the same review.
 * ▶ Only the selected row was kept, and a star, PACK or Add key holds focus
 * in a row that is NOT selected (pressing one selects nothing): scrolled out,
 * that row took focus to the body all the same.
 */
export function rowsDrawn(
  from: number,
  to: number,
  count: number,
  keep: number | readonly number[] = [],
): { index: number; skipped: number }[] {
  const kept = (typeof keep === 'number' ? [keep] : keep).filter(
    (index) =>
      Number.isInteger(index) && index >= 0 && index < count && (index < from || index >= to),
  );
  const indices: number[] = [];
  for (let index = from; index < to; index += 1) indices.push(index);
  if (kept.length > 0) {
    indices.push(...new Set(kept));
    indices.sort((a, b) => a - b);
  }
  return indices.map((index, at) => ({
    index,
    skipped: at === 0 ? 0 : index - (indices[at - 1] ?? index) - 1,
  }));
}

/**
 * ⛔ **The rows of `list` worth drawing**, out of `count`.
 *
 * ⚠ `list` is the element the rows (and the spacers) are children of; every
 * option row inside it must carry `data-virtual-row` set to its index, which is
 * how the height is measured without a ref per row — from two rows next to
 * each other in the list, never across the kept row's space.
 *
 * ⛔ `keep` is the rows drawn wherever the view is — the selected one and the
 * one holding focus, so focus is never in a row that leaves the document
 * (R5-3, see [`rowsDrawn`]).
 *
 * ⛔⛔ **`where` NAMES THE LIST BEING SHOWN, AND THE SCROLLER IS FOUND AGAIN
 * WHEN IT CHANGES.** The hook lives as long as the browser, and the list only
 * while a place is open: found once at mount — on the home screen, where there
 * is no list — the scroller was never found at all, the window stayed at its
 * first screenful and scrolling down showed the spacer and no rows. ⚠ Found by
 * reading, before the first run in the window.
 */
export function useVirtualRows(
  list: RefObject<HTMLElement | null>,
  count: number,
  where: string,
  keep: number | readonly number[] = [],
): VirtualWindow {
  const [view, setView] = useState({ top: 0, height: FALLBACK_VIEW_PX });
  const [rowPx, setRowPx] = useState(FALLBACK_ROW_PX);
  const scroller = useRef<HTMLElement | null>(null);

  /** Where the view is, in the list's own coordinates. */
  const measureView = useCallback(() => {
    const own = list.current;
    const host = scroller.current;
    if (own === null || host === null) return;
    const height = host.clientHeight;
    if (height <= 0) return;
    const top = host.getBoundingClientRect().top - own.getBoundingClientRect().top;
    setView((was) => (was.top === top && was.height === height ? was : { top, height }));
  }, [list]);

  // ⚠ A list that has rows is a list that is drawn; one with none may not be.
  const drawn = count > 0;
  useEffect(() => {
    const host = scrollerOf(list.current);
    scroller.current = host;
    if (host === null || !drawn) return;
    measureView();
    host.addEventListener('scroll', measureView, { passive: true });
    window.addEventListener('resize', measureView);
    const resized = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(measureView);
    resized?.observe(host);
    return () => {
      host.removeEventListener('scroll', measureView);
      window.removeEventListener('resize', measureView);
      resized?.disconnect();
    };
  }, [list, measureView, where, drawn]);

  const { from, to } = windowOf(count, rowPx, view.top, view.height);

  // ⚠ Whenever the rows drawn change: they may be a new pair to measure, and
  // the list may have moved inside the scroller (a filter line appearing above
  // it). Both setters settle — an unchanged value is handed back as it was.
  useLayoutEffect(() => {
    const rows = [...(list.current?.querySelectorAll<HTMLElement>('[data-virtual-row]') ?? [])];
    // ⚠ Two rows next to each other in the list — never the kept row and the
    // window across the space between them (R5-3).
    const at = rows.findIndex(
      (row, index) =>
        Number(rows[index + 1]?.dataset.virtualRow) === Number(row.dataset.virtualRow) + 1,
    );
    const first = rows[at];
    const second = rows[at + 1];
    if (at >= 0 && first !== undefined && second !== undefined) {
      const gap = second.offsetTop - first.offsetTop;
      if (gap > 0) setRowPx((was) => (Math.abs(was - gap) < 0.5 ? was : gap));
    }
    measureView();
  }, [list, measureView, from, to, count]);

  const reveal = useCallback(
    (index: number) => {
      const own = list.current;
      const host = scroller.current;
      if (own === null || host === null) return;
      const listTop = own.getBoundingClientRect().top - host.getBoundingClientRect().top;
      const rowTop = host.scrollTop + listTop + index * rowPx;
      if (rowTop < host.scrollTop) host.scrollTop = rowTop;
      else if (rowTop + rowPx > host.scrollTop + host.clientHeight) {
        host.scrollTop = rowTop + rowPx - host.clientHeight;
      }
    },
    [list, rowPx],
  );

  const drawnRows = rowsDrawn(from, to, count, keep);
  const top = drawnRows[0];
  const bottom = drawnRows.at(-1);
  return {
    from,
    to,
    rows: drawnRows.map(({ index, skipped }) => ({ index, space: skipped * rowPx })),
    before: (top === undefined ? from : top.index - top.skipped) * rowPx,
    after: Math.max(0, count - (bottom === undefined ? to : bottom.index + 1)) * rowPx,
    reveal,
  };
}
