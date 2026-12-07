/**
 * ⛔⛔ **WHERE A DRAG OF FILES WOULD LAND ON THIS CANVAS** — TASK-049.
 *
 * ⚠ **Its own module because it is arithmetic, and arithmetic is testable.**
 * The same reason `layout.ts` exists: the canvas draws this and the drop acts on
 * it, and the two have to agree exactly or the files land somewhere other than
 * where the producer was shown. ⛔ A `getContext('2d')` in jsdom records
 * nothing, so anything asserted through the drawing would be asserting about a
 * stub.
 *
 * ⛔ **The window's corner is not the canvas's.** The drag arrives on the meter
 * snapshot in CSS pixels from the *window's* top-left — see `state/drop.ts` for
 * why it arrives there at all — and everything else on this surface is measured
 * from the canvas. The subtraction happens once, here.
 */

import { acceptsDrop, type DropCandidate } from '../../state/drop';

import { dropAt, tickToX, totalHeight, type Row } from './layout';

/** The rectangle the target is drawn in, in canvas pixels. */
export interface DropRect {
  readonly x: number;
  readonly top: number;
  readonly height: number;
  readonly refused: boolean;
}

/** Where a drag would land, and whether it may. */
export interface DropLanding {
  /** The track under the pointer, or `null` for the ground below the last. */
  readonly row: Row | null;
  /** The tick the files would start on, already snapped. */
  readonly tick: number;
  /** ⛔ Whether this lane refuses these files. */
  readonly refused: boolean;
  /** What the canvas draws. */
  readonly rect: DropRect;
}

/** Where the pointer is and what it carries. */
export interface DragAt {
  readonly x: number;
  readonly y: number;
  readonly files: readonly DropCandidate[];
}

/** The canvas's position and size, as `getBoundingClientRect` gives it. */
export interface CanvasBox {
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly height: number;
}

/**
 * ⛔ **How tall the phantom row below the last track is.**
 *
 * ⚠ **It mirrors `DEFAULT_TRACK_HEIGHT` in `wavelyne_project::track`**, because
 * that is the height the track a drop CREATES will actually have. A target drawn
 * at another height would be a promise the drop does not keep.
 */
export const NEW_TRACK_HEIGHT = 96;

/**
 * ⛔⛔ **THE ONE ANSWER BOTH THE DRAWING AND THE DROP USE.**
 *
 * Answers `null` when the pointer is outside this canvas — a drag over the
 * transport bar or the track headers is not a drop on the arrangement, and
 * drawing a target for it would invite one.
 */
export function dropLanding(
  drag: DragAt,
  rows: readonly Row[],
  box: CanvasBox,
  scrollTicks: number,
  scrollY: number,
  pixelsPerTick: number,
  snap: (tick: number) => number,
): DropLanding | null {
  const x = drag.x - box.left;
  const y = drag.y - box.top;
  if (x < 0 || y < 0 || x > box.width || y > box.height) return null;

  const { row, tick } = dropAt(rows, x, y, scrollTicks, scrollY, pixelsPerTick);
  const snapped = snap(tick);
  // ⚠ **`null` is not a refusal.** Empty ground makes a track of the file's own
  // kind, so only the file itself can refuse there.
  const refused = !acceptsDrop(drag.files, row?.track.kind ?? null);

  return {
    row,
    tick: snapped,
    refused,
    rect: {
      x: tickToX(snapped, scrollTicks, pixelsPerTick),
      // ⚠ **Below the last track, a phantom row.** A drop there makes a lane,
      // so the target has to be somewhere the producer can aim — drawing
      // nothing would leave the one gesture that creates a track as the only
      // one with no feedback at all.
      top: row === null ? totalHeight(rows) - scrollY : row.top - scrollY,
      height: row === null ? NEW_TRACK_HEIGHT : row.height,
      refused,
    },
  };
}
