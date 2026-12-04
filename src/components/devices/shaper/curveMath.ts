/**
 * ⛔ **THE CURVE EDITOR'S ARITHMETIC** — TASK-654: where a point may go, a grid line, a cycle's
 * length, a tapped tempo. ⚠ No React, so each rule is tested alone (`curveMath.test.ts`).
 *
 * ⛔ **Never a second curve law.** What a segment LOOKS like between two points is the device's
 * own table (`shaper_curve_trace`); this file only moves points and keeps them a curve the device
 * will read — the rules of `Curve::from_points`: at least one point, at most `maxPoints`, every
 * number on the graph, time never running backwards, never three points at one time.
 */

import type { ShaperPoint } from '../../../bindings/ShaperPoint';
import type { ShaperSegment } from '../../../bindings/ShaperSegment';

/** ⛔ The grids the editor snaps to: lines across one cycle, straight and triplet. */
export const GRIDS = [2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64] as const;

/** ⛔ The nine segment shapes, in the editor's order — `curve::Segment::ALL`. */
export const SEGMENTS: readonly ShaperSegment[] = [
  'curve',
  'sCurve',
  'hold',
  'power',
  'stairs',
  'smoothStairs',
  'pulse',
  'wave',
  'halfSine',
];

/** ⛔ The bank's slots by their notes: C♯ to B (C puts the drawn curves back). */
export const SLOT_NOTES = ['C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B'] as const;

/** A number held to 0 → 1. */
export function unit(value: number): number {
  return Math.min(1, Math.max(0, value));
}

/** ⛔ `x` on the nearest of `grid` lines when snapping, else as it is — always on the graph. */
export function snapX(x: number, grid: number, snap: boolean): number {
  const held = unit(x);
  return snap && grid > 0 ? Math.round(held * grid) / grid : held;
}

/** ⛔ **Whether the device would read `points`** — `Curve::from_points`' rules. */
export function isSound(points: readonly ShaperPoint[], maxPoints: number): boolean {
  if (points.length === 0 || points.length > maxPoints) return false;
  const onGraph = (p: ShaperPoint) =>
    Number.isFinite(p.x) &&
    Number.isFinite(p.y) &&
    Number.isFinite(p.tension) &&
    p.x >= 0 &&
    p.x <= 1 &&
    p.y >= 0 &&
    p.y <= 1 &&
    p.tension >= -1 &&
    p.tension <= 1;
  if (!points.every(onGraph)) return false;
  for (let at = 1; at < points.length; at += 1) {
    if ((points[at]?.x ?? 0) < (points[at - 1]?.x ?? 0)) return false;
    if (at >= 2 && points[at]?.x === points[at - 2]?.x) return false;
  }
  return true;
}

/** ⚠ How close two times may come before they are one (a jump's two ends). */
const APART = 1e-4;

/**
 * ⛔ **Point `index` moved to (`x`, `y`)** — held between its neighbours in time (it may meet one
 * to make a jump, never a third at one time), and on the graph.
 */
export function movePoint(
  points: readonly ShaperPoint[],
  index: number,
  x: number,
  y: number,
): ShaperPoint[] {
  const out = points.slice();
  const held = out[index];
  if (held === undefined) return out;
  const before = out[index - 1];
  const after = out[index + 1];
  let low = before?.x ?? 0;
  let high = after?.x ?? 1;
  // ⚠ A neighbour already one end of a jump cannot take a third point at its time.
  if (before !== undefined && out[index - 2]?.x === before.x) low = before.x + APART;
  if (after !== undefined && out[index + 2]?.x === after.x) high = after.x - APART;
  const nextX = low <= high ? Math.min(high, Math.max(low, unit(x))) : held.x;
  out[index] = { ...held, x: nextX, y: unit(y) };
  return out;
}

/**
 * ⛔ **A new point at (`x`, `y`)**, in time order — its segment shaped like the one it splits.
 * `null` when the curve is full or a third point would land at one time.
 */
export function insertPoint(
  points: readonly ShaperPoint[],
  x: number,
  y: number,
  maxPoints: number,
): { points: ShaperPoint[]; index: number } | null {
  if (points.length >= maxPoints) return null;
  const at = unit(x);
  let index = points.findIndex((point) => point.x > at);
  if (index < 0) index = points.length;
  const next = points[index];
  const fresh: ShaperPoint = {
    x: at,
    y: unit(y),
    tension: next?.tension ?? 0,
    segment: next?.segment ?? 'curve',
  };
  const out = [...points.slice(0, index), fresh, ...points.slice(index)];
  return isSound(out, maxPoints) ? { points: out, index } : null;
}

/** ⛔ Point `index` taken away — `null` when it would leave fewer than two. */
export function removePoint(points: readonly ShaperPoint[], index: number): ShaperPoint[] | null {
  if (points.length <= 2 || index < 0 || index >= points.length) return null;
  return points.filter((_, at) => at !== index);
}

/** ⛔ The segment ending at point `index` reshaped. */
export function withSegment(
  points: readonly ShaperPoint[],
  index: number,
  segment: ShaperSegment,
): ShaperPoint[] {
  return points.map((point, at) => (at === index ? { ...point, segment } : point));
}

/** ⛔ The segment ending at point `index` bent (−1 → 1). */
export function withTension(
  points: readonly ShaperPoint[],
  index: number,
  tension: number,
): ShaperPoint[] {
  const held = Math.min(1, Math.max(-1, tension));
  return points.map((point, at) => (at === index ? { ...point, tension: held } : point));
}

/** ⛔ Whether a segment's shape reads its tension (a hold is a step whatever it is). */
export function bends(segment: ShaperSegment): boolean {
  return segment !== 'hold';
}

/**
 * ⛔ **A trace drawn as a path** across a box `width` × `height` — the levels evenly across the
 * cycle, the top of the box the curve's top. `''` for none.
 */
export function tracePath(levels: readonly number[], width: number, height: number): string {
  if (levels.length < 2) return '';
  const last = levels.length - 1;
  return levels
    .map((level, at) => {
      const x = (at / last) * width;
      const y = (1 - unit(level)) * height;
      return `${at === 0 ? 'M' : 'L'}${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(' ');
}

/** ⛔ The level a trace reads at `x` (0 → 1), or `null` with no trace. */
export function traceAt(levels: readonly number[] | null, x: number): number | null {
  if (levels === null || levels.length < 2) return null;
  const position = unit(x) * (levels.length - 1);
  const low = Math.floor(position);
  const high = Math.min(levels.length - 1, low + 1);
  const a = levels[low] ?? 0;
  const b = levels[high] ?? a;
  return a + (b - a) * (position - low);
}

/**
 * ⛔ **How long one cycle is, in quarter notes** — from the Sync choice's place in the device's
 * list (`controls::SYNCS`): Free, then each note value from 1/128 to 32 bars straight, dotted and
 * triplet, then Note. `null` for Free and Note, whose length is not the song's.
 */
export function cycleBeats(syncIndex: number, beatsPerBar = 4, beatUnit = 4): number | null {
  const index = Math.round(syncIndex);
  if (index < 1 || index > 39) return null;
  const value = Math.floor((index - 1) / 3);
  const feel = (index - 1) % 3;
  const bar = beatsPerBar * (4 / Math.max(1, beatUnit));
  // 1/128, 1/64, 1/32, 1/16, 1/8, 1/4, 1/2, then 1, 2, 4, 8, 16 and 32 bars.
  const base = value < 7 ? 4 / 2 ** (7 - value) : bar * 2 ** (value - 7);
  const dotted = feel === 1 ? 1.5 : 1;
  return base * (feel === 2 ? 2 / 3 : dotted);
}

/** ⚠ A tap more than this after the last starts a new count, ms. */
export const TAP_GAP_MS = 2_000;
/** How many of the latest taps are averaged. */
export const TAPS_KEPT = 5;

/** ⛔ The taps to keep after a tap at `now` — a long gap starts the count again. */
export function tapped(taps: readonly number[], now: number): number[] {
  const last = taps[taps.length - 1];
  const kept = last !== undefined && now - last <= TAP_GAP_MS ? [...taps, now] : [now];
  return kept.slice(-TAPS_KEPT);
}

/** ⛔ **The rate the taps make, Hz** — one cycle per tap — or `null` before the second tap. */
export function tapRate(taps: readonly number[]): number | null {
  if (taps.length < 2) return null;
  const first = taps[0] ?? 0;
  const last = taps[taps.length - 1] ?? first;
  const period = (last - first) / (taps.length - 1) / 1000;
  return period > 0 ? 1 / period : null;
}

/** A level as a whole percentage. */
export function percent(level: number): string {
  return `${Math.round(unit(level) * 100)}`;
}
