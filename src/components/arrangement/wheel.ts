/**
 * ⛔⛔ **WHAT ONE NOTCH DOES TO THE ARRANGEMENT — ONE ANSWER, TWO SURFACES.**
 *
 * ▶ M3's closeout (2026-10-31). The timeline was the only place the wheel moved
 * the tracks; the header column beside it now does too, and a second copy of
 * this arithmetic would be a second answer to how far a notch goes — the two
 * columns drifting apart by a step a notch is exactly how a header ends up
 * beside the wrong track's clips. Both call this, with their own `x` and height.
 *
 * ⚠ It does not `preventDefault`: each surface does, first, because a wheel the
 * arrangement takes is never the page's — see `lib/useWheel.ts`.
 */

import { scrollTicksBy, scrollTracksBy, zoomAt } from '../../state/arrangement';

import { totalHeight, type Row } from './layout';

/**
 * How many CSS pixels one line of wheel travel is worth.
 *
 * ⛔ **`deltaMode` is not always pixels.** Chromium and WebView2 report
 * `DOM_DELTA_PIXEL`; Firefox reports `DOM_DELTA_LINE` for a notched wheel, where
 * a `deltaY` of `3` means three lines and not three pixels. Treating that as
 * pixels makes the whole surface scroll by almost nothing.
 */
export const PIXELS_PER_LINE = 16;

/**
 * How much one zoom notch multiplies by. ⚠ Proportional, so it is logarithmic.
 * ⛔ One step for the canvas's Ctrl+wheel and the zoom bar's wheel (488.6).
 */
export const ZOOM_STEP = 1.18;

/** Where a wheel landed, in the terms the arithmetic needs. */
export interface WheelPlace {
  /** How far across the timeline the pointer is, in canvas pixels — the zoom's anchor. */
  readonly x: number;
  /** How tall the tracks' viewport is: a page, and what the last track may scroll to. */
  readonly height: number;
  readonly rows: readonly Row[];
  readonly pixelsPerTick: number;
}

/**
 * ⛔ `Ctrl` zooms about `x`; sideways travel (a trackpad's `deltaX`, or
 * WebView2's `Shift`+wheel) moves along the timeline; a plain wheel moves the
 * tracks, never past the last one.
 */
export function wheelTheArrangement(event: WheelEvent, at: WheelPlace): void {
  if (event.ctrlKey || event.metaKey) {
    zoomAt(event.deltaY < 0 ? ZOOM_STEP : 1 / ZOOM_STEP, at.x);
    return;
  }

  const scale =
    event.deltaMode === 1 ? PIXELS_PER_LINE : event.deltaMode === 2 ? Math.max(1, at.height) : 1;
  const sideways = event.deltaX !== 0 ? event.deltaX : event.shiftKey ? event.deltaY : 0;

  if (sideways !== 0) {
    scrollTicksBy((sideways * scale) / at.pixelsPerTick);
    return;
  }
  // ⚠ `Shift` held with no travel at all is not a scroll of the tracks: the
  // producer asked for sideways and there was nothing to give them.
  if (event.shiftKey) return;
  scrollTracksBy(event.deltaY * scale, Math.max(0, totalHeight(at.rows) - at.height));
}
