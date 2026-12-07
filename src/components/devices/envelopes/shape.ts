/**
 * ⛔⛔ **AN ENVELOPE SHAPE'S ARITHMETIC, WITH NO REACT IN IT** — TASK-378, stage 2.
 *
 * ▶ Freally Handscore's `src/lib/envelope.ts`, merged: a segment's bend (the
 * runtime's `wavelyne_dsp::contour`, the same curves), where each point sits
 * in time, the curve as the editor draws it, and the edits — a point moved,
 * added or taken away, a segment bent, a held point or a loop chosen — each
 * kept within the bounds the backend holds a drawn shape to (`Shape::is_sound`).
 *
 * ⚠ **Times are milliseconds, always**, as the shape crosses the seam. A
 * tempo-locked envelope reads them at 120 BPM, so the editor SHOWS them as
 * beats (`ms / 500`) and turns a typed beat back into milliseconds — the shape
 * itself never changes unit. Handscore's own starting shapes and its bypassed
 * envelope are not here: in Wavelyne they are the `Shape` control's choices,
 * built by the backend.
 */

import type { ShapePoint } from '../../../bindings/ShapePoint';
import type { ShapeView } from '../../../bindings/ShapeView';

export type Bend = ShapePoint['bend'];
export type LoopMode = ShapeView['loopMode'];

/** DAHDSR's corners, and the free points a shape may add (`wavelyne_dsp::contour`). */
export const CORNERS = 5;
export const FREE_POINTS = 16;
/** ⛔ The most points a shape may have: the backend refuses one more. */
export const MAX_POINTS = CORNERS + FREE_POINTS;
/** ⛔ The longest a segment may be, in milliseconds. */
export const MAX_MS = 60_000;
/** ⛔ A beat at 120 BPM — what a tempo-locked envelope reads a millisecond as. */
export const MS_PER_BEAT = 500;

/** The four envelopes, in the instrument's order — `device_draw_envelope`'s `envelope`. */
export const ENVELOPES = ['amp', 'filter', 'pitch', 'pan'] as const;
export type EnvelopeKind = (typeof ENVELOPES)[number];

/** The bends, in the editor's order. */
export const BENDS: readonly Bend[] = ['tension', 'sCurve', 'step'];
/** The loop modes, in the editor's order. */
export const LOOPS: readonly LoopMode[] = ['off', 'forward', 'pingPong'];

/** `value` held to `lo..hi`; a number that is not one is `lo`. */
export function clampTo(value: number, lo: number, hi: number): number {
  return Number.isFinite(value) ? Math.min(hi, Math.max(lo, value)) : lo;
}

/** A time as the editor shows it: beats when tempo-locked, else milliseconds. */
export function shownTime(ms: number, sync: boolean): number {
  return sync ? ms / MS_PER_BEAT : ms;
}

/** And back: a shown time, as the milliseconds the shape keeps. */
export function timeFromShown(value: number, sync: boolean): number {
  return sync ? value * MS_PER_BEAT : value;
}

/** How far along a segment `x` (0 to 1) is, bent as `p` says — the runtime's `bent`. */
export function bent(p: Pick<ShapePoint, 'tension' | 'bend'>, x: number): number {
  const at = clampTo(x, 0, 1);
  const tension = clampTo(p.tension, -1, 1);
  switch (p.bend) {
    case 'step':
      return at >= 1 ? 1 : 0;
    case 'sCurve': {
      const s = at * at * (3 - 2 * at);
      return at + (s - at) * ((tension + 1) / 2);
    }
    default: {
      const c = 16 ** tension;
      return at / (at + c * (1 - at));
    }
  }
}

/** Each point's moment, in milliseconds from the shape's start. */
export function moments(shape: ShapeView): number[] {
  let at = 0;
  return shape.points.map((p) => (at += p.time));
}

/** The shape's whole length, in milliseconds. */
export function length(shape: ShapeView): number {
  return shape.points.reduce((sum, p) => sum + p.time, 0);
}

/**
 * The shape's value `t` milliseconds into it, run straight through (no loop,
 * no key let go): the curve as the editor draws it.
 */
export function valueAt(shape: ShapeView, t: number): number {
  let from = shape.start;
  let at = 0;
  for (const p of shape.points) {
    if (t < at + p.time) return from + (p.level - from) * bent(p, (t - at) / p.time);
    at += p.time;
    from = p.level;
  }
  return from;
}

/** The curve drawn as `[t, value]` pairs, `steps` a segment. */
export function outline(shape: ShapeView, steps = 24): [number, number][] {
  const out: [number, number][] = [[0, shape.start]];
  let from = shape.start;
  let at = 0;
  for (const p of shape.points) {
    const n = p.bend === 'step' || p.time === 0 ? 1 : steps;
    for (let i = 1; i <= n; i += 1) {
      const x = i / n;
      out.push([at + p.time * x, from + (p.level - from) * bent(p, x)]);
    }
    if (p.bend === 'step' && p.time > 0) out.splice(out.length - 1, 0, [at + p.time, from]);
    at += p.time;
    from = p.level;
  }
  return out;
}

/** A shape with point `i` at `time` (its segment's length, ms) and `level`, each held to bounds. */
export function movePoint(shape: ShapeView, i: number, time: number, level: number): ShapeView {
  return withPoint(shape, i, { time, level });
}

/** A shape with point `i` changed by `patch`, every number held to bounds. */
export function withPoint(shape: ShapeView, i: number, patch: Partial<ShapePoint>): ShapeView {
  const points = shape.points.map((p, j) => (j === i ? pointInBounds({ ...p, ...patch }) : p));
  return { ...shape, points };
}

/** A shape with segment `i` (the one to point `i`) bent to `tension`. */
export function bendSegment(shape: ShapeView, i: number, tension: number): ShapeView {
  return withPoint(shape, i, { tension });
}

/** The index a later point shifts to when one is added before it (`at`) or taken (−). */
const shift = (index: number | null, at: number, by: 1 | -1): number | null =>
  index === null ? null : index >= at ? Math.max(0, index + by) : index;

/**
 * A point added `t` milliseconds into the shape at `level`, splitting the
 * segment it lands in (the points after it stay where they were; one past the
 * end no longer than a segment may be); `null` when the shape already has
 * every point it may.
 */
export function addPoint(shape: ShapeView, t: number, level: number): ShapeView | null {
  if (shape.points.length >= MAX_POINTS) return null;
  const ms = moments(shape);
  let i = ms.findIndex((m) => t <= m);
  if (i === -1) i = shape.points.length;
  const segmentStart = i === 0 ? 0 : (ms[i - 1] ?? 0);
  const before = clampTo(t - segmentStart, 0, MAX_MS);
  const points = [...shape.points];
  const added: ShapePoint = {
    time: before,
    level: clampTo(level, 0, 1),
    tension: 0,
    bend: 'tension',
  };
  const after = points[i];
  if (after !== undefined) points[i] = { ...after, time: Math.max(0, after.time - before) };
  points.splice(i, 0, added);
  return {
    ...shape,
    points,
    sustain: shift(shape.sustain, i, 1),
    loopStart: shift(shape.loopStart, i, 1),
  };
}

/**
 * Point `i` taken away, its time given to the segment after it (the later
 * points stay where they were); `null` when it is the shape's last.
 */
export function removePoint(shape: ShapeView, i: number): ShapeView | null {
  if (shape.points.length <= 1 || i < 0 || i >= shape.points.length) return null;
  const points = [...shape.points];
  const [gone] = points.splice(i, 1);
  const after = points[i];
  if (gone !== undefined && after !== undefined) {
    points[i] = { ...after, time: Math.min(MAX_MS, after.time + gone.time) };
  }
  const at = (index: number | null) =>
    index === null ? null : index === i ? Math.max(0, i - 1) : shift(index, i + 1, -1);
  const sustain = at(shape.sustain);
  const loopStart = at(shape.loopStart);
  return inBounds({
    ...shape,
    points,
    sustain: sustain !== null && sustain >= points.length ? points.length - 1 : sustain,
    loopStart: loopStart !== null && sustain !== null && loopStart > sustain ? null : loopStart,
  });
}

/**
 * The shape looping as `mode` says while the key is held. A loop runs back to
 * the held point from a point at or before it, so a shape held nowhere is held
 * at the point before its last.
 */
export function withLoop(shape: ShapeView, mode: LoopMode): ShapeView {
  if (mode === 'off') return { ...shape, loopMode: mode, loopStart: null };
  const sustain = shape.sustain ?? Math.max(0, shape.points.length - 2);
  const loopStart = Math.min(shape.loopStart ?? Math.max(0, sustain - 2), sustain);
  return { ...shape, loopMode: mode, sustain, loopStart };
}

/** The loop going back to point `loopStart`, held at or before the held point. */
export function withLoopStart(shape: ShapeView, loopStart: number): ShapeView {
  if (shape.sustain === null) return shape;
  return { ...shape, loopStart: Math.max(0, Math.min(loopStart, shape.sustain)) };
}

/** The shape held at point `sustain`, or nowhere: a loop that would start after it goes. */
export function withSustain(shape: ShapeView, sustain: number | null): ShapeView {
  const loopStart =
    sustain === null || (shape.loopStart !== null && shape.loopStart > sustain)
      ? null
      : shape.loopStart;
  return {
    ...shape,
    sustain,
    loopStart,
    loopMode: loopStart === null ? 'off' : shape.loopMode,
  };
}

/** One point, every number in its bounds. */
function pointInBounds(p: ShapePoint): ShapePoint {
  return {
    ...p,
    time: clampTo(p.time, 0, MAX_MS),
    level: clampTo(p.level, 0, 1),
    tension: clampTo(p.tension, -1, 1),
  };
}

/**
 * ⛔ **The shape as the backend will take it** — `Shape::is_sound`: at most
 * [`MAX_POINTS`], every time `0..=60 000` ms, every level `0..=1`, every
 * tension `−1..=1`, the held point a point it has and the loop's start at or
 * before it. ⚠ The editor sends nothing else, so a draw is never refused for
 * a number the page could have held.
 */
export function inBounds(shape: ShapeView): ShapeView {
  const points = shape.points.slice(0, MAX_POINTS).map(pointInBounds);
  const n = points.length;
  const sustain = shape.sustain !== null && shape.sustain < n ? shape.sustain : null;
  const loopStart =
    shape.loopStart !== null && sustain !== null && shape.loopStart <= sustain
      ? shape.loopStart
      : null;
  return {
    start: clampTo(shape.start, 0, 1),
    points,
    sustain,
    loopStart,
    loopMode: loopStart === null ? 'off' : shape.loopMode,
  };
}

/** Whether `shape` is one the backend takes as it is. */
export function isSound(shape: ShapeView): boolean {
  const within = (v: number, lo: number, hi: number) => Number.isFinite(v) && v >= lo && v <= hi;
  const n = shape.points.length;
  return (
    within(shape.start, 0, 1) &&
    n >= 1 &&
    n <= MAX_POINTS &&
    shape.points.every(
      (p) => within(p.time, 0, MAX_MS) && within(p.level, 0, 1) && within(p.tension, -1, 1),
    ) &&
    (shape.sustain === null || shape.sustain < n) &&
    (shape.loopStart === null || (shape.sustain !== null && shape.loopStart <= shape.sustain))
  );
}
