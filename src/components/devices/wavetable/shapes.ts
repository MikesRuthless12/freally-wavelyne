/**
 * ⛔ **A drawn shape's points, edited as data** (TASK-674): an LFO's cycle, a tracker's curve, a
 * warp slot's Curve Map — points along `t` (`0 ..= 1`) with a value `y` (`-1 ..= 1`), each bending
 * the segment after it by its `curve` or holding it (`step`). The engine reads them through
 * `Shape::new`, which wants two to sixty-four points, the first at `t = 0`, none before the one
 * ahead of it — every edit here keeps that. ⚠ No React here: `shapes.test.ts` reads it directly.
 */

import type { ShapePointView } from '../../../bindings/ShapePointView';

/** The most points a shape holds (`MAX_POINTS`). */
export const MOST_POINTS = 64;

/** A place on a pad: along it and up it, each in the shape's own range. */
export interface Place {
  readonly t: number;
  readonly y: number;
}

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));

/** ⛔ The points in order along `t`, the first pinned to the start. */
export function ordered(points: readonly ShapePointView[]): ShapePointView[] {
  const out = [...points].sort((a, b) => a.t - b.t);
  if (out[0] !== undefined) out[0] = { ...out[0], t: 0 };
  return out;
}

/** The point nearest `place` within `reach` (a share of the pad), or -1. */
export function nearest(points: readonly ShapePointView[], place: Place, reach = 0.04): number {
  let best = -1;
  let distance = reach;
  points.forEach((point, index) => {
    const d = Math.hypot(point.t - place.t, (point.y - place.y) / 2);
    if (d < distance) {
      distance = d;
      best = index;
    }
  });
  return best;
}

/** ⛔ A point added at `place` (a shape already full is left as it is); and where it landed. */
export function added(
  points: readonly ShapePointView[],
  place: Place,
): { readonly points: ShapePointView[]; readonly at: number } {
  if (points.length >= MOST_POINTS) return { points: [...points], at: -1 };
  const point: ShapePointView = {
    t: clamp(place.t, 0, 1),
    y: clamp(place.y, -1, 1),
    curve: 0,
    step: false,
  };
  const next = ordered([...points, point]);
  // ⚠ A point that sorted to the very start is the pinned copy there.
  return { points: next, at: Math.max(0, next.indexOf(point)) };
}

/**
 * ⛔ Point `index` moved to `place` — kept between its neighbours along `t` (so the order never
 * changes under the hand), the first never leaving the start.
 */
export function moved(
  points: readonly ShapePointView[],
  index: number,
  place: Place,
): ShapePointView[] {
  return points.map((point, at) => {
    if (at !== index) return point;
    const before = points[at - 1]?.t ?? 0;
    const after = points[at + 1]?.t ?? 1;
    return {
      ...point,
      t: at === 0 ? 0 : clamp(place.t, before, after),
      y: clamp(place.y, -1, 1),
    };
  });
}

/** ⛔ Point `index` taken off — never the first, never below two. */
export function removed(points: readonly ShapePointView[], index: number): ShapePointView[] {
  if (index <= 0 || index >= points.length || points.length <= 2) return [...points];
  return points.filter((_, at) => at !== index);
}

/** ⛔ Point `index` changed by `change` (its curve, its step, a typed place), kept in range. */
export function changed(
  points: readonly ShapePointView[],
  index: number,
  change: Partial<ShapePointView>,
): ShapePointView[] {
  const next = points.map((point, at) =>
    at === index
      ? {
          t: at === 0 ? 0 : clamp(change.t ?? point.t, 0, 1),
          y: clamp(change.y ?? point.y, -1, 1),
          curve: clamp(change.curve ?? point.curve, -1, 1),
          step: change.step ?? point.step,
        }
      : point,
  );
  return ordered(next);
}

/** ⛔ The straight line a shape starts from before anything is drawn: `from` to `to`. */
export function line(from: number, to: number): ShapePointView[] {
  return [
    { t: 0, y: from, curve: 0, step: false },
    { t: 1, y: to, curve: 0, step: false },
  ];
}
