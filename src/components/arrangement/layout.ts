/**
 * Where things are on the arrangement canvas.
 *
 * ⛔ **Pure functions over plain numbers, deliberately.** Every one of these is
 * called dozens of times per frame by the canvas and by the hit-testing that
 * answers a pointer — and both have to agree exactly, or a clip is drawn one
 * place and grabbed from another. Sharing the arithmetic is what makes that
 * agreement structural rather than remembered.
 *
 * ⚠ It is also what makes the layout testable without a canvas at all: a
 * `getContext('2d')` in jsdom is a stub that records nothing, so anything
 * asserted through it would be asserting about the stub.
 */

import { snapWithin } from '../../lib/bars';
import type { Grid } from '../../state/arrangement';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementTrack } from '../../bindings/ArrangementTrack';

/** One track's row on the canvas. */
export interface Row {
  readonly track: ArrangementTrack;
  /** Its top edge, in canvas pixels, before scrolling. */
  readonly top: number;
  /** How tall it is. */
  readonly height: number;
  /**
   * ⛔ **Where it is in the WHOLE track list, not in the visible slice.**
   *
   * The canvas is virtualised — `rowsIn` hands `draw` only the rows on screen —
   * so anything that alternates on the array index alternates on what is
   * scrolled to. The banding inverted every time the first visible row changed
   * parity, which is exactly the row-following the bands exist for.
   */
  readonly index: number;
}

/**
 * The smallest a track may draw.
 *
 * ⚠ A row shorter than this cannot show a clip name or be grabbed by its
 * bottom edge, so a height dragged below it is a track a producer cannot get
 * back without the menu.
 *
 * ⚠ **Mirrors `--track-height-min` in `tokens.css`.** The canvas lays out its
 * own rows and a canvas cannot read a custom property — see `draw.ts`. The
 * mirror is safe by construction rather than by discipline: the model clamps
 * the height it stores, so a drift here changes how tall a row *draws* and
 * cannot change what is in the file.
 */
export const MIN_TRACK_HEIGHT = 28;

/** The tallest a track may draw. ⚠ Mirrors `--track-height-max`. */
export const MAX_TRACK_HEIGHT = 320;

/**
 * A track's drawn height, inside the bounds.
 *
 * ⛔ **One clamp, because two surfaces draw the same row.** `rowsOf` sizes the
 * canvas row and `TrackHeader` sizes the DOM element beside it; if those two
 * ever disagree the header and the waveform it labels are at different heights,
 * and every row below them is out by the difference.
 */
export function clampTrackHeight(height: number): number {
  return Math.min(MAX_TRACK_HEIGHT, Math.max(MIN_TRACK_HEIGHT, height));
}

/** Every track's row, top to bottom. */
export function rowsOf(tracks: readonly ArrangementTrack[]): Row[] {
  const rows: Row[] = [];
  let top = 0;
  for (const [index, track] of tracks.entries()) {
    const height = clampTrackHeight(track.height);
    rows.push({ track, top, height, index });
    top += height;
  }
  return rows;
}

/** How tall the whole track list is. */
export function totalHeight(rows: readonly Row[]): number {
  const last = rows[rows.length - 1];
  return last === undefined ? 0 : last.top + last.height;
}

/** Which rows are inside a vertical window. ⚠ The virtualised read. */
export function rowsIn(rows: readonly Row[], scrollY: number, height: number): Row[] {
  return rows.filter((row) => row.top + row.height > scrollY && row.top < scrollY + height);
}

/**
 * ⛔ **Where the track list has to be for `row` to be on screen** — the least
 * move that shows it whole, or its top when it is taller than the viewport;
 * `scrollY` itself when it already shows. M3's closeout: a header control
 * reached from the keyboard.
 */
export function revealing(row: Row, scrollY: number, viewport: number): number {
  if (row.top < scrollY || row.height >= viewport) return row.top;
  const bottom = row.top + row.height;
  return bottom > scrollY + viewport ? bottom - viewport : scrollY;
}

/** The row a canvas `y` falls in, or `null` above and below the list. */
export function rowAt(rows: readonly Row[], y: number, scrollY: number): Row | null {
  const at = y + scrollY;
  return rows.find((row) => at >= row.top && at < row.top + row.height) ?? null;
}

/** Where a tick sits, in canvas pixels. */
export function tickToX(tick: number, scrollTicks: number, pixelsPerTick: number): number {
  return (tick - scrollTicks) * pixelsPerTick;
}

/** Which tick a canvas `x` is over. */
export function xToTick(x: number, scrollTicks: number, pixelsPerTick: number): number {
  return scrollTicks + x / Math.max(pixelsPerTick, Number.EPSILON);
}

/**
 * ⛔⛔ **WHERE A DRAG OF FILES WOULD LAND** — TASK-049.
 *
 * ⚠ **`row` is `null` below the last track**, which is not a refusal: the
 * roadmap's rule is that empty ground *does* create a track of the file's own
 * kind, named after it. It is a refusal only for a file Wavelyne cannot read — see
 * `state/drop.ts`'s `acceptsDrop`.
 *
 * ⚠ The tick is **unsnapped**; the caller snaps it with the grid it is drawing,
 * because the snap depends on the zoom and this file has no opinion about that.
 */
export function dropAt(
  rows: readonly Row[],
  x: number,
  y: number,
  scrollTicks: number,
  scrollY: number,
  pixelsPerTick: number,
): { readonly row: Row | null; readonly tick: number } {
  return {
    row: rowAt(rows, y, scrollY),
    // ⚠ Never before the start of the song. A drag entering from the left
    // reports a position outside the window, which is a negative tick.
    tick: Math.max(0, xToTick(x, scrollTicks, pixelsPerTick)),
  };
}

/** What a pointer is over. */
export type HitKind = 'body' | 'trim-start' | 'trim-end' | 'fade-in' | 'fade-out';

export interface Hit {
  readonly clip: ArrangementClip;
  readonly kind: HitKind;
  readonly row: Row;
}

/**
 * How close to an edge counts as grabbing it, in pixels.
 *
 * ⚠ **Six, and it is a compromise that was measured rather than guessed.**
 * Wider and a short clip is *all* edge, so it can never be moved; narrower and
 * a trim needs a steadier hand than a producer has at two in the morning. Below
 * a clip of about 3 × this the edges are given up entirely — see [[hitTest]].
 */
export const EDGE_GRAB = 6;

/** How big the fade handles in the top corners are. */
export const FADE_GRAB = 10;

/**
 * ⛔ **What the pointer is over** — and the same arithmetic the drawing uses.
 *
 * ⚠ **Later clips win.** They are drawn in tick order, so the one on top is the
 * one that started last, and grabbing the one you can see is the only
 * defensible answer for two clips that overlap.
 */
export function hitTest(
  clips: readonly ArrangementClip[],
  rows: readonly Row[],
  x: number,
  y: number,
  scrollTicks: number,
  scrollY: number,
  pixelsPerTick: number,
): Hit | null {
  const row = rowAt(rows, y, scrollY);
  if (row === null) return null;
  const local = y + scrollY - row.top;

  let found: Hit | null = null;
  for (const clip of clips) {
    if (clip.trackId !== row.track.id) continue;
    const left = tickToX(clip.startTick, scrollTicks, pixelsPerTick);
    const right = tickToX(clip.startTick + clip.lengthTicks, scrollTicks, pixelsPerTick);
    if (x < left || x >= right) continue;

    const width = right - left;
    // ⚠ A clip too narrow to have three zones is all body: an edge grab that
    // covers the whole clip means the clip can never be moved.
    const edges = width >= EDGE_GRAB * 3;
    let kind: HitKind = 'body';
    if (edges && local < FADE_GRAB && x - left < FADE_GRAB) kind = 'fade-in';
    else if (edges && local < FADE_GRAB && right - x < FADE_GRAB) kind = 'fade-out';
    else if (edges && x - left <= EDGE_GRAB) kind = 'trim-start';
    else if (edges && right - x <= EDGE_GRAB) kind = 'trim-end';
    found = { clip, kind, row };
  }
  return found;
}

/** Which clips a marquee covers. */
export function clipsInMarquee(
  clips: readonly ArrangementClip[],
  rows: readonly Row[],
  box: { x0: number; y0: number; x1: number; y1: number },
  scrollTicks: number,
  scrollY: number,
  pixelsPerTick: number,
): string[] {
  const left = Math.min(box.x0, box.x1);
  const right = Math.max(box.x0, box.x1);
  const top = Math.min(box.y0, box.y1) + scrollY;
  const bottom = Math.max(box.y0, box.y1) + scrollY;

  const covered = new Set(
    rows.filter((row) => row.top + row.height > top && row.top < bottom).map((row) => row.track.id),
  );
  return clips
    .filter((clip) => {
      if (!covered.has(clip.trackId)) return false;
      const x0 = tickToX(clip.startTick, scrollTicks, pixelsPerTick);
      const x1 = tickToX(clip.startTick + clip.lengthTicks, scrollTicks, pixelsPerTick);
      // ⚠ Any overlap, not containment. A marquee that only took clips it
      // fully enclosed would refuse to select the long one a producer drew the
      // box across, which is the one they were aiming at.
      return x1 > left && x0 < right;
    })
    .map((clip) => clip.id);
}

/**
 * ⛔ **Where a drag lands, snapped.**
 *
 * ⚠ **The snap is applied to the RESULT, not to the delta**, and that is the
 * whole reason this is a function rather than two lines inside a handler.
 * Snapping the delta leaves a clip that started off-grid still off-grid, one
 * grid division further along — which is what "snap does nothing" means when a
 * producer reports it.
 *
 * ⚠ **The preview and the commit both call this.** A preview computed one way
 * and a commit computed another is how a clip lands a tick from where it was
 * dropped, which is the bug producers describe as "it snaps somewhere else".
 * One function is what makes them agree structurally rather than by discipline.
 */
export function landedTick(
  anchor: number,
  fromTick: number,
  nowTick: number,
  /**
   * ⛔ **The grid AND the tick it is counted from**, as one value.
   *
   * ⚠ Required, and taken whole. An optional `gridFrom = 0` would default to
   * counting bar lines from tick zero — which is the bug `gridAt` exists to fix
   * — so a caller that forgot it would get 4/4-from-the-top snapping and no
   * warning at all. Whole, it cannot be half-passed either.
   */
  grid: Grid,
): number {
  const raw = anchor + (nowTick - fromTick);
  // ⚠ Never before the start of the timeline. A clip at a negative tick is
  // one the model refuses, and a drag that silently did nothing would be worse
  // than one that stops at the edge.
  return Math.max(0, snapWithin(raw, grid.grid, grid.from));
}

/**
 * ⚠ **A fraction as a whole percent, held to `0 … 100`** — what the progress
 * bars under the arrangement draw. An engine figure a hair past either end is
 * still a bar, not an overflowing one.
 */
export function percentOf(fraction: number): number {
  return Math.round(Math.min(Math.max(fraction, 0), 1) * 100);
}

/**
 * The colours a track or a clip may be given.
 *
 * ⚠ **A fixed palette rather than a free picker**, and `tokens.css` says why:
 * every one of these is checked for contrast in both themes, so a recoloured
 * project is still readable on somebody else's display. A free picker is how a
 * producer chooses a colour that is invisible in the light theme. ⛔ One list
 * for the track header's swatches and the clip menu's (TASK-437S).
 */
export const CLIP_COLOURS = [
  0x00c8_5a5a, 0x00c8_9b5a, 0x00c8_c85a, 0x005a_c86e, 0x005a_9bc8, 0x008b_5ac8, 0x00c8_5a9b,
  0x0078_8296,
] as const;

/**
 * ⛔ **The metres a producer can choose from** — a short list rather than two
 * number fields: the model refuses a denominator that is not a power of two,
 * so a free field would be one whose job was to say no. ⚠ A project's own
 * metre that is not on it is added, never silently redrawn as one that is.
 * ⛔ One list for the toolbar's song metre and the ruler's mid-song changes.
 */
export const STOCK_METRES: readonly string[] = [
  '4/4',
  '3/4',
  '2/4',
  '6/8',
  '9/8',
  '12/8',
  '5/4',
  '7/8',
  '5/8',
  '2/2',
  '3/8',
  '7/4',
];

/** A colour as `#rrggbb`, from the `0x00RRGGBB` the project stores. */
export function hexOf(color: number): string {
  return `#${(color & 0xff_ff_ff).toString(16).padStart(6, '0')}`;
}

/**
 * Where a fade-in handle lands after a drag.
 *
 * ⛔ **Clamped against the room the fade-OUT leaves, not against the whole
 * clip** — owner's requirement, 2026-08-26: *"ensure that both ends never go
 * past one another when you are trying to fade in and out at the same time."*
 * Each handle used to clamp to `[0, lengthTicks]` on its own, so a clip with a
 * long fade-out would happily let the fade-in be dragged straight through it:
 * two curves crossing, over a stretch of audio that is being faded in and out
 * at once.
 *
 * ⚠ Exported so the commit and the preview cannot disagree — see
 * `onPointerUp`.
 */
export function fadeInAfter(clip: ArrangementClip, delta: number): number {
  const room = Math.max(0, clip.lengthTicks - clip.fadeOutTicks);
  return Math.max(0, Math.min(room, clip.fadeInTicks + delta));
}

/** Where a fade-out handle lands after a drag. ⚠ The mirror of {@link fadeInAfter}. */
export function fadeOutAfter(clip: ArrangementClip, delta: number): number {
  const room = Math.max(0, clip.lengthTicks - clip.fadeInTicks);
  return Math.max(0, Math.min(room, clip.fadeOutTicks - delta));
}
