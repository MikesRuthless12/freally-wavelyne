/**
 * ⛔ **Wavelyne EQ's display, in its own units** — TASK-635: the box the face draws in, the
 * curve's fixed reach, and a sketch turned into the curve `eq_sketch` fits. ⚠ Apart from the face
 * so each is tested alone.
 */

import { dbAt, hzAt } from './live';

/** The bands. */
export const EQ_BANDS = 24;
/** The display's box. */
export const W = 640;
export const H = 220;
/** ⛔ The curve's reach, dB — fixed, never fitted to the curve (`DeviceCurve`'s rule). */
export const RANGE = 24;

/** A drawn sketch — the pointer's path — as rising `[hz, dB]`, padded flat to both ends. */
export function sketchCurve(drawn: readonly { x: number; y: number }[]): [number, number][] {
  const sorted = [...drawn].sort((a, b) => a.x - b.x);
  const points: [number, number][] = [];
  for (const point of sorted) {
    const hz = hzAt(point.x, W);
    const db = dbAt(point.y, RANGE, -RANGE, H);
    const last = points[points.length - 1];
    if (last !== undefined && hz <= last[0] * 1.0001) continue;
    points.push([hz, db]);
  }
  if (points.length < 2) return [];
  // ⚠ Outside what was drawn the curve is flat, so the fit leaves the rest of the range alone.
  const first = points[0];
  const last = points[points.length - 1];
  if (first !== undefined && first[0] > 21) points.unshift([20, 0], [first[0] / 1.25, 0]);
  if (last !== undefined && last[0] < 19_000) points.push([last[0] * 1.25, 0], [20_000, 0]);
  return points;
}
