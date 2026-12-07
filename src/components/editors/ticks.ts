/**
 * ⛔ **Tick arithmetic every editor lane shares** — the quantum a sweep is
 * traced at, how a sweep lands on the points already there, and a dragged span.
 *
 * ⚠ **One copy, because there were three and four.** The controller lane, the
 * audio editor's gain envelope and the automation lane each quantised a sweep
 * with their own `RESOLUTION`, and four surfaces merged a drag's points over the
 * committed ones with their own loop. The day one of them changed, a curve drawn
 * in one lane would land somewhere a curve drawn in the next one did not.
 *
 * ⛔ **No React, no canvas, no store.** Arithmetic over its arguments.
 */

/** How far apart two traced points may be, in ticks. */
export const RESOLUTION = 30;

/** Quantises a traced tick. ⚠ So a slow sweep does not write a point per pixel. */
export function tracedTick(tick: number): number {
  return Math.max(0, Math.round(tick / RESOLUTION) * RESOLUTION);
}

/**
 * ⛔ **The committed points with a drag's pending ones laid over them**, one per
 * tick, in tick order — what a lane draws while a sweep is in flight, and what
 * it commits when the sweep ends.
 *
 * ⚠ **A pending point REPLACES a committed one at its tick**, so drawing over a
 * curve leaves the new value rather than both.
 *
 * ⛔⛔ **AND THE WHOLE SPAN THE SWEEP COVERED IS REPLACED** — CRA10. ▶ Only the
 * committed points AT a pending tick used to go, so a sweep sampled every 30
 * ticks over a curve with a point every 60 kept the old points between the new
 * ones, and the lane drew — and committed — a zigzag of old and new. ⚠ The
 * automation lane's `applyTool` has always dropped `[low, high]`; this is the
 * same rule for the controller lane and the gain envelope. A single pending
 * point spans nothing, so a click still replaces exactly its own tick.
 *
 * ⚠ **A tick held twice keeps the later point.** The model allows two points at
 * one tick — a silence from tick 0 writes both of its edges there — and the
 * lanes have always drawn only the second.
 *
 * ⚠ **`committed` itself when there is nothing to lay over it** and it is
 * already one point per tick, in order: the case on every frame nobody is
 * drawing, which is almost every frame.
 */
export function mergeByTick<P extends { readonly tick: number }>(
  committed: readonly P[],
  pending: ReadonlyMap<number, P>,
): readonly P[] {
  if (pending.size === 0 && inTickOrder(committed)) return committed;
  let low = Infinity;
  let high = -Infinity;
  for (const tick of pending.keys()) {
    low = Math.min(low, tick);
    high = Math.max(high, tick);
  }
  const merged = new Map<number, P>();
  for (const point of committed) {
    // ⛔ CRA10: inside the swept span, the sweep is the whole truth.
    if (point.tick >= low && point.tick <= high) continue;
    merged.set(point.tick, point);
  }
  for (const [tick, point] of pending) merged.set(tick, point);
  return [...merged.values()].sort((a, b) => a.tick - b.tick);
}

/** Whether every point is strictly after the one before it. */
function inTickOrder(points: readonly { readonly tick: number }[]): boolean {
  for (let at = 1; at < points.length; at += 1) {
    if ((points[at]?.tick ?? 0) <= (points[at - 1]?.tick ?? 0)) return false;
  }
  return true;
}

/** A span of an editor's timeline, in ticks, whichever way it was dragged. */
export interface Span {
  readonly fromTick: number;
  readonly toTick: number;
}

/**
 * The span between two ticks, ordered, and held inside `0 … max`.
 *
 * ⚠ `undefined` when it holds nothing. ⚠ `max` is the audio editor's clip
 * length — a clip has nothing past its end to select — and the take lanes pass
 * none, because a comp may be swiped anywhere along the timeline.
 */
export function spanBetween(a: number, b: number, max = Infinity): Span | undefined {
  const from = Math.max(0, Math.round(Math.min(a, b)));
  const to = Math.min(max, Math.max(0, Math.round(Math.max(a, b))));
  return to > from ? { fromTick: from, toTick: to } : undefined;
}
