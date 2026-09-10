/**
 * ⛔ **The Cut's geometry** — TASK-061, FR-020, § F-09.
 *
 * *"Draw a stroke across the arrangement at any angle. It splits every clip it
 * crosses at the exact point of intersection, and the angle sets the crossfade
 * slope — a steep stroke is a hard cut, a shallow one is a long blend."*
 *
 * ⛔ **This module is the ONE place the stroke becomes a list of cuts.** The
 * front end is the only thing that knows the arrangement's zoom, scroll and row
 * layout, so the intersections are worked out here — and then the whole list
 * crosses the seam at once, because the whole stroke is one undo step.
 *
 * ⚠ **The angle→fade curve is Rust's**, mirrored here only so the live readout
 * can show what the release will do. The numbers are the same numbers, and
 * ⛔ **THE GEOMETRY IS THE PAGE'S, AND RUST CLAMPS IT.** The stroke is a
 * pointer path and this is the surface that knows where the pointer went, so
 * this is the one implementation of the angle, the crossing and the fade
 * length. ⚠ `wavelyne_project::cut` holds the same constants for its own
 * `supportable`, and `ops::cut` clamps what arrives here to `MAX_CROSSFADE_MS`
 * — because a `.wavelyne` and a page are both untrusted, and a duration that came
 * from nowhere must not become a two-hour fade.
 */

import type { ArrangementClip } from '../../../bindings/ArrangementClip';
import type { CutAt } from '../../../bindings/CutAt';

/** The steepest angle from vertical that still counts, in degrees. */
export const MAX_ANGLE = 80;

/** The longest crossfade a stroke can ask for, in milliseconds. */
export const MAX_CROSSFADE_MS = 2_000;

/** ⛔ How steep is a hard cut. ⚠ `cut::CURVE`, and the two must agree. */
export const CURVE = 1.5;

/** How near a lane's edge a crossing may be and still count, in lane fractions. */
export const EDGE_TOLERANCE = 0.02;

/**
 * The angle of a stroke from vertical, in degrees.
 *
 * ⚠ `atan2(dx, dy)`, deliberately: the angle is measured from VERTICAL, so the
 * vertical component goes second.
 */
export function angleOf(dx: number, dy: number): number {
  if (!Number.isFinite(dx) || !Number.isFinite(dy)) return 0;
  return Math.abs((Math.atan2(dx, Math.abs(dy)) * 180) / Math.PI);
}

/**
 * ⛔ **The crossfade a stroke of this angle asks for, in milliseconds.**
 *
 * ⚠ The exponent is what makes near-vertical strokes feel like hard cuts. A
 * linear mapping makes every slightly-tilted stroke produce an unwanted 200 ms
 * fade — § F-09 says so, and it is the whole feel of the gesture.
 */
export function crossfadeMs(fromVertical: number): number {
  if (!Number.isFinite(fromVertical)) return 0;
  const angle = Math.min(MAX_ANGLE, Math.max(0, Math.abs(fromVertical)));
  return Math.round((angle / MAX_ANGLE) ** CURVE * MAX_CROSSFADE_MS);
}

/** One row of the arrangement, as the stroke sees it. */
export interface Row {
  /** Which track. */
  readonly trackId: string;
  /** Where its top is, in pixels from the top of the canvas. */
  readonly top: number;
  /** How tall it is. */
  readonly height: number;
}

/** A stroke, in canvas pixels. */
export interface Stroke {
  readonly x0: number;
  readonly y0: number;
  readonly x1: number;
  readonly y1: number;
}

/**
 * ⛔ **Where a stroke crosses one row's middle**, in pixels, or `undefined`.
 *
 * ⛔ **A genuine crossing, not a touch.** § F-09: *"Never cut a clip the line
 * only touched at an endpoint — require a genuine crossing."* The tolerance is a
 * fraction of the row, which is the pixel tolerance the spec asks for expressed
 * in a unit that survives a zoom.
 */
export function crossingX(stroke: Stroke, row: Row): number | undefined {
  const middle = row.top + row.height / 2;
  const low = Math.min(stroke.y0, stroke.y1);
  const high = Math.max(stroke.y0, stroke.y1);
  const slack = row.height * EDGE_TOLERANCE;
  if (middle < low + slack || middle > high - slack) return undefined;

  const span = stroke.y1 - stroke.y0;
  // ⛔ **A horizontal stroke runs ALONG one row rather than across any.**
  // ⚠ The tolerance above covers this for an ordinary row; what is left is a
  // row of ZERO height — a collapsed track — where the slack is zero too. There
  // the division would be 0/0, and a `NaN` tick cuts every clip it is compared
  // against, because every comparison against `NaN` is false.
  if (Math.abs(span) < 1e-9) return undefined;
  return stroke.x0 + (stroke.x1 - stroke.x0) * ((middle - stroke.y0) / span);
}

/** What a stroke turns into. */
export interface CutPlan {
  /** Every clip it crossed, and where. */
  readonly cuts: CutAt[];
  /** The fade it asked for, in milliseconds — what the readout shows. */
  readonly crossfadeMs: number;
  /** ⚠ How many clips it crossed but had to skip. § F-09 reports the count. */
  readonly skipped: number;
}

/**
 * ⛔ **Turns one stroke into every cut it makes.**
 *
 * `xToTick` maps a canvas pixel to a tick. ⚠ The crossfade leaves in
 * MILLISECONDS: a tick is only a time once a tempo map says so, and the map is
 * on the far side of the seam.
 *
 * ⚠ `Shift` — `vertical` — is a pure split: the stroke keeps its start's x and
 * the fade is zero. § F-09.
 */
export function planCut(
  stroke: Stroke,
  rows: readonly Row[],
  clips: readonly ArrangementClip[],
  xToTick: (x: number) => number,
  vertical: boolean,
): CutPlan {
  // ⚠ **`Shift` is ONE rule, not two.** Constraining x to the start makes the
  // angle zero, and a zero angle is already a zero fade — a second `vertical ?
  // 0 :` here was a branch no test could reach, and removing it went green.
  const straight: Stroke = vertical ? { ...stroke, x1: stroke.x0 } : stroke;
  const ms = crossfadeMs(angleOf(straight.x1 - straight.x0, straight.y1 - straight.y0));

  const cuts: CutAt[] = [];
  let skipped = 0;
  for (const row of rows) {
    const x = crossingX(straight, row);
    if (x === undefined) continue;
    const tick = Math.round(xToTick(x));

    for (const clip of clips) {
      if (clip.trackId !== row.trackId) continue;
      if (tick <= clip.startTick || tick >= clip.startTick + clip.lengthTicks) continue;
      // ⚠ **Muted clips are skipped and COUNTED.** A producer whose stroke
      // crossed six clips and cut five deserves to know why.
      if (clip.muted) {
        skipped += 1;
        continue;
      }
      // ⚠ **Milliseconds, not ticks.** A tick is only a time once a tempo map
      // says so, and the map is on the far side of the seam — see `CutAt`.
      cuts.push({ clip: clip.id, tick, crossfadeMs: ms });
    }
  }
  return { cuts, crossfadeMs: ms, skipped };
}
